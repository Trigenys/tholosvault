"""Vérification indépendante des métriques et résumé par catégorie."""
import json
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

ALGS = {"fixed", "fastcdc-v2020-production", "seqcdc-scalar-rust-candidate",
        "local-score-threshold-control", "tholoscdc-ranked-r1",
        "tholoscdc-ranked-r1-accelerated", "tholoscdc-ranked-r3",
        "tholoscdc-ranked-r3-accelerated", "tholoscdc-ranked-r4",
        "tholoscdc-ranked-r4-accelerated", "tholoscdc-ranked-r4-optimized"}


def verify(doc):
    assert doc["schema"] == "tholos-cdc-comparison/1"
    assert doc["profile"] == "ci"
    assert doc["parameters"] == {"min": 65536, "avg": 131072, "max": 262144}
    assert doc["ranked_parameters"]["threshold_r1"] == 50535
    assert len(doc["results"]) == 56
    seen = set()
    totals = defaultdict(lambda: {"bytes": 0, "reuse": 0, "base_bytes": 0,
                                  "base_chunks": 0, "lost": 0, "matched": 0,
                                  "time": 0, "timed_bytes": 0, "zero_samples": 0,
                                  "unresolved_observations": 0})
    for row in doc["results"]:
        k = (row["case"], row["variant"])
        assert k not in seen
        seen.add(k)
        obs = row["observations"]
        assert len(obs) == len(ALGS) and {x["algorithm"] for x in obs} == ALGS
        by_algorithm = {o["algorithm"]: o for o in obs}
        for candidate in ("tholoscdc-ranked-r1", "tholoscdc-ranked-r3", "tholoscdc-ranked-r4"):
            scalar = by_algorithm[candidate]
            accelerated = by_algorithm[candidate + "-accelerated"]
            for field in ("end_offsets", "logical_reused_bytes", "unique_reused_bytes",
                          "unique_total_bytes", "locality"):
                assert scalar[field] == accelerated[field], (candidate, field)
        for field in ("end_offsets", "logical_reused_bytes", "unique_reused_bytes",
                      "unique_total_bytes", "locality"):
            assert by_algorithm["tholoscdc-ranked-r4"][field] == by_algorithm["tholoscdc-ranked-r4-optimized"][field], field
        for o in obs:
            ends = o["end_offsets"]
            lens = [b-a for a,b in zip([0]+ends,ends)]
            assert len(lens) == o["chunk_count"]
            assert ends and ends[-1] == o["bytes"]
            assert all(0<n<=262144 for n in lens)
            assert all(n>=65536 for n in lens[:-1])
            assert abs(sum(lens)/len(lens)-o["mean_chunk_bytes"]) < 1e-8
            assert 0<=o["logical_reused_bytes"]<=o["bytes"]
            assert len(o["chunking_ns"]) == doc["repetitions"]
            assert all(type(t) is int and t>=0 for t in o["chunking_ns"])
            t = totals[(row["kind"],o["algorithm"])]
            samples = o["chunking_ns"]
            t["zero_samples"] += samples.count(0)
            # Une mesure médiane nulle est sous la résolution du timer.
            # Ne pas inventer une durée ni publier un débit gonflé.
            if median(samples) == 0:
                t["unresolved_observations"] += 1
            else:
                t["time"] += median(samples)
                t["timed_bytes"] += o["bytes"]
            if row["variant"] == "base.bin":
                t["base_chunks"] += len(lens)
                t["base_bytes"] += o["bytes"]
            else:
                t["bytes"] += o["bytes"]
                t["reuse"] += o["logical_reused_bytes"]
                for r in o["locality"]["regions"]:
                    assert r["matched_boundaries"] + r["lost_boundaries"] == r["base_boundaries"]
                    assert r["matched_boundaries"] + r["new_boundaries"] == r["variant_boundaries"]
                    t["lost"] += r["lost_boundaries"]
                    t["matched"] += r["matched_boundaries"]
    assert len(seen)==56
    return [{"kind": k[0], "algorithm": k[1],
             "reuse_percent": 100*v["reuse"]/v["bytes"],
             "base_mean": v["base_bytes"]/v["base_chunks"],
             "lost_boundaries": v["lost"], "matched_boundaries": v["matched"],
             "zero_samples": v["zero_samples"],
             "unresolved_observations": v["unresolved_observations"],
             "mib_per_second": (v["timed_bytes"]*1e9/(v["time"]*1048576)
                                if v["time"] and not v["unresolved_observations"] else None)}
            for k,v in sorted(totals.items())]


if __name__ == "__main__":
    result = verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("TholosCDC-R:", len(result), "agrégats vérifiés")
    for row in result:
        print(json.dumps(row,separators=(",",":")))
