"""Compare real exported recipes; no archive rewrites."""
import argparse
from bisect import bisect_right
from collections import Counter
import hashlib
from itertools import accumulate
import json
from pathlib import Path
import random
from adaptive_index import ByteIndex, decode, PAGE
from reference_probe import encode_page

def run(path):
    raw=Path(path).read_bytes()
    source=json.loads(raw)
    if source['schema']!='tholos-real-recipes/1':
        raise ValueError('unknown source')
    lengths=source['lengths']
    rows=[]
    rng=random.Random(61101)
    for f in source['files']:
        refs=f['refs']
        idx=ByteIndex(refs,lengths)
        prefix=[0]+list(accumulate(lengths[r] for r in refs))
        if idx.starts[-1]!=f['size'] or prefix[-1]!=f['size']:
            raise ValueError('file size mismatch')
        decoded=[r for i,p in enumerate(idx.pages) for r in decode(p,min(PAGE,len(refs)-i*PAGE))]
        if decoded!=refs:
            raise ValueError('recipe mismatch')
        offsets=prefix[:-1]+[p-1 for p in prefix[1:]]
        if f['size']:
            offsets.extend(rng.randrange(f['size']) for _ in range(100))
        for offset in offsets:
            k=bisect_right(prefix,offset)-1
            if idx.locate(offset)!=(k,refs[k],offset-prefix[k]):
                raise ValueError('offset mismatch')
        # compare same modeled directory overhead for original four modes
        old=sum(len(encode_page(refs[i:i+PAGE])) for i in range(0,len(refs),PAGE))
        directory=16+12*(len(idx.pages)+1)
        rows.append(dict(path=f['path'],refs=len(refs),root=f['root'],
                         raw_refs_bytes=4*len(refs),raw_refs_plus_starts_bytes=12*len(refs),
                         original_page_model=directory+old,adaptive_model=idx.size_model(),
                         best_raw_or_adaptive_model=1+min(12*len(refs),idx.size_model()),
                         modes=dict(Counter(p[0] for p in idx.pages)),offset_checks=len(offsets)))
    if sum(r['refs'] for r in rows)!=source['total_refs']:
        raise ValueError('reference count mismatch')
    return dict(schema='tholos-adaptive-index/1',source_sha256=hashlib.sha256(raw).hexdigest(),
                archive_root=source['archive_root'],archive_bytes=source['archive_bytes'],
                chunk_profile=source['chunk_profile'],files=rows,
                totals={key:sum(r[key] for r in rows) for key in
                        ('refs','raw_refs_bytes','raw_refs_plus_starts_bytes','original_page_model','adaptive_model','best_raw_or_adaptive_model','offset_checks')})

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--recipes',required=True)
    p.add_argument('--out',required=True)
    args=p.parse_args()
    report=run(args.recipes)
    Path(args.out).write_text(json.dumps(report,indent=2),encoding='utf-8')
    print('Adaptive Index:',json.dumps(report['totals']))
