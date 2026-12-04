"""Independent nearest-rank verification of native checkpoint evidence."""
import json
import sys
from pathlib import Path


def verify(doc):
    if doc["schema"] != "tholos-checkpoint-native/1":
        raise ValueError("schema")
    if doc["archive_span_validation"]["checks"] <= 0:
        raise ValueError("missing production span checks")
    if len(doc["cases"]) != 8:
        raise ValueError("case count")
    rows = []
    seen = set()
    for c in doc["cases"]:
        key = (c["name"], c["refs"])
        if key in seen:
            raise ValueError("duplicate case")
        seen.add(key)
        steps = [1,16,32,64,128,256]
        if [b["step"] for b in c["builds"]] != steps:
            raise ValueError("builds")
        for b in c["builds"]:
            if b["buffer_bytes"] < 8*((c["refs"]+b["step"]-1)//b["step"]):
                raise ValueError("buffer smaller than logical storage")
            if len(b["build_ns_raw"]) != doc["repeats"]:
                raise ValueError("build samples")
        if [t["trace"] for t in c["traces"]] != ["bytes","indices","sequential"]:
            raise ValueError("trace coverage")
        for t in c["traces"]:
            if [m["step"] for m in t["methods"]] != steps:
                raise ValueError("method coverage")
            if t["queries"] != doc["queries_per_trace"]:
                raise ValueError("query count")
            baseline = t["methods"][0]["p95_ns"]
            for m in t["methods"]:
                s = sorted(m["query_ns_raw"])
                n = doc["repeats"]*t["queries"]
                if len(s)!=n or any(type(v) is not int or v<0 for v in s):
                    raise ValueError("raw samples")
                if len(m["batch_ns_raw"])!=doc["repeats"]:
                    raise ValueError("batch samples")
                for p in (50,95,99):
                    if m[f"p{p}_ns"] != s[(p*n+99)//100-1]:
                        raise ValueError("percentile disagreement")
                rows.append(dict(case=c["name"],refs=c["refs"],trace=t["trace"],step=m["step"],
                                 p95_ns=m["p95_ns"],p95_ratio=m["p95_ns"]/baseline if baseline else None))
    return rows

if __name__=="__main__":
    rows=verify(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
    print("Native checkpoint evidence:",len(rows),"series independently verified")
    for row in rows:
        print(json.dumps(row,separators=(",",":")))
