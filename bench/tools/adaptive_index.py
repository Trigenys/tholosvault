"""Experimental page codecs and byte-offset index, independent of production."""
from bisect import bisect_right
from itertools import accumulate
import struct
import zlib
from reference_probe import encode_page, decode_page, raw

PAGE = 256
U32 = (1 << 32) - 1


def pack_bits(values):
    width = max(values, default=0).bit_length()
    v = sum(x << (i * width) for i, x in enumerate(values))
    return bytes([width]) + v.to_bytes((len(values)*width+7)//8, 'little')


def unpack_bits(payload, count, max_width):
    if not payload or payload[0] > max_width:
        raise ValueError('invalid width')
    w = payload[0]
    if len(payload) != 1+(count*w+7)//8:
        raise ValueError('invalid packed size')
    v = int.from_bytes(payload[1:], 'little')
    if v >> (count*w):
        raise ValueError('nonzero padding')
    return [(v >> (i*w)) & ((1 << w)-1) for i in range(count)]


def encode(values):
    if not 1 <= len(values) <= PAGE or any(not 0 <= v <= U32 for v in values):
        raise ValueError('invalid values')
    base = min(values)
    opts = [encode_page(values), b'\x04'+struct.pack('<I',base)+pack_bits([v-base for v in values])]
    differences = [b-a for a,b in zip(values, values[1:])]
    zz = [2*d if d >= 0 else -2*d-1 for d in differences]
    opts.append(b'\x05'+struct.pack('<I',values[0])+pack_bits(zz))
    if differences and all(d == differences[0] for d in differences):
        opts.append(b'\x06'+struct.pack('<Iq',values[0],differences[0]))
    opts.append(b'\x07'+zlib.compress(raw(values),6))
    return min(opts,key=lambda x:(len(x),x[0]))


def decode(payload,n):
    if not payload or not 1<=n<=PAGE:
        raise ValueError('invalid page')
    mode, data = payload[0],payload[1:]
    if mode <= 3:
        return decode_page(payload,n)
    if mode in (4,5):
        if len(data)<5:
            raise ValueError('short base')
        first=struct.unpack_from('<I',data)[0]
        if mode==4:
            values=[first+x for x in unpack_bits(data[4:],n,32)]
        else:
            zz=unpack_bits(data[4:],n-1,33)
            values=list(accumulate([first]+[x//2 if x%2==0 else -(x//2)-1 for x in zz]))
    elif mode==6:
        if len(data)!=12:
            raise ValueError('invalid interval')
        first, step=struct.unpack('<Iq',data)
        values=[first+i*step for i in range(n)]
    elif mode==7:
        d=zlib.decompressobj()
        buf=d.decompress(data,4*n+1)
        if len(buf)!=4*n or not d.eof or d.unused_data or d.unconsumed_tail:
            raise ValueError('invalid compressed page')
        values=list(struct.unpack('<'+'I'*n,buf))
    else:
        raise ValueError('unknown mode')
    if any(not 0<=v<=U32 for v in values):
        raise ValueError('reference overflow')
    return values


class ByteIndex:
    """One cumulative byte position per page; at most 256 length lookups."""
    def __init__(self, refs, lengths):
        self.lengths=lengths
        self.pages=[]
        self.starts=[0]
        self.n=len(refs)
        for start in range(0,len(refs),PAGE):
            v=refs[start:start+PAGE]
            if any(not 0<=x<len(lengths) or not 0<lengths[x]<=U32 for x in v):
                raise ValueError('invalid reference')
            end=self.starts[-1]+sum(lengths[x] for x in v)
            if end >= 1<<64:
                raise ValueError('size overflow')
            self.starts.append(end)
            self.pages.append(encode(v))

    def locate(self,offset):
        if not 0<=offset<self.starts[-1]:
            raise IndexError(offset)
        page=bisect_right(self.starts,offset)-1
        v=decode(self.pages[page],min(PAGE,self.n-page*PAGE))
        local=offset-self.starts[page]
        for i,ref in enumerate(v):
            size=self.lengths[ref]
            if local<size:
                return page*PAGE+i,ref,local
            local-=size
        raise ValueError('inconsistent byte directory')

    def size_model(self):
        return 16+12*(len(self.pages)+1)+sum(map(len,self.pages))
