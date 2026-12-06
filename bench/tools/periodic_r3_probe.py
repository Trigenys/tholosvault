"""Independent R3 pilot. Requires NumPy; not a production dependency."""
import numpy as np
import hashlib
import json

M=(1<<64)-1
class Rng:
    def __init__(self,s): self.x=(s*0x9E3779B97F4A7C15 & M)|1
    def next(self):
        x=self.x; x^=x>>12; x^=(x<<25)&M; x^=x>>27; self.x=x
        return x*0x2545F4914F6CDD1D & M
    def fill(self,n):
        return b''.join(self.next().to_bytes(8,'little') for _ in range((n+7)//8))[:n]

def corpus(k,s,n):
    r=Rng(s)
    if k=='zero': return bytes(n)
    if k=='constant': return b'\xaa'*n
    if k.startswith('period'):
        p=int(k[6:]); m=r.fill(p); return (m*((n+p-1)//p))[:n]
    if k=='low4': return bytes(r.next()%4 for _ in range(n))
    if k=='mixed':
        return b''.join(bytes(min(65536,n-i)) if (i//65536)%2==0 else r.fill(min(65536,n-i)) for i in range(0,n,65536))
    return r.fill(n)

def scores(data):
    a=np.frombuffer(data,dtype=np.uint8).astype(np.uint32)
    n=max(0,len(data)-7); x=np.zeros(n,dtype=np.uint32); y=x.copy()
    for j in range(4):
        x|=a[j:j+n]<<(8*j);y|=a[j+4:j+4+n]<<(8*j)
    x^=(y<<13)|(y>>19);x+=np.uint32(0x9e3779b9)
    x^=x>>16;x*=np.uint32(0x85ebca6b);x^=x>>13;x*=np.uint32(0xc2b2ae35);x^=x>>16
    return x

def period(sample):
    start=1
    for _ in range(8):
        p=sample.find(sample[:8],start,4096+8)
        if p<0:return None
        if sample[p:]==sample[:-p]:return p
        start=p+1
    return None

def booth(a):
    n=len(a); aa=a+a; i,j,k=0,1,0
    while i<n and j<n and k<n:
        if aa[i+k]==aa[j+k]: k+=1; continue
        if aa[i+k]>aa[j+k]:
            i+=k+1
            if i==j:i+=1
        else:
            j+=k+1
            if i==j:j+=1
        k=0
    return min(i,j)

def fallback(d,start,limit,mode):
    sample=d[limit-8192:limit]; p=period(sample)
    if p is None: return None
    if mode=='phase':
        phase=booth(sample[:p]); return limit-((8192-phase)%p)
    if mode=='target':
        t=start+131072; return t-((t-(limit-8192+booth(sample[:p])))%p)
    if mode=='max': return limit
    raise ValueError(mode)

def split(d,mode):
    s=scores(d); n=len(d); end=0; cuts=[]
    while n-end>65536:
        a=end+65536;b=min(n,end+262144);w=s[a-8:b-7];match=np.flatnonzero(w<=50535)
        if len(match):c=a+int(match[0])
        elif n-end<=262144:break
        else:
            c=fallback(d,end,b,mode) if mode!='r1' else None
            if c is None or c<a:c=b-int(np.argmin(w[::-1]))
        assert a<=c<=b;cuts.append(c);end=c
    if end<n:cuts.append(n)
    return cuts

def keys(d,c):
    return [(hashlib.sha256(d[a:b]).digest(),b-a) for a,b in zip([0]+c,c)]

def variants(d,seed,sub=False):
    n=len(d);at=n//3+seed%61;ex=Rng(seed^0x43444301).fill(127);f=n//4+19;t=n//4*3+13
    out=[
        ('insert',d[:at]+ex+d[at:],[(0,at,0),(at,n,at+127)]),
        ('delete',d[:at]+d[at+127:],[(0,at,0),(at+127,n,at)]),
        ('move',d[:f]+d[f+4096:t]+d[f:f+4096]+d[t:],[(0,f,0),(f+4096,t,f),(f,f+4096,t-4096),(t,n,t)])
    ]
    if sub: out.append(('replace',d[:at]+ex+d[at+127:],[(0,at,0),(at+127,n,at+127)]))
    return out

def run(seeds,n,sub):
    kinds=['zero','constant','period17','period4096','low4','random','mixed'];out={}
    for k in kinds:
        rows={m:[0,0,0,0,0] for m in ['r1','phase','target','max']}
        for seed in seeds:
            d=corpus(k,seed,n);vs=variants(d,seed,sub)
            for m,r in rows.items():
                c=split(d,m);K=set(keys(d,c));r[2]+=len(c)
                for _,v,regs in vs:
                    cv=split(v,m)
                    sizes=[b-a for a,b in zip([0]+cv,cv)]
                    assert sum(sizes)==len(v) and all(0<x<=262144 for x in sizes)
                    assert all(x>=65536 for x in sizes[:-1])
                    r[0]+=sum(l for h,l in keys(v,cv) if (h,l) in K);r[1]+=len(v)
                    for a,b,z in regs:
                        assert d[a:b]==v[z:z+b-a]
                        X={x-a for x in c if a<x<b};Y={x-z for x in cv if z<x<z+b-a}
                        r[3]+=len(X-Y);r[4]+=len(X&Y)
        out[k]={m:{'reuse':round(100*r[0]/r[1],3),'mean':round(n*len(seeds)/r[2],1),'lost':r[3],'matched':r[4]} for m,r in rows.items()}
    return out

if __name__=='__main__':
    import sys
    assert Rng(1).next()==973819730272012410
    print(json.dumps(run([11,23],1<<20,False),indent=2))
    if '--holdout' in sys.argv:
        print(json.dumps(run([61141,61142,61143],2<<20,True),indent=2))
