"""Experimental page codec for ordered u32 references; not a vault format."""
import struct
from itertools import groupby
from collections import Counter
import random
import json
import zlib

PAGE = 256
HEADER = struct.Struct('<4sII')


def raw(values):
    return struct.pack('<' + 'I'*len(values), *values)


def encode_page(values):
    n = len(values)
    opts = [b'\x00' + raw(values)]
    for p in range(1, n//2+1):
        if values[p:] == values[:-p]:
            opts.append(b'\x01' + struct.pack('<H',p) + raw(values[:p]))
            break
    runs = [(k, len(list(g))) for k,g in groupby(values)]
    opts.append(b'\x02' + b''.join(struct.pack('<IH', k,c) for k,c in runs))
    dictionary = sorted(set(values))
    width = (len(dictionary)-1).bit_length()
    ids = {v:i for i,v in enumerate(dictionary)}
    packed = sum(ids[v] << (width*i) for i,v in enumerate(values))
    opts.append(b'\x03' + struct.pack('<H',len(dictionary)) + raw(dictionary)
                + packed.to_bytes((n*width+7)//8,'little'))
    return min(opts,key=lambda x:(len(x),x[0]))


def decode_page(page,n):
    if not 1 <= n <= PAGE or not page:
        raise ValueError('invalid page')
    mode, data = page[0],page[1:]
    def words(b):
        if len(b)%4:
            raise ValueError('misaligned words')
        return list(struct.unpack('<'+'I'*(len(b)//4),b))
    if mode == 0:
        out = words(data)
    elif mode == 1:
        if len(data)<2:
            raise ValueError('short period')
        p = struct.unpack_from('<H',data)[0]
        if not 1<=p<=n//2 or len(data)!=2+4*p:
            raise ValueError('invalid period')
        motif = words(data[2:])
        out = (motif*((n+p-1)//p))[:n]
    elif mode == 2:
        if len(data)%6 or len(data)>6*n:
            raise ValueError('invalid runs')
        out = []
        for v,c in struct.iter_unpack('<IH',data):
            if not 1<=c<=n-len(out):
                raise ValueError('invalid count')
            out.extend([v]*c)
    elif mode == 3:
        if len(data)<2:
            raise ValueError('short dictionary')
        d = struct.unpack_from('<H',data)[0]
        if not 1<=d<=n:
            raise ValueError('invalid dictionary size')
        w=(d-1).bit_length()
        if len(data)!=2+4*d+(n*w+7)//8:
            raise ValueError('invalid packed size')
        dictionary=words(data[2:2+4*d])
        if dictionary!=sorted(set(dictionary)):
            raise ValueError('invalid dictionary order')
        bits=int.from_bytes(data[2+4*d:],'little')
        if bits>>(n*w):
            raise ValueError('invalid padding')
        out=[]
        for i in range(n):
            k=(bits>>(w*i))&((1<<w)-1)
            if k>=d:
                raise ValueError('invalid dictionary id')
            out.append(dictionary[k])
    else:
        raise ValueError('unknown mode')
    if len(out)!=n:
        raise ValueError('wrong page count')
    return out


def encode(values):
    pages = [encode_page(values[i:i+PAGE]) for i in range(0,len(values),PAGE)]
    offsets=[0]
    for p in pages:
        offsets.append(offsets[-1]+len(p))
    return HEADER.pack(b'TRG1',len(values),len(pages))+raw(offsets)+b''.join(pages)


class Reader:
    def __init__(self, data):
        if len(data)<HEADER.size:
            raise ValueError('short header')
        magic,self.n,count=HEADER.unpack_from(data)
        if magic!=b'TRG1' or count!=(self.n+PAGE-1)//PAGE:
            raise ValueError('invalid header')
        self.start=HEADER.size+4*(count+1)
        if self.start>len(data):
            raise ValueError('short directory')
        self.data=data
        self.offsets=struct.unpack_from('<'+'I'*(count+1),data,HEADER.size)
        if self.offsets[0]!=0 or self.offsets[-1]!=len(data)-self.start:
            raise ValueError('invalid extent')
        if any(not 1<=b-a<=1+4*PAGE for a,b in zip(self.offsets,self.offsets[1:])):
            raise ValueError('invalid page extent')

    def page(self,i):
        if not 0<=i<len(self.offsets)-1:
            raise IndexError(i)
        a,b=self.offsets[i:i+2]
        return decode_page(self.data[self.start+a:self.start+b],min(PAGE,self.n-i*PAGE))

    def at(self,i):
        if not 0<=i<self.n:
            raise IndexError(i)
        return self.page(i//PAGE)[i%PAGE]


def experiment():
    rng=random.Random(61100)
    n=16384
    cases={'constant':[12345]*n,'period17':[100000+i%17 for i in range(n)],
           'runs':[100000+i//64 for i in range(n)],
           'small_alphabet':[rng.randrange(16) for _ in range(n)],
           'sequential':list(range(n)),
           'random_u32':[rng.getrandbits(32) for _ in range(n)]}
    rows={}
    for name,v in cases.items():
        payload=encode(v); r=Reader(payload)
        assert [x for i in range(len(r.offsets)-1) for x in r.page(i)]==v
        for _ in range(500):
            i=rng.randrange(n); assert r.at(i)==v[i]
        rows[name]={'raw':len(raw(v)),'paged':len(payload),'zlib_whole':len(zlib.compress(raw(v),6)),
                    'modes':dict(Counter(payload[r.start+a] for a in r.offsets[:-1]))}
    return rows

if __name__=='__main__':
    print(json.dumps(experiment(),indent=2))
