"""Packed Elias-Fano and sampled prefix offsets; research only."""
from array import array
from bisect import bisect_right
from itertools import accumulate
import random
import time
import json
from statistics import median

U64=(1<<64)-1

class EF:
    def __init__(self, values, sample=32):
        if sample<1 or any(not 0<=v<=U64 for v in values) or any(a>b for a,b in zip(values,values[1:])):
            raise ValueError('invalid monotone sequence')
        self.n=len(values); self.sample=sample
        self.l=max(0,(values[-1]//self.n).bit_length()-1) if self.n else 0
        self.low=bytearray((self.n*self.l+7)//8)
        self.high=bytearray(((values[-1]>>self.l)+self.n+7)//8) if self.n else bytearray()
        self.samples=array('Q')
        for i,v in enumerate(values):
            b=i*self.l; j=b//8; shift=b%8
            if self.l:
                x=(v&((1<<self.l)-1))<<shift
                for k in range((self.l+shift+7)//8):
                    self.low[j+k]|=(x>>(8*k))&255
            p=(v>>self.l)+i
            self.high[p//8]|=1<<(p%8)
            if i%sample==0: self.samples.append(p)

    def at(self,i):
        if not 0<=i<self.n: raise IndexError(i)
        p=self.samples[i//self.sample]; left=i%self.sample
        if left:
            j=p//8; w=self.high[j]&~((1<<(p%8+1))-1)
            while left>w.bit_count():
                left-=w.bit_count(); j+=1; w=self.high[j]
            for _ in range(left-1): w&=w-1
            p=j*8+(w&-w).bit_length()-1
        b=i*self.l; shift=b%8; j=b//8
        lo=(int.from_bytes(self.low[j:j+(self.l+shift+7)//8],'little')>>shift)&((1<<self.l)-1)
        return ((p-i)<<self.l)|lo

    def pred(self,x):
        a,b=0,self.n
        while a<b:
            m=(a+b)//2
            if self.at(m)<=x: a=m+1
            else: b=m
        return a-1

    def bytes(self):
        return len(self.low)+len(self.high)+self.samples.itemsize*len(self.samples)

class Checkpoints:
    def __init__(self,lengths,step=256):
        if step<1 or any(v<=0 for v in lengths): raise ValueError('invalid lengths')
        self.lengths=lengths; self.step=step; self.starts=array('Q',[0]); total=0
        for i in range(0,len(lengths),step):
            total+=sum(lengths[i:i+step]); self.starts.append(total)
    def pred(self,x):
        if not 0<=x<self.starts[-1]: raise IndexError(x)
        j=bisect_right(self.starts,x)-1; pos=self.starts[j]
        for i in range(j*self.step,min(len(self.lengths),(j+1)*self.step)):
            pos+=self.lengths[i]
            if pos>x: return i
        raise AssertionError('invalid checkpoint')
    def bytes(self): return self.starts.itemsize*len(self.starts)

def experiment():
    rng=random.Random(61102); n=65536
    cases={'constant':array('I',[131072])*n,'uniform':array('I',(rng.randrange(65536,262145) for _ in range(n))), 'mixed':array('I',(rng.randrange(1024,8193) if i<n//2 else rng.randrange(65536,262145) for i in range(n))),'outliers':array('I',(262144 if i%1024==0 else 1 for i in range(n)))}
    rows={}
    for name,lengths in cases.items():
        prefix=array('Q',[0]); prefix.extend(accumulate(lengths)); starts=prefix[:-1]
        queries=[rng.randrange(prefix[-1]) for _ in range(3000)]
        oracle=lambda x:bisect_right(starts,x)-1
        ef=EF(starts); cp=Checkpoints(lengths)
        assert all(ef.at(i)==v for i,v in enumerate(starts))
        expected=[oracle(q) for q in queries]
        report={}
        for label,fn,size in [('u64',oracle,starts.itemsize*len(starts)),('ef',ef.pred,ef.bytes()),('checkpoint',cp.pred,cp.bytes())]:
            assert [fn(q) for q in queries]==expected
            samples=[]
            for _ in range(3):
                t=time.perf_counter_ns(); result=[fn(q) for q in queries]; samples.append((time.perf_counter_ns()-t)/len(queries)); assert result==expected
            report[label]={'buffer_bytes':size,'median_batch_ns_per_query':median(samples)}
        rows[name]={'total_bytes':prefix[-1],'low_bits':ef.l,'methods':report}
    return rows

if __name__=='__main__': print(json.dumps(experiment(),indent=2))
