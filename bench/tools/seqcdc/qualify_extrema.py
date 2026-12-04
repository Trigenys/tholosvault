"""Qualification des extrema scalaires AE-Max/Min, RAM et MAXP."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import tempfile

from qualify import CPP_SHA, assert_checkout, call, stream

TRAIN = (61001, 61002, 61003)
HOLDOUT = (71001, 71002, 71003)
SIZE = 4 * 1024 * 1024
ALGORITHMS = ("ae-max", "ae-min", "ram", "maxp")
FUNCTIONS = {
    "ae": "uint64_t AE_Chunking::find_cutpoint_native(",
    "ram": "uint64_t RAM_Chunking::find_cutpoint(",
    "maxp": "uint64_t MAXP_Chunking::find_cutpoint_native(",
}


def extract(source, marker):
    marker = marker.encode("ascii")
    assert source.count(marker) == 1
    start = source.index(marker)
    brace = source.index(b"{", start)
    depth = 1
    end = brace + 1
    while depth and end < len(source):
        depth += (source[end] == 123) - (source[end] == 125)
        end += 1
    assert depth == 0
    return source[start:end]


def compile_references(checkout, work, tools):
    assert_checkout(checkout, CPP_SHA)
    methods, sources = [], {}
    for kind, marker in FUNCTIONS.items():
        path = f"dedup/src/chunking/{kind}_chunking.cpp"
        raw = (checkout / path).read_bytes()
        method = extract(raw, marker)
        methods.append(method)
        sources[path] = {"file_sha256": hashlib.sha256(raw).hexdigest(),
                         "method_sha256": hashlib.sha256(method).hexdigest()}
    (work / "extrema_upstream.inc").write_bytes(b"\n\n".join(methods))
    executables = []
    for signedness in ("signed", "unsigned"):
        exe = work / f"extrema-{signedness}"
        call(["g++", "-std=c++17", "-O2", "-U__SSE3__", "-U__AVX2__",
              "-U__AVX512F__", "-U__ARM_NEON", "-U__ALTIVEC__", f"-f{signedness}-char",
              "-I", work, tools / "extrema_driver.cpp", "-o", exe])
        executables.append(exe)
    return executables, sources


def cuts(exe, algorithm, horizon, cap, path):
    raw = call([exe, algorithm, horizon, cap, path])
    ends = [int(x) for x in raw.splitlines()]
    sizes = lengths(ends, path.stat().st_size, cap)
    # No shared minimum: MAXP in particular uses a different natural minimum.
    assert all(n >= horizon for n in sizes[:-1])
    return ends


def lengths(ends, size, cap):
    prev = 0
    lens = []
    for end in ends:
        assert type(end) is int and 0 < end - prev <= cap
        lens.append(end - prev)
        prev = end
    assert prev == size
    return lens


def qualify(exes, work):
    vectors = [
        ("ae-max", 2, 8, bytes([255,0,0,0,0]), [2,4,5]),
        ("ae-min", 2, 8, bytes([0,255,255,255,255]), [2,4,5]),
        ("ram", 2, 8, bytes([1,2,2,0,3]), [2,4,5]),
        ("maxp", 2, 8, bytes([0,0,9,0,0]), [5]),
        ("maxp", 2, 8, bytes([0,0,9,0,0,0]), [2,6]),
        ("maxp", 2, 8, bytes(9), [8,9]),
    ]
    for alg in ALGORITHMS:
        for data in (b"", b"x"):
            vectors.append((alg, 2, 8, data, [1] if data else []))
    result = []
    for algorithm, horizon, cap, data, expected in vectors:
        path = work / "vector.bin"
        path.write_bytes(data)
        observed = [cuts(exe, algorithm, horizon, cap, path) for exe in exes]
        assert observed[0] == observed[1] == expected, (algorithm, expected, observed)
        result.append({"algorithm":algorithm,"horizon":horizon,"cap":cap,
                       "input_hex":data.hex(),"expected":expected,
                       "signed_char":observed[0],"unsigned_char":observed[1]})
    return result


def distribution(lens):
    if not lens:
        return {"chunks":0,"mean":None,"variance":None,"p95":None,
                "min":None,"max":None}
    n = len(lens)
    mean = sum(lens) / n
    return {"chunks":n,"mean":mean,
            "variance":sum((x-mean)**2 for x in lens)/n,
            "p95":sorted(lens)[(95*n+99)//100-1],"min":min(lens),"max":max(lens)}


def measure(exe, algorithm, h, cap, files):
    lens, means, interior = [], [], []
    for path in files:
        observed = cuts(exe, algorithm, h, cap, path)
        file_lengths = lengths(observed, path.stat().st_size, cap)
        lens.extend(file_lengths)
        interior.extend(file_lengths[:-1])
        means.append(sum(file_lengths)/len(file_lengths))
    return {**distribution(lens), "per_stream_mean":means,
            "nonterminal":distribution(interior),
            "max_size_fraction":sum(n==cap for n in lens)/len(lens)}


def calibrate(exe, work):
    files = {}
    for seed in TRAIN + HOLDOUT:
        path = work / f"extrema-{seed}.bin"
        path.write_bytes(stream(seed, SIZE))
        files[seed] = path
    results = []
    for target in (16384, 131072):
        cap = target*2
        train = [files[s] for s in TRAIN]
        holdout = [files[s] for s in HOLDOUT]
        for algorithm in ALGORITHMS:
            tested = {}
            def evaluate(h):
                if h not in tested:
                    stats = measure(exe, algorithm, h, cap, train)
                    tested[h] = {"horizon":h,"train":stats,
                                 "relative_error":abs(stats["mean"]/target-1)}
            if algorithm == "maxp":
                for h in range(128, 4097, 128):
                    evaluate(h)
                center = min(tested, key=lambda h:(tested[h]["relative_error"],h))
                for h in range(max(16,center-128), center+129, 16):
                    evaluate(h)
            else:
                # The historical AE rule is included as a control, never assumed fair.
                for h in {round(target/(math.e-1)), target-256,
                          round(target*.95)-256, round(target*1.05)-256,
                          round(target*.99)-256, round(target*1.01)-256}:
                    evaluate(h)
            best = min(tested.values(),key=lambda x:(x["relative_error"],x["horizon"]))
            check = measure(exe, algorithm, best["horizon"], cap, holdout)
            error = abs(check["mean"]/target-1)
            results.append({"algorithm":algorithm,"target":target,"cap":cap,
                            "grid":[tested[h] for h in sorted(tested)],
                            "selected":best,"holdout":check,
                            "holdout_relative_error":error,"within_5_percent":error<=.05})
    return {"train_seeds":TRAIN,"holdout_seeds":HOLDOUT,"bytes_per_stream":SIZE,
            "stream_sha256":{str(s):hashlib.sha256(p.read_bytes()).hexdigest()
                             for s,p in files.items()},"results":results}


def chunk_ids(data, ends):
    prev = 0
    result = []
    for end in ends:
        result.append((hashlib.sha256(data[prev:end]).hexdigest(),end-prev))
        prev = end
    return result


def corpus_compare(exes, manifest_path, comparison_path, calibration):
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    comparison = json.loads(comparison_path.read_text(encoding="utf-8"))
    assert manifest["schema"] == "tholos-cdc-corpus/1"
    assert comparison["schema"] == "tholos-cdc-comparison/1"
    assert manifest["profile"] == comparison["profile"] == "ci"
    target = comparison["parameters"]["avg"]
    cap = comparison["parameters"]["max"]
    selected = {r["algorithm"]:r for r in calibration["results"] if r["target"]==target}
    assert set(selected) == set(ALGORITHMS)
    assert all(r["cap"] == cap for r in selected.values())
    rows = {(r["case"],r["variant"]):r for r in comparison["results"]}
    assert len(rows) == len(comparison["results"]) == 56
    seen = set()
    results = []
    for case in manifest["cases"]:
        bases = {}
        by_path = {f["path"]:f for f in case["files"]}
        assert len(by_path) == len(case["files"]) == 4
        for variant in ("base.bin","insert.bin","delete.bin","move.bin"):
            key = (case["directory"],variant)
            assert key not in seen
            seen.add(key)
            entry = by_path[variant]
            original = rows[key]
            assert original["blake3"] == entry["blake3"]
            path = manifest_path.parent / key[0] / key[1]
            data = path.read_bytes()
            assert len(data) == entry["bytes"]
            observations = {o["algorithm"]:o["end_offsets"] for o in original["observations"]}
            assert set(observations) == {"fixed","fastcdc-v2020-production","seqcdc-scalar-rust-candidate"}
            for algorithm, r in selected.items():
                h = r["selected"]["horizon"]
                a,b = [cuts(exe,algorithm,h,cap,path) for exe in exes]
                assert a == b, f"char signedness divergence: {key}, {algorithm}"
                observations[algorithm] = a
            row = []
            for algorithm, ends in observations.items():
                lens = lengths(ends,len(data),cap)
                ids = chunk_ids(data,ends)
                unique = set(ids)
                if variant == "base.bin":
                    bases[algorithm] = unique
                common = unique & bases[algorithm]
                row.append({"algorithm":algorithm,"end_offsets":ends,
                            **distribution(lens),"unique_bytes":sum(n for _,n in unique),
                            "unique_reused_bytes":sum(n for _,n in common),
                            "logical_reused_bytes":sum(n for h,n in ids if (h,n) in common),
                            "below_shared_min":sum(n<comparison["parameters"]["min"]
                                                   for n in lens[:-1]),
                            "max_size_chunks":sum(n==cap for n in lens)})
            results.append({"case":key[0],"kind":case["kind"],"seed":case["seed"],
                            "variant":variant,"sha256":hashlib.sha256(data).hexdigest(),
                            "observations":row})
    assert seen == set(rows)
    return {"target":target,"cap":cap,"files":len(seen),"chunk_identity":"SHA-256 + length",
            "timing_comparison":False,"shared_min_enforced_on_extrema":False,
            "input_manifest_sha256":hashlib.sha256(manifest_path.read_bytes()).hexdigest(),
            "input_comparison_sha256":hashlib.sha256(comparison_path.read_bytes()).hexdigest(),
            "calibration_pass":{a:r["within_5_percent"] for a,r in selected.items()},
            "rows":results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cpp",type=Path,required=True)
    parser.add_argument("--manifest",type=Path,required=True)
    parser.add_argument("--comparison",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as d:
        work = Path(d)
        exes,sources = compile_references(args.cpp,work,Path(__file__).resolve().parent)
        vectors = qualify(exes,work)
        calibration = calibrate(exes[0],work)
        corpus = corpus_compare(exes,args.manifest,args.comparison,calibration)
        report = {"schema":"tholos-cdc-extrema/1","reference_commit":CPP_SHA,
                  "sources":sources,"gpp":call(["g++","--version"]),
                  "vectors":vectors,"calibration":calibration,"corpus":corpus}
        args.out.parent.mkdir(parents=True,exist_ok=True)
        args.out.write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")
        print("Extrema: verified",len(vectors),"vectors;",corpus["files"],
              "files, seven algorithms, signed/unsigned char agreement")
        for r in calibration["results"]:
            print("Extrema calibration:",r["algorithm"],r["target"],
                  r["selected"]["horizon"],r["holdout"]["mean"],r["within_5_percent"])


if __name__ == "__main__":
    main()
