"""Qualification des sources épinglées et calibration indépendante de SeqCDC."""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import tempfile

CPP_SHA = "8e2697cbf6332ac5da6dc615bfab82a720e820e4"
RUST_SHA = "f1d3e33cb29b08daf27c77aca98261d85e48ba65"
TRAIN = (41001, 41002, 41003)
HOLDOUT = (51001, 51002, 51003)
SIZE = 4 * 1024 * 1024


def call(args):
    return subprocess.check_output([str(x) for x in args], text=True, timeout=120).strip()


def assert_checkout(path, sha):
    assert call(["git", "-C", path, "rev-parse", "HEAD"]) == sha
    assert not call(["git", "-C", path, "status", "--porcelain"])


def stream(seed, size):
    # Flux SHA-256 contrefactuel : pas de dépendance à random/Python version.
    blocks = (hashlib.sha256(b"tholos-seqcdc-cal-v1" + seed.to_bytes(8, "little")
                            + i.to_bytes(8, "little")).digest()
              for i in range((size + 31) // 32))
    return b"".join(blocks)[:size]


def boundaries(exe, params, path):
    raw = call([exe, *params, path])
    cuts = [int(x) for x in raw.splitlines()]
    size = path.stat().st_size
    prev = 0
    for i, cut in enumerate(cuts):
        length = cut - prev
        assert 0 < length <= params[1]
        assert i == len(cuts) - 1 or length >= params[0]
        prev = cut
    assert prev == size
    return cuts


def metrics(exe, params, files):
    lengths = []
    means = []
    for path in files:
        cuts = boundaries(exe, params, path)
        lens = [b - a for a, b in zip([0] + cuts, cuts)]
        lengths.extend(lens)
        means.append(sum(lens) / len(lens))
    return {"mean": sum(lengths) / len(lengths), "per_stream_mean": means,
            "chunks": len(lengths), "max_size_fraction":
                sum(x == params[1] for x in lengths) / len(lengths)}


def compile_drivers(cpp, rust, work, tools):
    assert_checkout(cpp, CPP_SHA)
    assert_checkout(rust, RUST_SHA)
    src = cpp / "dedup/src/chunking/seq_chunking.cpp"
    raw = src.read_bytes()
    marker = b"uint64_t Seq_Chunking::find_cutpoint_increasing("
    assert raw.count(marker) == 1
    # Toutes les méthodes de découpage, inchangées ; ni constructeur ni API I/O amont.
    (work / "upstream_cutpoints.inc").write_bytes(raw[raw.index(marker):])
    cexe = work / "seqcpp"
    rexe = work / "seqrust"
    rlib = work / "libseq_chunking.rlib"
    call(["g++", "-std=c++17", "-O2", "-I", work,
          tools / "seqcpp_driver.cpp", "-o", cexe])
    call(["rustc", "--edition=2024", "--crate-name", "seq_chunking",
          "--crate-type=rlib", "-O", rust / "src/lib.rs", "-o", rlib])
    call(["rustc", "--edition=2024", "-O", tools / "seqrust_driver.rs",
          "--extern", f"seq_chunking={rlib}", "-o", rexe])
    return cexe, rexe, hashlib.sha256(raw).hexdigest()


def qualify(cexe, rexe, work):
    cases = [
        ("skip_inc", bytes([0,5,4,0,9,10,11,0,0]), (2,9,2,1,2,"inc")),
        ("skip_dec", bytes([255,250,251,255,246,245,244,255,255]), (2,9,2,1,2,"dec")),
        ("equal", b"\x00" * 100, (8,32,5,50,2,"inc")),
        ("empty", b"", (8,32,5,50,2,"inc")),
        ("short", b"abc", (8,32,5,50,2,"inc")),
    ]
    for seed, mode in itertools.product((901,902,903), ("inc","dec")):
        cases.append((f"random-{seed}-{mode}", stream(seed, 65536), (64,256,5,50,16,mode)))
    results = []
    for name, data, params in cases:
        path = work / "vector.bin"
        path.write_bytes(data)
        a = boundaries(cexe, params, path)
        b = boundaries(rexe, params, path)
        results.append({"case":name,"params":params,"sha256":hashlib.sha256(data).hexdigest(),
                        "cpp":a,"rust":b,"equal":a==b})
    assert results[0]["cpp"][0] == 6 and results[0]["rust"][0] == 5
    assert results[1]["cpp"][0] == 6 and results[1]["rust"][0] == 5
    assert all(r["equal"] for r in results[2:5])
    return results


def calibrate(exe, work):
    files = {}
    for seed in TRAIN + HOLDOUT:
        path = work / f"{seed}.bin"
        path.write_bytes(stream(seed, SIZE))
        files[seed] = path
    report = []
    for target in (16384, 131072):
        train = [files[s] for s in TRAIN]
        test = [files[s] for s in HOLDOUT]
        grid = []
        for threshold, trigger, jump in itertools.product(
                (4,5,6,7), (25,50,100), (128,512,2048,8192)):
            params = (target//2, target*2, threshold, trigger, jump, "inc")
            stats = metrics(exe, params, train)
            grid.append({"params":params, "training":stats,
                         "error":abs(stats["mean"]/target-1)})
        best = min(grid, key=lambda x: (x["error"], x["params"]))
        validation = metrics(exe, best["params"], test)
        report.append({"target":target,"grid":grid,"selected":best,
                       "holdout":validation, "within_5_percent":
                           abs(validation["mean"]/target-1)<=0.05})
    return {"train_seeds":TRAIN,"holdout_seeds":HOLDOUT,"bytes_per_stream":SIZE,
            "streams_sha256":{str(s):hashlib.sha256(p.read_bytes()).hexdigest()
                              for s,p in files.items()}, "targets":report}


def verify_comparison(exe, comparison, manifest_path, calibration):
    report = json.loads(comparison.read_text(encoding="utf-8"))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    assert report["schema"] == "tholos-cdc-comparison/1"
    assert report["profile"] == manifest["profile"] == "ci"
    profile = report["parameters"]
    seq = report["seqcdc_parameters"]
    params = (profile["min"], profile["max"], seq["threshold"],
              seq["trigger"], seq["jump"], seq["mode"])
    assert seq["reference_commit"] == CPP_SHA
    selected = next(x for x in calibration["targets"] if x["target"] == profile["avg"])
    assert selected["within_5_percent"]
    assert params == tuple(selected["selected"]["params"]), "calibration mismatch"
    expected = {(c["directory"], f["path"]): f for c in manifest["cases"]
                for f in c["files"]}
    assert len(expected) == 56
    seen = set()
    for row in report["results"]:
        key = (row["case"], row["variant"])
        assert key in expected and key not in seen
        seen.add(key)
        entry = expected[key]
        assert row["blake3"] == entry["blake3"]
        path = manifest_path.parent / key[0] / key[1]
        assert path.stat().st_size == entry["bytes"]
        observations = [x for x in row["observations"]
                        if x["algorithm"] == "seqcdc-scalar-rust-candidate"]
        assert len(observations) == 1
        actual = observations[0]["end_offsets"]
        original = boundaries(exe, params, path)
        assert actual == original, f"SeqCDC boundary divergence: {key}"
    assert seen == set(expected)
    return {"reference": CPP_SHA, "params": params,
            "files_compared": len(seen), "all_boundaries_equal": True}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cpp", type=Path, required=True)
    parser.add_argument("--rust", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--comparison", type=Path)
    parser.add_argument("--manifest", type=Path)
    args = parser.parse_args()
    if bool(args.comparison) != bool(args.manifest):
        parser.error("--comparison and --manifest must be supplied together")
    tools = Path(__file__).resolve().parent
    with tempfile.TemporaryDirectory() as d:
        work = Path(d)
        cexe, rexe, digest = compile_drivers(args.cpp, args.rust, work, tools)
        report = {"schema":"tholos-seqcdc-qualification/1","cpp_commit":CPP_SHA,
                  "rust_commit":RUST_SHA,"cpp_source_sha256":digest,
                  "gpp":call(["g++","--version"]),"rustc":call(["rustc","-Vv"]),
                  "vectors":qualify(cexe,rexe,work),"calibration":calibrate(cexe,work)}
        if args.comparison:
            report["comparison"] = verify_comparison(
                cexe, args.comparison, args.manifest, report["calibration"])
            print("SeqCDC: verified original C++ boundaries for",
                  report["comparison"]["files_compared"], "corpus files")
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report,indent=2)+"\n", encoding="utf-8")
        print("SeqCDC: divergence confirmed; calibration holdout results:",
              [(x["target"],x["holdout"]["mean"],x["within_5_percent"])
               for x in report["calibration"]["targets"]])
        # Une calibration négative est un résultat scientifique, non un test masqué.


if __name__ == "__main__":
    main()
