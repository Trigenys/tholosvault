"""Oracle exploratoire NumPy ; commande : python ranked_probe.py [--r2]."""
import argparse
import numpy as np
import hashlib
import json


def scores(data):
    n=len(data)
    a=np.frombuffer(data,dtype=np.uint8).astype(np.uint32)
    x=np.zeros(max(0,n-7),dtype=np.uint32)
    y=x.copy()
    for j in range(4):
        x|=a[j:j+len(x)]<<(8*j)
        y|=a[j+4:j+4+len(y)]<<(8*j)
    x^=(y<<13)|(y>>19)
    x+=np.uint32(0x9e3779b9)
    x^=x>>16
    x*=np.uint32(0x85ebca6b)
    x^=x>>13
    x*=np.uint32(0xc2b2ae35)
    x^=x>>16
    return x


def split(s,n,avg,threshold,ranked):
    lo=avg//2
    hi=avg*2
    end=0
    cuts=[]
    while n-end>hi:
        a=end+lo
        b=end+hi
        w=s[a-8:b-7]
        match=np.flatnonzero(w<=threshold)
        if len(match):
            end=a+int(match[0])
        elif ranked==2:
            matches=np.flatnonzero(w==w.min())
            end=a+int(matches[np.argmin(np.abs(matches-(avg-lo)))])
        elif ranked:
            end=b-int(np.argmin(w[::-1]))
        else:
            end=b
        cuts.append(end)
    while n-end>lo:
        a=end+lo
        b=n
        match=np.flatnonzero(s[a-8:b-7]<=threshold)
        if len(match):
            end=a+int(match[0])
        else:
            break
        cuts.append(end)
    if end<n:
        cuts.append(n)
    return cuts


def keys(data,cuts):
    return [(hashlib.sha256(data[a:b]).digest(),b-a)
            for a,b in zip([0]+cuts,cuts)]


def corpus(kind,seed,n):
    rng=np.random.default_rng(seed)
    if kind=='zero': return bytes(n)
    if kind=='constant': return b'\xaa'*n
    if kind.startswith('period'):
        p=int(kind[6:])
        m=rng.bytes(p)
        return (m*((n+p-1)//p))[:n]
    if kind=='low4': return rng.integers(0,4,n,dtype=np.uint8).tobytes()
    if kind=='mixed':
        return b''.join(bytes(min(65536,n-i)) if (i//65536)%2==0
                        else rng.bytes(min(65536,n-i))
                        for i in range(0,n,65536))
    return rng.bytes(n)


def run(r2=False):
    avg=131072
    n=4*1024*1024
    shift=100 if r2 else 0
    train=[scores(corpus('random',seed+shift,n)) for seed in [61111,61112,61113]]
    hold=[scores(corpus('random',seed+shift,n)) for seed in [61121,61122,61123]]
    cfg={}
    for ranked in (False,2 if r2 else True):
        grid=[int(2**b) for b in np.linspace(13,19,49)]
        def mean(th,ss):
            return n*len(ss)/sum(len(split(s,n,avg,th,ranked)) for s in ss)
        t=min(grid,key=lambda x:(abs(mean(x,train)-avg),x))
        cfg[str(ranked)]=(t,mean(t,train),mean(t,hold))
    rows={}
    cases=['zero','constant','period17','period4096','low4','random','mixed']
    n=2*1024*1024
    for k in cases:
        rows[k]={}
        for label in ['fixed','False','2' if r2 else 'True']:
            total=reused=lost=common=chunks=base_bytes=maxlen=0
            for seed in [61131+shift,61132+shift,61133+shift]:
                d=corpus(k,seed,n)
                at=n//3+seed%61
                extra=np.random.default_rng(seed+100).bytes(127)
                variants=[
                    (d[:at]+extra+d[at:],[(0,at,0),(at,n,at+127)]),
                    (d[:at]+d[at+127:],[(0,at,0),(at+127,n,at)]),
                    (d[:at]+extra+d[at+127:],[(0,at,0),(at+127,n,at+127)]),
                    (d[:n//4]+d[n//4+4096:3*n//4]+d[n//4:n//4+4096]+d[3*n//4:],
                     [(0,n//4,0),(n//4+4096,3*n//4,n//4),
                      (n//4,n//4+4096,3*n//4-4096),(3*n//4,n,3*n//4)])]
                def cut(x):
                    if label=='fixed': return list(range(avg,len(x),avg))+[len(x)]
                    mode=2 if label=='2' else label=='True'
                    return split(scores(x),len(x),avg,cfg[label][0],mode)
                c=cut(d)
                K=set(keys(d,c))
                chunks+=len(c)
                base_bytes+=n
                for v,regions in variants:
                    cv=cut(v)
                    sz=[b-a for a,b in zip([0]+cv,cv)]
                    assert sum(sz)==len(v) and max(sz)<=2*avg
                    assert all(x>=avg//2 for x in sz[:-1])
                    maxlen=max(maxlen,max(sz))
                    reused+=sum(l for h,l in keys(v,cv) if (h,l) in K)
                    total+=len(v)
                    for a,b,z in regions:
                        assert d[a:b]==v[z:z+b-a]
                        X={p-a for p in c if a<p<b}
                        Y={p-z for p in cv if z<p<z+b-a}
                        lost+=len(X-Y)
                        common+=len(X&Y)
            rows[k][label]={'reuse':round(100*reused/total,3),
                           'matched':common,'lost':lost,
                           'base_mean':round(base_bytes/chunks,1),'max':maxlen}
    return {'calibration':cfg,'results':rows}


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--r2',action='store_true')
    print(json.dumps(run(p.parse_args().r2),indent=2))
