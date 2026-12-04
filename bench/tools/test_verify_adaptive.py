import itertools
import random
import unittest
from bisect import bisect_right
from itertools import accumulate
from adaptive_index import ByteIndex, encode, decode, U32


class AdaptiveTests(unittest.TestCase):
    def test_roundtrip(self):
        n=0
        for k in range(1,8):
            for v in itertools.product((0,1,U32),repeat=k):
                self.assertEqual(decode(encode(list(v)),k),list(v)); n+=1
        self.assertEqual(n,3279)
        for v in [list(range(256)),list(range(255,-1,-1)),[U32,0]*128]:
            self.assertEqual(decode(encode(v),len(v)),v)
        self.assertEqual(len(encode(list(range(256)))),13)

    def test_byte_offsets(self):
        rng=random.Random(61101)
        lengths=[rng.randrange(1,262145) for _ in range(73)]
        refs=[rng.randrange(73) for _ in range(1025)]
        prefix=[0]+list(accumulate(lengths[r] for r in refs))
        idx=ByteIndex(refs,lengths)
        for offset in prefix[:-1]+[x-1 for x in prefix[1:]]+[rng.randrange(prefix[-1]) for _ in range(5000)]:
            i=bisect_right(prefix,offset)-1
            self.assertEqual(idx.locate(offset),(i,refs[i],offset-prefix[i]))
        with self.assertRaises(IndexError): idx.locate(prefix[-1])
        with self.assertRaises(ValueError): ByteIndex([73],lengths)
        with self.assertRaises(IndexError): ByteIndex([],lengths).locate(0)

    def test_invalid(self):
        for b in [b'\x04', b'\x05'+b'\x00'*4+b'\x22', b'\x06'+b'\xff'*4+b'\x01'+b'\x00'*7,b'\x07'+__import__('zlib').compress(b'x'*10000)]:
            with self.assertRaises((ValueError,__import__('zlib').error)): decode(b,2)
