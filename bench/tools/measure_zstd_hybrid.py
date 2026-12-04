"""Measure the actual nine-mode hybrid against exported production recipes."""
import argparse
import hashlib
import json
from pathlib import Path
from collections import Counter
from adaptive_index import encode, decode, PAGE
from zstd_page_probe import ZstdPage

def run(path):
    raw=Path(path).read_bytes()
    doc=json.loads(raw)
    if doc['schema']!='tholos-real-recipes/1':
        raise ValueError('unknown schema')
    z=ZstdPage()
    rows=[]
    for f in doc['files']:
        refs=f['refs']
        base_size=hybrid_size=0
        modes=Counter()
        for i in range(0,len(refs),PAGE):
            v=refs[i:i+PAGE]
            base=encode(v)
            hybrid=z.encode(v,encode)
            if z.decode(hybrid,len(v),decode)!=v:
                raise ValueError('hybrid reference mismatch')
            if len(hybrid)>len(base):
                raise ValueError('hybrid expansion')
            base_size+=len(base)
            hybrid_size+=len(hybrid)
            modes[hybrid[0]]+=1
        rows.append(dict(path=f['path'],refs=len(refs),base_payload=base_size,hybrid_payload=hybrid_size,modes=dict(modes)))
    if sum(r['refs'] for r in rows)!=doc['total_refs']:
        raise ValueError('reference count mismatch')
    return dict(schema='tholos-zstd-hybrid/1',source_sha256=hashlib.sha256(raw).hexdigest(),
                zstd=z.z.ZSTD_versionString().decode(),rows=rows,
                totals={k:sum(r[k] for r in rows) for k in ('refs','base_payload','hybrid_payload')})

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--recipes',required=True)
    p.add_argument('--out',required=True)
    a=p.parse_args()
    r=run(a.recipes)
    Path(a.out).write_text(json.dumps(r,indent=2),encoding='utf-8')
    print('Zstd hybrid:',json.dumps(r['totals']))
