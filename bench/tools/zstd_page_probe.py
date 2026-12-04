"""Optional libzstd experiment, one ordinary frame and exact bounded output."""
import ctypes as C
import ctypes.util
import struct
MAX_RAW=1024
TAG=8

class ZstdPage:
    def __init__(self):
        path=ctypes.util.find_library('zstd')
        if not path: raise RuntimeError('system libzstd unavailable')
        self.z=C.CDLL(path)
        for name,args,ret in [
            ('ZSTD_compressBound',[C.c_size_t],C.c_size_t),
            ('ZSTD_compress',[C.c_void_p,C.c_size_t,C.c_void_p,C.c_size_t,C.c_int],C.c_size_t),
            ('ZSTD_decompress',[C.c_void_p,C.c_size_t,C.c_void_p,C.c_size_t],C.c_size_t),
            ('ZSTD_isError',[C.c_size_t],C.c_uint),
            ('ZSTD_getFrameContentSize',[C.c_void_p,C.c_size_t],C.c_ulonglong),
            ('ZSTD_findFrameCompressedSize',[C.c_void_p,C.c_size_t],C.c_size_t),
            ('ZSTD_versionString',[],C.c_char_p)]:
            f=getattr(self.z,name); f.argtypes=args; f.restype=ret
    def compress(self,raw):
        if not 4<=len(raw)<=MAX_RAW or len(raw)%4: raise ValueError('invalid page length')
        out=C.create_string_buffer(self.z.ZSTD_compressBound(len(raw)))
        n=self.z.ZSTD_compress(out,len(out),raw,len(raw),3)
        if self.z.ZSTD_isError(n): raise ValueError('compression failed')
        return out.raw[:n]
    def decompress(self,frame,n):
        if not 1<=n<=256 or not 4<=len(frame)<=MAX_RAW or frame[:4]!=b'\x28\xb5\x2f\xfd': raise ValueError('invalid page frame')
        size=4*n
        if self.z.ZSTD_getFrameContentSize(frame,len(frame))!=size: raise ValueError('incorrect frame content size')
        extent=self.z.ZSTD_findFrameCompressedSize(frame,len(frame))
        if self.z.ZSTD_isError(extent) or extent!=len(frame): raise ValueError('invalid frame extent')
        out=C.create_string_buffer(size)
        got=self.z.ZSTD_decompress(out,size,frame,len(frame))
        if self.z.ZSTD_isError(got) or got!=size: raise ValueError('invalid decompression result')
        return out.raw
    def encode(self,values,base_encode):
        if not 1<=len(values)<=256: raise ValueError('invalid page length')
        raw=struct.pack('<'+'I'*len(values),*values)
        base=base_encode(values)
        candidate=bytes([TAG])+self.compress(raw)
        return min(base,candidate,key=lambda x:(len(x),x[0]))
    def decode(self,page,n,base_decode):
        if not page or not 1<=n<=256: raise ValueError('invalid page')
        if page[0]!=TAG: return base_decode(page,n)
        return list(struct.unpack('<'+'I'*n,self.decompress(page[1:],n)))
