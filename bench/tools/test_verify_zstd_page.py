import random
import struct
import unittest
import ctypes.util
from zstd_page_probe import ZstdPage, TAG

def raw_encode(v): return b'\x00'+struct.pack('<'+'I'*len(v),*v)
def raw_decode(b,n): return list(struct.unpack('<'+'I'*n,b[1:]))

@unittest.skipUnless(ctypes.util.find_library('zstd'), 'system libzstd not available')
class ZstdTests(unittest.TestCase):
    def setUp(self): self.z=ZstdPage()
    def test_roundtrip(self):
        rng=random.Random(61102); cases=0; selected=0
        for n in range(1,257):
            for v in ([9]*n,list(range(n)),[rng.getrandbits(32) for _ in range(n)]):
                b=self.z.encode(v,raw_encode)
                self.assertEqual(self.z.decode(b,n,raw_decode),v)
                self.assertLessEqual(len(b),1+4*n)
                selected+=b[0]==TAG; cases+=1
        self.assertGreater(selected,0)
        print('Zstd cases:',cases,'selected:',selected,'version:',self.z.z.ZSTD_versionString().decode())
    def test_bad_frame(self):
        b=self.z.compress(bytes(1024))
        for v in [b[:i] for i in range(len(b))]+[b+b,b+b'x',b'\x00'*len(b)]:
            with self.assertRaises(ValueError): self.z.decompress(v,256)
        with self.assertRaises(ValueError): self.z.decompress(b,255)
        with self.assertRaises(ValueError): self.z.decompress(b,257)
