"""Independent verification of pipeline outcomes and timing summaries."""
import json
import sys
from pathlib import Path
from statistics import median

KINDS = {"zero", "constant", "period17", "period4096", "low4", "random", "mixed"}
METHODS = {"fastcdc-production", "r4-optimized"}
WORKERS = {0, 1, 2, 4}


def verify(doc):
    assert doc["schema"] == "tholos-stream-pipeline/1"
    assert doc["fixture_bytes"] == 16 << 20
    assert doc["max_chunk_bytes"] == 262144
    assert doc["repetitions"] == 3 and doc["level"] == 3
    assert len(doc["cases"]) == 7
    assert {c["kind"] for c in doc["cases"]} == KINDS
    summary = []
    for c in doc["cases"]:
        by = {(r["method"], r["workers"]): r for r in c["methods"]}
        assert len(by) == len(c["methods"]) == 8
        assert set(by) == {(m, w) for m in METHODS for w in WORKERS}
        for m in sorted(METHODS):
            base = by[m, 0]["outcome"]
            seq = by[m, 1]["outcome"]
            for w in sorted(WORKERS):
                r = by[m, w]
                o = r["outcome"]
                assert o["bytes"] == doc["fixture_bytes"]
                assert 0 < o["chunks"] <= o["bytes"]
                assert o["boundary_digest"] == base["boundary_digest"]
                assert o["chunks"] == base["chunks"]
                assert 0 <= o["max_pending"] <= 2 * w
                if w:
                    assert o["reconstructed"] == c["source_blake3"]
                    assert o["frame_digest"] == seq["frame_digest"]
                    assert o["compressed_bytes"] == seq["compressed_bytes"] > 0
                    assert o["max_pending"] > 0
                    assert o["max_frame_bytes"] > 0
                else:
                    assert o["frame_digest"] is None and o["reconstructed"] is None
                    assert o["compressed_bytes"] == o["max_frame_bytes"] == 0
                times = r["elapsed_ns_raw"]
                assert len(times) == doc["repetitions"]
                assert all(type(t) is int and t >= 0 for t in times)
                med = median(times)
                throughput = o["bytes"] * 1e9 / (1048576 * med) if med else None
                summary.append({"kind": c["kind"], "method": m, "workers": w,
                                "mib_per_second": throughput, "chunks": o["chunks"],
                                "compressed_bytes": o["compressed_bytes"],
                                "max_pending": o["max_pending"]})
    return summary


if __name__ == "__main__":
    rows = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Tholos pipeline:", len(rows), "configurations verified")
    for row in rows:
        print(json.dumps(row, separators=(",", ":")))
