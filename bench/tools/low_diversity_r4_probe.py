"""Independent NumPy pilot of R4, same corpus PRNG and edits."""
import numpy as np
import hashlib, json
M=(1<<64)-1
MIN=65536; AVG=131072; MAX=262144; PRIMARY=50535
class Rng:
    def __init__(self,s): self.x=(s*0x9E3779B97F4A7C15 & M)|1
    def next(self):
        x=self.x; x^=x>>12; x^=(x<<25)&M; x^=x>>27; self.x=x
        return x*0x2545F4914F6CDD1D & M
    def fill(self,n): return b''.join(self.next().to_bytes(8,'little') for _ in range((n+7)//8))[:n]
def corpus(k,s,n):
    r=Rng(s)
    if k=='zero': return bytes(n)
    if k=='constant': return b'\xaa'*n
    if k.startswith('period'):
        p=int(k[6:]); m=r.fill(p); return (m*((n+p-1)//p))[:n]
    if k=='low4': return bytes(r.next()%4 for _ in range(n))
    if k=='mixed': return b''.join(bytes(min(65536,n-i)) if (i//65536)%2==0 else r.fill(min(65536,n-i)) for i in range(0,n,65536))
    return r.fill(n)
def mix(x):
    x=x.copy(); x^=x>>16; x*=np.uint32(0x85ebca6b); x^=x>>13; x*=np.uint32(0xc2b2ae35); x^=x>>16; return x
def scores(d):
    a=np.frombuffer(d,dtype=np.uint8).astype(np.uint32); n=max(0,len(d)-7); x=np.zeros(n,dtype=np.uint32); y=x.copy()
    for j in range(4): x|=a[j:j+n]<<(8*j);y|=a[j+4:j+4+n]<<(8*j)
    x^=(y<<13)|(y>>19);x+=np.uint32(0x9e3779b9);return mix(x)
def extended(s):
    a=s[:-8];b=s[8:];return mix(a ^ ((b<<7)|(b>>25)) ^ np.uint32(0x243f6a88))
def period(sample):
    start=1
    for _ in range(8):
        p=sample.find(sample[:8],start,4104)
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
def split(d,s,e,th=None):
    n=len(d); end=0; cuts=[]; rescues=0
    while n-end>MIN:
        a=end+MIN;b=min(n,end+MAX);w=s[a-8:b-7];match=np.flatnonzero(w<=PRIMARY)
        if len(match):c=a+int(match[0])
        elif n-end<=MAX:break
        else:
            sample=d[b-8192:b];p=period(sample)
            if p is not None:c=b-((8192-booth(sample[:p]))%p)
            else:
                c=b-int(np.argmin(w[::-1]))
                if th is not None and 2<=len(set(sample))<=4:
                    match=np.flatnonzero(e[a-16:b-15]<=th)
                    if len(match):c=a+int(match[0]);rescues+=1
        assert a<=c<=b;cuts.append(c);end=c
    if end<n:cuts.append(n)
    assert all(0<b-a<=MAX and (b-a>=MIN or b==n) for a,b in zip([0]+cuts,cuts))
    return cuts,rescues
def prep(d):
    s=scores(d);return d,s,extended(s)
def variants(d,seed,sub=False):
    n=len(d);at=n//3+seed%61;ex=Rng(seed^0x43444301).fill(127);f=n//4+19;t=n//4*3+13
    out=[d[:at]+ex+d[at:],d[:at]+d[at+127:],d[:f]+d[f+4096:t]+d[f:f+4096]+d[t:]]
    if sub:out.append(d[:at]+ex+d[at+127:])
    return out
def keys(d,c):return [(hashlib.sha256(d[a:b]).digest(),b-a) for a,b in zip([0]+c,c)]
def calibration():
    n=4<<20
    train=[prep(np.random.default_rng(s).integers(0,4,n,dtype=np.uint8).tobytes()) for s in [61201,61202,61203]]
    hold=[prep(np.random.default_rng(s).integers(0,4,n,dtype=np.uint8).tobytes()) for s in [61211,61212,61213]]
    def mean(th,items):return sum(len(i[0]) for i in items)/sum(len(split(*i,th)[0]) for i in items)
    grid=[int(2**b) for b in np.linspace(13,19,49)]
    target=149796.57142857142
    r=min(grid,key=lambda x:(abs(mean(x,train)-target),x))
    return r,mean(r,train),mean(r,hold),mean(None,train),mean(None,hold)
def evaluate(seeds,n,th,sub):
    out={}
    for k in ['zero','constant','period17','period4096','low4','random','mixed']:
        rs={m:[0,0,0,0,0,0] for m in ['r3','r4']}
        for seed in seeds:
            d=corpus(k,seed,n);a=prep(d);vs=[prep(v) for v in variants(d,seed,sub)]
            for m,r in rs.items():
                t=th if m=='r4' else None;c,rc=split(*a,t);K=set(keys(d,c));r[2]+=len(c);r[5]+=rc
                for v,s,e in vs:
                    cv,rc=split(v,s,e,t);r[0]+=sum(l for h,l in keys(v,cv) if (h,l) in K);r[1]+=len(v);r[3]+=len(cv);r[4]+=rc
        out[k]={m:{'reuse':round(100*r[0]/r[1],3),'base_mean':round(n*len(seeds)/r[2],1),'edited_mean':round(r[1]/r[3],1),'rescue_edited':r[4],'rescue_base':r[5]} for m,r in rs.items()}
    return out
if __name__=='__main__':
    assert Rng(1).next()==973819730272012410
    cfg=calibration();print('calibration',cfg,flush=True)
    print('ci',json.dumps(evaluate([11,23],1<<20,cfg[0],False)),flush=True)
    print('hold',json.dumps(evaluate([61221,61222,61223],2<<20,cfg[0],True)),flush=True)
