from itertools import product
import random

# Small exact model of R1's EOF-sensitive policy, independent of Rust.
def score(d):
    a=int.from_bytes(d[:4],'little'); b=int.from_bytes(d[4:8],'little'); m=0xffffffff
    x=((a ^ (((b<<13)|(b>>19))&m))+0x9e3779b9)&m
    x=((x^(x>>16))*0x85ebca6b)&m
    x=((x^(x>>13))*0xc2b2ae35)&m
    return x^(x>>16)
def cut(d,lo,hi,threshold):
    if len(d)<=lo:return len(d)
    limit=min(len(d),hi); best=lo; rank=0xffffffff
    for p in range(lo,limit+1):
        x=score(d[p-8:p])
        if x<=threshold:return p
        if x<=rank:best=p;rank=x
    return best if len(d)>hi else limit

def reference(d,lo,hi,t):
    i=0; out=[]
    while i<len(d):
        n=cut(d[i:],lo,hi,t);out.append((i,d[i:i+n]));i+=n
    return out

def stream(d,lo,hi,t,step):
    look=hi+1;buf=bytearray(2*look);start=end=pos=offset=0;eof=False;out=[];peak=0
    while True:
        while end-start<look and not eof:
            if end==len(buf):
                available=end-start;buf[:available]=buf[start:end];start=0;end=available
            n=min(len(buf)-end,len(d)-pos,step)
            if not n:eof=True;break
            buf[end:end+n]=d[pos:pos+n];end+=n;pos+=n;peak=max(peak,end-start)
        if start==end:break
        window=min(end-start,look);n=cut(buf[start:start+window],lo,hi,t)
        assert 0<n<=hi and n<=window
        out.append((offset,bytes(buf[start:start+n])));offset+=n;start+=n
    assert offset==len(d) and peak<=2*look
    return out

def main():
    r=random.Random(61205);checks=0
    for n in range(13):
        for word in product(range(2),repeat=n):
            d=bytes(word)
            for hi in [8,11]:
                for step in [1,3,7,32]:
                    for t in [0,0x40000000]:
                        assert stream(d,8,hi,t,step)==reference(d,8,hi,t);checks+=1
    for hi in [31,64,127,256]:
        for n in [0,1,hi-1,hi,hi+1,2*hi-1,2*hi,2*hi+1,5*hi+17]:
            for kind in range(4):
                d=bytes(0 if kind==0 else i%17 if kind==1 else r.randrange(4) if kind==2 else r.randrange(256) for i in range(n))
                for step in [1,7,hi-1,hi,hi+1,4*hi]:
                    for t in [0,0x40000000]:
                        assert stream(d,8,hi,t,step)==reference(d,8,hi,t);checks+=1
    print('model checks',checks)
if __name__=='__main__':main()
