"""Independent checks for complete archive size and deterministic outcomes."""
import json
import sys
from pathlib import Path
from statistics import median

KINDS = {"zero", "constant", "period17", "period4096", "low4", "random", "mixed",
         "real-core-sources"}
METHODS = {"fastcdc-production", "r4-optimized"}


def verify(doc):
    assert doc["schema"] == "tholos-full-archive-probe/1"
    assert doc["level"] == doc["repetitions"] == 3
    assert len(doc["cases"]) == 8
    assert {c["kind"] for c in doc["cases"]} == KINDS
    result = []
    for c in doc["cases"]:
        assert c["input_files"] > 0 and c["input_bytes"] > 0
        if c["kind"] != "real-core-sources":
            assert c["input_files"] == 8
        by = {(r["method"], r["parity_percent"]): r for r in c["methods"]}
        assert len(by) == len(c["methods"]) == 4
        assert set(by) == {(m, p) for m in METHODS for p in (0, 5)}
        for m in sorted(METHODS):
            base = by[m, 0]["outcome"]
            for parity in (0, 5):
                row = by[m, parity]
                o = row["outcome"]
                assert o["files"] == c["input_files"]
                assert o["input_bytes"] == c["input_bytes"]
                assert o["archive_bytes"] == o["payload_bytes"] + o["metadata_bytes"] + o["parity_bytes"]
                assert o["metadata_bytes"] >= 320
                assert (o["parity_bytes"] == 0) == (parity == 0)
                for key in ("refs", "unique_chunks", "root", "payload_bytes", "metadata_bytes"):
                    assert o[key] == base[key]
                assert 0 < o["unique_chunks"] <= o["refs"]
                for key in ("root", "archive_blake3"):
                    assert len(bytes.fromhex(o[key])) == 32
                times = row["elapsed_ns_raw"]
                assert len(times) == 3 and all(type(t) is int and t >= 0 for t in times)
                med = median(times)
                result.append(dict(kind=c["kind"], method=m, parity=parity,
                                   archive_bytes=o["archive_bytes"], payload_bytes=o["payload_bytes"],
                                   metadata_bytes=o["metadata_bytes"], parity_bytes=o["parity_bytes"],
                                   refs=o["refs"], unique_chunks=o["unique_chunks"],
                                   mean_chunk_bytes=o["input_bytes"]/o["refs"],
                                   mib_per_second=o["input_bytes"]*1e9/(1048576*med) if med else None))
    return result


if __name__ == "__main__":
    rows = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Tholos full archives:", len(rows), "configurations verified")
    for row in rows:
        print(json.dumps(row, separators=(",", ":")))
