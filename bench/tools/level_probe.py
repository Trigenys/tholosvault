"""Experimental fixed-level recompression; no production format changes."""
from hashlib import sha256
from itertools import groupby, product
import random
import json


def compact(data, cap=256, passes=12):
    if cap < 1 or passes < 1:
        raise ValueError('invalid parameters')
    nodes = [bytes([v]) for v in data]
    stats = []
    for level in range((cap-1).bit_length()+1):
        limit = min(cap, 1 << level)
        for phase in range(passes):
            b = []
            for token, g in groupby(nodes):
                count = sum(1 for _ in g)
                b.append(token * count if len(token) <= limit else token)
                if len(token) > limit:
                    b.extend([token] * (count-1))
            colors = [sha256(b'fixed-level-v1'+level.to_bytes(4,'little')+phase.to_bytes(4,'little')+t).digest()[0]&1 for t in b]
            out=[]
            i=0
            while i<len(b):
                if i+1<len(b) and colors[i]==0 and colors[i+1]==1 and len(b[i])+len(b[i+1])<=limit:
                    out.append(b[i]+b[i+1]); i+=2
                else:
                    out.append(b[i]); i+=1
            nodes=out
        stats.append(len(nodes))
    assert b''.join(nodes)==data
    return nodes, stats


def physical(nodes, cap):
    return [t[i:i+cap] for t in nodes for i in range(0,len(t),cap)]


def periodic_physical(nodes, cap):
    out = []
    for t in nodes:
        if len(t) <= cap:
            out.append(t)
            continue
        pi = [0] * len(t)
        for i in range(1,len(t)):
            j=pi[i-1]
            while j and t[i]!=t[j]:
                j=pi[j-1]
            if t[i]==t[j]:
                j+=1
            pi[i]=j
        p=len(t)-pi[-1]
        if p > cap or len(t)<2*p:
            out.extend(physical([t],cap))
            continue
        motif=t[:p]
        shift=min(range(p),key=lambda i:motif[i:]+motif[:i])
        if shift:
            out.append(t[:shift])
        step=cap//p*p
        out.extend(t[i:i+step] for i in range(shift,len(t),step))
    return out


def boundaries(nodes):
    pos=0; result=set()
    for t in nodes:
        pos+=len(t); result.add(pos)
    return result


def locality(a,b,lo,hi,newlen):
    delta=newlen-(hi-lo)
    x=boundaries(a); y=boundaries(b)
    n=sum(map(len,a)); m=sum(map(len,b))
    x={p for p in x if 0<p<n and (p<lo or p>hi)}
    y={p if p<lo else p-delta for p in y if 0<p<m and (p<lo or p>lo+newlen)}
    diff=x^y
    return {'lost':len(x-y),'new':len(y-x),'radius':max((lo-p if p<lo else p-hi for p in diff),default=0),'common':len(x&y)}


def experiment():
    count=0
    for n in range(1,9):
        for t in product(range(2),repeat=n):
            d=bytes(t)
            for cap in (1,2,4,8):
                a,_=compact(d,cap,2)
                for p in (physical(a,cap),periodic_physical(a,cap)):
                    assert b''.join(p)==d and all(0<len(x)<=cap for x in p)
                assert compact(d,cap,2)[0]==a
                count+=1
    rng=random.Random(61097)
    n=8192
    cases={'random':bytes(rng.randrange(256) for _ in range(n)), 'constant':bytes(n), 'period17':bytes(i%17 for i in range(n)), 'mixed':bytes(rng.randrange(256) for _ in range(1024))+b'abc'*2048+bytes(rng.randrange(256) for _ in range(1024))}
    rows={}
    for label,d in cases.items():
        a,stats=compact(d); p=physical(a,256); pp=periodic_physical(a,256); pos=n//2
        edits={}
        for name,lo,hi,repl in [('insert',pos,pos,b'X'*127),('delete',pos,pos+127,b''),('replace',pos,pos+127,b'X'*127)]:
            new=d[:lo]+repl+d[hi:]; b,_=compact(new); q=physical(b,256); qq=periodic_physical(b,256)
            assert b''.join(qq)==new and all(0<len(x)<=256 for x in qq)
            assert b''.join(q)==new and all(0<len(x)<=256 for x in q)
            bp=set(p); bpp=set(pp)
            edits[name]={'logical':locality(a,b,lo,hi,len(repl)),'physical':locality(p,q,lo,hi,len(repl)),'reuse':sum(len(t) for t in q if t in bp)/len(new),'periodic_physical':locality(pp,qq,lo,hi,len(repl)),'periodic_reuse':sum(len(t) for t in qq if t in bpp)/len(new)}
        rows[label]={'logical_nodes':len(a),'physical_chunks':len(p),'max_logical':max(map(len,a)),'min_physical':min(map(len,p)),'mean_physical':n/len(p),'levels':stats,'edits':edits}
    return {'checks':count,'cases':rows}


if __name__=='__main__':
    print(json.dumps(experiment(),indent=2))
