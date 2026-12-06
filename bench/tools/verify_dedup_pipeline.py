"""Verify the deduplicating pipeline evidence independently."""
import json
import sys
from pathlib import Path
from statistics import median

KINDS = {"zero", "constant", "period17", "period4096", "low4", "random", "mixed"}
METHODS = {"fastcdc-production", "r4-optimized"}
WORKERS = {0, 1, 2, 4}
FIELDS = ("raw_bytes", "unique_bytes", "payload_bytes", "refs", "unique_chunks",
          "payload_digest", "recipe_digest", "index_digest")


def verify(doc):
    assert doc["schema"] == "tholos-dedup-pipeline/1"
    assert doc["level"] == doc["repetitions"] == 3
    assert len(doc["cases"]) == 7
    assert {c["kind"] for c in doc["cases"]} == KINDS
    rows = []
    for c in doc["cases"]:
        assert c["input_files"] == 8
        by = {(r["method"], r["workers"]): r for r in c["methods"]}
        assert len(by) == len(c["methods"]) == 8
        assert set(by) == {(m, w) for m in METHODS for w in WORKERS}
        for m in sorted(METHODS):
            base = by[m, 0]["outcome"]
            for w in sorted(WORKERS):
                r = by[m, w]
                o = r["outcome"]
                assert all(o[k] == base[k] for k in FIELDS)
                assert o["raw_bytes"] == c["input_bytes"]
                assert o["reconstructed_files"] == 8
                assert 0 < o["unique_bytes"] <= o["raw_bytes"]
                assert 0 < o["unique_chunks"] <= o["refs"]
                assert 0 < o["payload_bytes"]
                assert 0 <= o["peak_pending"] <= 2*w
                for field in ("payload_digest", "recipe_digest", "index_digest"):
                    assert len(bytes.fromhex(o[field])) == 32
                times = r["elapsed_ns_raw"]
                assert len(times) == 3 and all(type(t) is int and t >= 0 for t in times)
                med = median(times)
                rows.append(dict(kind=c["kind"], method=m, workers=w,
                                 mib_per_second=o["raw_bytes"]*1e9/(1048576*med) if med else None,
                                 refs=o["refs"], unique_chunks=o["unique_chunks"],
                                 unique_bytes=o["unique_bytes"], payload_bytes=o["payload_bytes"],
                                 duplicate_percent=100*(1-o["unique_bytes"]/o["raw_bytes"])))
    return rows


if __name__ == "__main__":
    rows = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Tholos dedup pipeline:", len(rows), "configurations verified")
    for row in rows:
        print(json.dumps(row, separators=(",", ":")))
