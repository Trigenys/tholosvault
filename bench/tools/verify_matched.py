"""Recompute the calibration selection and holdout comparison."""
import json
import sys
from pathlib import Path
from statistics import median

KINDS = {"zero", "constant", "period17", "period4096", "low4", "random", "mixed"}
METHODS = {"fastcdc-production", "fastcdc-calibrated", "r4-optimized"}


def verify(doc):
    assert doc["schema"] == "tholos-matched-granularity/1"
    assert doc["train_seeds"] == [61301, 61302]
    assert doc["holdout_seeds"] == [61311, 61312]
    assert doc["min"] == 65536 and doc["max"] == 262144
    assert doc["r4_avg"] == 131072 and doc["tolerance"] == 0.05
    assert len(doc["cases"]) == 7
    assert {c["kind"] for c in doc["cases"]} == KINDS
    rows = []
    for c in doc["cases"]:
        assert c["train_bytes"] == 16 << 20
        target = c["train_r4_refs"]
        assert target > 0
        for key in ("train_hashes", "holdout_hashes"):
            assert len(c[key]) == 8
            assert all(len(bytes.fromhex(h)) == 32 for h in c[key])
        candidates = c["candidates"]
        assert [x["avg"] for x in candidates] == [n*1024 for n in range(64, 257, 8)]
        assert all(type(x["refs"]) is int and x["refs"] > 0 for x in candidates)
        chosen = min(candidates, key=lambda x: (abs(target/x["refs"]-1), x["avg"]))
        assert c["selected_avg"] == chosen["avg"]
        train_error = abs(target/chosen["refs"]-1)
        h = c["holdout"]
        assert h["kind"] == c["kind"] and h["input_files"] == 8
        assert h["input_bytes"] == 16 << 20
        by = {(x["method"], x["parity_percent"]): x for x in h["methods"]}
        assert len(by) == len(h["methods"]) == 6
        assert set(by) == {(m, p) for m in METHODS for p in (0, 5)}
        for m in METHODS:
            base = by[m, 0]["outcome"]
            for parity in (0, 5):
                row = by[m, parity]
                o = row["outcome"]
                assert row["chunk_avg_parameter"] == (chosen["avg"] if m == "fastcdc-calibrated" else 131072)
                assert o["files"] == 8 and o["input_bytes"] == h["input_bytes"]
                assert 0 < o["unique_chunks"] <= o["refs"]
                assert o["archive_bytes"] == o["payload_bytes"] + o["metadata_bytes"] + o["parity_bytes"]
                assert (o["parity_bytes"] == 0) == (parity == 0)
                for key in ("refs", "unique_chunks", "root", "payload_bytes", "metadata_bytes"):
                    assert o[key] == base[key]
                assert len(bytes.fromhex(o["archive_blake3"])) == 32
                times = row["elapsed_ns_raw"]
                assert len(times) == 3 and all(type(t) is int and t >= 0 for t in times)
        if chosen["avg"] == 131072:
            for parity in (0, 5):
                assert by["fastcdc-calibrated", parity]["outcome"] == by["fastcdc-production", parity]["outcome"]
        f = by["fastcdc-calibrated", 5]["outcome"]
        r = by["r4-optimized", 5]["outcome"]
        error = abs(r["refs"]/f["refs"]-1)
        def speed(method):
            t = median(by[method, 5]["elapsed_ns_raw"])
            return h["input_bytes"]*1e9/(1048576*t) if t else None
        rows.append(dict(kind=c["kind"], selected_avg=chosen["avg"],
                         train_error=train_error, holdout_error=error,
                         comparable=train_error <= .05 and error <= .05,
                         fast_mean=h["input_bytes"]/f["refs"],
                         r4_mean=h["input_bytes"]/r["refs"],
                         fast_archive_bytes=f["archive_bytes"], r4_archive_bytes=r["archive_bytes"],
                         default_archive_bytes=by["fastcdc-production", 5]["outcome"]["archive_bytes"],
                         storage_gain=1-r["archive_bytes"]/f["archive_bytes"],
                         fast_mib_s=speed("fastcdc-calibrated"),
                         r4_mib_s=speed("r4-optimized"),
                         train_holdout_identical_hashes=len(set(c["train_hashes"]) & set(c["holdout_hashes"]))))
    return rows


if __name__ == "__main__":
    rows = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Tholos matched:", sum(x["comparable"] for x in rows), "/", len(rows), "comparable categories")
    for row in rows:
        print(json.dumps(row, separators=(",", ":")))
