"""Optional Zstd size comparison; system libzstd required."""
import ctypes as C
import ctypes.util
from reference_probe import *

z=C.CDLL(ctypes.util.find_library('zstd'))
z.ZSTD_compressBound.argtypes=[C.c_size_t]
z.ZSTD_compressBound.restype=C.c_size_t
z.ZSTD_compress.argtypes=[C.c_void_p,C.c_size_t,C.c_void_p,C.c_size_t,C.c_int]
z.ZSTD_compress.restype=C.c_size_t
z.ZSTD_isError.argtypes=[C.c_size_t]
z.ZSTD_isError.restype=C.c_uint
z.ZSTD_versionString.restype=C.c_char_p

def zsize(b):
    out=C.create_string_buffer(z.ZSTD_compressBound(len(b)))
    n=z.ZSTD_compress(out,len(out),b,len(b),3)
    assert not z.ZSTD_isError(n)
    return n

def measure():
    r=random.Random(61100);n=16384
    cases={'constant':[12345]*n,'period17':[100000+i%17 for i in range(n)],
           'runs':[100000+i//64 for i in range(n)],
           'small_alphabet':[r.randrange(16) for _ in range(n)],
           'sequential':list(range(n)),
           'random_u32':[r.getrandbits(32) for _ in range(n)]}
    rows={}
    for name,v in cases.items():
        pages=[v[i:i+PAGE] for i in range(0,n,PAGE)]
        zs=[zsize(raw(p)) for p in pages]
        base=12+4*(len(pages)+1)
        rows[name]={'zstd_whole':zsize(raw(v)),
                    'zstd_paged_raw_fallback':base+sum(1+min(len(raw(p)),s) for p,s in zip(pages,zs)),
                    'hybrid_size_oracle':base+sum(min(len(encode_page(p)),1+s) for p,s in zip(pages,zs))}
    return {'zstd':z.ZSTD_versionString().decode(),'rows':rows}

if __name__=='__main__':
    print(json.dumps(measure(),indent=2))
