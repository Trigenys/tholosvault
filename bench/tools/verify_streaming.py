"""Vérification indépendante des preuves de segmentation en flux."""
import json
import sys
from pathlib import Path


def verify(doc):
    assert doc["schema"] == "tholos-cdc-comparison/1"
    assert doc["profile"] == "ci"
    assert len(doc["results"]) == 56
    capacity = 2 * (doc["parameters"]["max"] + 1)
    expected = {(a, "slice", n) for a in (False, True)
                for n in (31, 4096, 65536, 1048576)}
    expected.add((True, "file", 65536))
    cases = set()
    count = 0
    size = 0
    peak = 0
    copied = 0
    for row in doc["results"]:
        key = (row["case"], row["variant"])
        assert key not in cases
        cases.add(key)
        observations = {v["algorithm"]: v for v in row["observations"]}
        ref = observations["tholoscdc-ranked-r4"]
        assert len(row["streaming"]) == len(expected)
        seen = set()
        for result in row["streaming"]:
            k = (result["accelerated"], result["source"], result["read_step"])
            assert k in expected and k not in seen
            seen.add(k)
            assert result["end_offsets"] == ref["end_offsets"]
            assert result["blake3"] == row["blake3"]
            stats = result["stats"]
            assert stats["bytes"] == ref["bytes"]
            assert stats["chunks"] == ref["chunk_count"]
            assert stats["buffer_capacity"] >= capacity
            assert 0 <= stats["peak_live_bytes"] <= capacity
            assert stats["read_calls"] > 0
            assert stats["interrupted"] == 0
            assert stats["copied_bytes"] >= 0
            count += 1
            size += stats["bytes"]
            peak = max(peak, stats["peak_live_bytes"])
            copied += stats["copied_bytes"]
        assert seen == expected
    return dict(checks=count, input_bytes=size, peak_live_bytes=peak,
                logical_buffer_bytes=capacity, copied_bytes=copied)


if __name__ == "__main__":
    report = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Tholos streaming:", json.dumps(report, separators=(",", ":")))
