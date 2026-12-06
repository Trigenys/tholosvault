"""Verify database snapshot provenance, integrity and calibration."""
import json
import sqlite3
import sys
from pathlib import Path
from statistics import median
from contextlib import closing
from prepare_real_versions import digest
from prepare_db_snapshots import PINS, SOURCE


def verify(doc, root=None):
    assert doc["schema"] == "tholos-db-archive-probe/1"
    m = doc["source_manifest"]
    assert m["schema"] == "tholos-db-snapshots/1" and m["source"] == SOURCE
    assert m["page_size"] == 4096
    assert len(m["sources"]) == 2 and len(m["snapshots"]) == len(doc["files"]) == 4
    for s, (phase, pin) in zip(m["sources"], PINS):
        assert (s["phase"], s["commit"]) == (phase, pin)
        assert s["rows"] > 0 and s["reviewed"] == s["rows"]//97
        assert len(bytes.fromhex(s["sha256"])) == 32
        for variant in ("base", "edited"):
            i = (0 if phase == "train" else 2) + (variant == "edited")
            row, observed = m["snapshots"][i], doc["files"][i]
            path = f"{phase}/{variant}.sqlite"
            assert row["path"] == observed["path"] == path
            assert row["bytes"] == observed["bytes"]
            assert (1<<20) <= row["bytes"] <= (128<<20)
            assert len(bytes.fromhex(row["sha256"])) == len(bytes.fromhex(observed["blake3"])) == 32
            assert observed["r4_refs"] > 0
            if root is not None:
                p = root/path
                assert p.stat().st_size == row["bytes"] and digest(p) == row["sha256"]
                with closing(sqlite3.connect(p)) as conn:
                    assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                    assert conn.execute("PRAGMA page_size").fetchone()[0] == 4096
                    assert conn.execute("SELECT COUNT(*) FROM observations").fetchone()[0] == s["rows"]
                    assert conn.execute("SELECT SUM(review) FROM observations").fetchone()[0] == (s["reviewed"] if variant=="edited" else 0)
                    if variant == "edited":
                        assert conn.execute("SELECT COUNT(*) FROM audit").fetchone()[0] == s["reviewed"]
    assert doc["min"] == 65536 and doc["max"] == 262144
    assert doc["r4_avg"] == 131072 and doc["tolerance"] == .05
    assert doc["train_bytes"] == sum(x["bytes"] for x in doc["files"][:2])
    target = doc["train_r4_refs"]
    assert target == sum(x["r4_refs"] for x in doc["files"][:2])
    c = doc["candidates"]
    assert [x["avg"] for x in c] == [n*1024 for n in range(64, 257, 8)]
    assert all(type(x["refs"]) is int and x["refs"] > 0 for x in c)
    selected = min(c, key=lambda x: (abs(target/x["refs"]-1), x["avg"]))
    assert doc["selected_avg"] == selected["avg"]
    train_error = abs(target/selected["refs"]-1)
    h = doc["holdout"]
    assert h["kind"] == "sqlite-db-snapshots" and h["input_files"] == 2
    assert h["input_bytes"] == sum(x["bytes"] for x in doc["files"][2:])
    methods = {"fastcdc-production", "fastcdc-calibrated", "r4-optimized"}
    by = {(x["method"], x["parity_percent"]): x for x in h["methods"]}
    assert len(by) == len(h["methods"]) == 6
    assert set(by) == {(m, p) for m in methods for p in (0, 5)}
    for method in methods:
        base = by[method, 0]["outcome"]
        for parity in (0, 5):
            row = by[method, parity]
            o = row["outcome"]
            assert o["files"] == 2 and o["input_bytes"] == h["input_bytes"]
            assert row["chunk_avg_parameter"] == (selected["avg"] if method == "fastcdc-calibrated" else 131072)
            assert 0 < o["unique_chunks"] <= o["refs"]
            assert o["archive_bytes"] == o["payload_bytes"] + o["metadata_bytes"] + o["parity_bytes"]
            assert (o["parity_bytes"] == 0) == (parity == 0)
            for k in ("refs", "unique_chunks", "root", "payload_bytes", "metadata_bytes"):
                assert o[k] == base[k]
            assert len(bytes.fromhex(o["root"])) == len(bytes.fromhex(o["archive_blake3"])) == 32
            assert len(row["elapsed_ns_raw"]) == 3
            assert all(type(t) is int and t >= 0 for t in row["elapsed_ns_raw"])
    f = by["fastcdc-calibrated", 5]["outcome"]
    r = by["r4-optimized", 5]["outcome"]
    assert r["refs"] == sum(x["r4_refs"] for x in doc["files"][2:])
    error = abs(r["refs"]/f["refs"]-1)
    if selected["avg"] == 131072:
        for parity in (0, 5):
            assert by["fastcdc-production", parity]["outcome"] == by["fastcdc-calibrated", parity]["outcome"]
    def speed(method):
        t = median(by[method, 5]["elapsed_ns_raw"])
        return h["input_bytes"]*1e9/(1048576*t) if t else None
    return dict(train_bytes=doc["train_bytes"], holdout_bytes=h["input_bytes"],
                selected_avg=selected["avg"], train_error=train_error,
                holdout_error=error, comparable=train_error <= .05 and error <= .05,
                fast_mean=h["input_bytes"]/f["refs"], r4_mean=h["input_bytes"]/r["refs"],
                fast_archive_bytes=f["archive_bytes"], r4_archive_bytes=r["archive_bytes"],
                default_archive_bytes=by["fastcdc-production", 5]["outcome"]["archive_bytes"],
                storage_gain=1-r["archive_bytes"]/f["archive_bytes"],
                fast_mib_s=speed("fastcdc-calibrated"), r4_mib_s=speed("r4-optimized"))


if __name__ == "__main__":
    report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    print("Tholos database archive:", json.dumps(verify(report, Path(sys.argv[2])), separators=(",", ":")))
