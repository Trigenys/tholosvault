"""Recompute derived H3/H4/H5/H9 metrics from recorded observations."""
import argparse
import csv
import json
import math
from collections import defaultdict
from pathlib import Path

from verify_samples import verify

SCENARIOS = ("random5@p10", "contig10@p10", "random2@p5", "contig5@p5")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def nearest(values, p=50):
    require(bool(values), "empty sample series")
    return sorted(values)[(len(values) * p + 99) // 100 - 1]


def upper_median(values):
    require(bool(values), "empty sample series")
    return sorted(values)[len(values) // 2]


def tail(values):
    size = (len(values) + 4) // 5
    require(size > 0, "empty tail series")
    return nearest([nearest(values[i:i+size], 99)
                    for i in range(0, len(values), size)])


def series(record, key, count, integer=False):
    values = record[key]
    require(isinstance(values, list) and len(values) == count,
            f"unexpected series length: {key}")
    require(all(type(v) in (int, float) and math.isfinite(v) and v >= 0
                and (not integer or type(v) is int) for v in values),
            f"invalid values: {key}")
    return values


def recompute(report, evidence, raw, config):
    require(evidence["schema"] == "tholos-bench-repetitions/1",
            "unsupported repetitions schema")
    require(report["profile"] == evidence["profile"], "profile mismatch")
    profile = config["profiles"][report["profile"]]
    metrics = {m["id"]: m for t in report["theses"] for m in t["metrics"]}
    groups = defaultdict(list)
    for row in raw:
        groups[row["metric"]].append(int(row["ns"]))
    checked = set()

    def present(name):
        return name in metrics and not metrics[name].get("skipped")

    def check(name, value):
        require(present(name), f"missing metric: {name}")
        actual = metrics[name]["value"]
        require(type(actual) in (int, float) and math.isfinite(actual)
                and math.isclose(actual, value, rel_tol=1e-12, abs_tol=1e-12),
                f"{name}: published {actual}, recomputed {value}")
        checked.add(name)

    def ratio(a, b):
        require(b > 0, "zero denominator")
        return a / b

    data = evidence["series"]
    expected = set()
    for source, target in (("h3.find_ns", "h3.find_p99_over_blake3_mib"),
                           ("h4.mount_open_ns", "h4.mount_open_p99_over_blake3_mib")):
        if present(source):
            q = tail(groups[source])
            check(source, q)
            check(target, ratio(q, report["host"]["calib_blake3_ns_per_mib"]))
    if present("h3.read4k_ns"):
        check("h3.read4k_ns", nearest(groups["h3.read4k_ns"], 99))

    if present("h4.core_read_ratio"):
        expected.add("h4_core")
        r = data["h4_core"]
        direct = nearest(series(r, "direct_ns", 5, True))
        check("h4.core_read_ratio", ratio(direct, nearest(series(r, "core_ns", 5, True))))
        check("h4.core_concurrent_read_ratio",
              ratio(direct, nearest(series(r, "concurrent_ns", 5, True))))
        check("h4.core_concurrent_decode_ratio", upper_median(series(r, "decode_ratio", 5)))
        check("h4.threads", r["threads"])

    if present("h4.mount_read_ratio"):
        expected.add("h4_mount")
        r = data["h4_mount"]
        direct = series(r, "direct_ns", 3, True)
        mount = series(r, "mount_ns", 3, True)
        check("h4.mount_read_ratio", ratio(nearest(direct), nearest(mount)))
        check("h4.mount_read_ratio_1thread",
              ratio(nearest(direct), nearest(series(r, "mount_one_thread_ns", 3, True))))
        require(type(r["content_ok"]) is bool, "invalid content_ok")
        check("h4.mount_content_ok", int(r["content_ok"]))
        check("h4.mount_req_kib", upper_median(series(r, "req_kib", 3)))
        check("h4.mount_decode_ratio", upper_median(series(r, "decode_ratio", 3)))
        by_key = {c["key"]: c for c in r["per_corpus"]}
        require(len(r["per_corpus"]) == 2 and set(by_key) == {"code", "binary"},
                "unexpected per-corpus repetitions")
        ds, ms = [], []
        for key, c in by_key.items():
            d, m = series(c, "direct_ns", 3, True), series(c, "mount_ns", 3, True)
            ds.append(d)
            ms.append(m)
            check(f"h4.mount_read_ratio_{key}", ratio(nearest(d), nearest(m)))
        require([sum(v) for v in zip(*ds)] == direct
                and [sum(v) for v in zip(*ms)] == mount, "mount totals mismatch")

    if present("h5.build_vs_blake3"):
        expected.add("h5")
        r = data["h5"]
        count = profile["parity_seeds"]
        size = profile["parity_bytes"]
        require(count > 0 and size > 0 and r["corpus_bytes"] == size,
                "H5 profile mismatch")
        seeds = set(range(51, 51 + count))
        require(len(r["corpus_digests"]) == count and len(r["build"]) == count
                and {o["seed"] for o in r["build"]} == seeds, "H5 build coverage")
        build, hashed = [], []
        for row in r["build"]:
            n = row["protected_bytes"]
            require(type(n) is int and n > 0, "invalid protected length")
            for key, target in (("build_ns", build), ("hash_ns", hashed)):
                ns = row[key]
                require(type(ns) is int and ns >= 0, "invalid H5 timing")
                target.append(ns * (1 << 20) // n)
        b, h = nearest(build), nearest(hashed)
        check("h5.build_vs_blake3", ratio(b, h))
        check("h5.build_s_per_gb", b / (1 << 20))
        check("h5.blake3_s_per_gb", h / (1 << 20))
        repair = defaultdict(list)
        for row in r["repair"]:
            require(row["scenario"] in SCENARIOS and row["seed"] in seeds
                    and type(row["ok"]) is bool and type(row["elapsed_ns"]) is int
                    and row["elapsed_ns"] >= 0, "invalid repair observation")
            repair[row["scenario"]].append(row)
        for scenario in SCENARIOS:
            rows = repair[scenario]
            require(len(rows) == count and {o["seed"] for o in rows} == seeds,
                    f"repair seed coverage: {scenario}")
            check(f"h5.repair_rate.{scenario}", sum(o["ok"] for o in rows) / count)
        check("h5.repair_s_per_gb",
              nearest([o["elapsed_ns"] for o in repair["contig10@p10"]]) / size)

    if present("h9.aggregate_throughput_ratio"):
        expected.add("h9")
        r = data["h9"]
        fetch = nearest(series(r, "fetch_ns", 3, True))
        curl = nearest(series(r, "curl_ns", 3, True))
        size = r["archive_bytes"]
        require(type(size) is int and size > 0, "invalid archive size")
        check("h9.aggregate_throughput_ratio", ratio(curl, fetch))
        check("h9.fetch_s_per_gb", fetch / size)
        check("h9.curl_s_per_gb", curl / size)

    require(set(data) == expected, "missing or unexpected repetition groups")
    return checked


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--profile", default="ci")
    args = parser.parse_args()
    root = args.directory
    def load(name):
        return json.loads((root / name).read_text(encoding="utf-8"))
    report = load(f"{args.profile}.json")
    with (root / f"{args.profile}.samples.raw").open(encoding="utf-8", newline="") as f:
        reader = csv.DictReader(f)
        require(reader.fieldnames == ["metric", "iteration", "ns"], "raw schema mismatch")
        raw = list(reader)
    verify(report, raw)
    checked = recompute(report, load("repetitions.json"), raw, load("config.used.json"))
    require(bool(checked), "no derived metric checked")
    print(f"{len(checked)} derived metrics independently verified")


if __name__ == "__main__":
    main()
