import itertools
import unittest
from reference_probe import Reader, encode, encode_page, decode_page, experiment


class ReferenceTests(unittest.TestCase):
    def test_exhaustive(self):
        n=0
        for k in range(1,9):
            for t in itertools.product(range(3),repeat=k):
                v=list(t)
                self.assertEqual(decode_page(encode_page(v),len(v)),v)
                n+=1
        self.assertEqual(n,9840)

    def test_corpus(self):
        r=experiment()
        self.assertEqual(r['constant']['paged'],720)
        self.assertEqual(r['period17']['paged'],4816)
        self.assertEqual(r['random_u32']['paged'],65872)

    def test_bounds(self):
        r=Reader(encode([]))
        self.assertEqual(r.n,0)
        with self.assertRaises(IndexError):
            r.at(0)
        v=[0,1,2]*100
        b=encode(v)
        for i in range(len(b)):
            with self.assertRaises(ValueError):
                Reader(b[:i])
        for page in [b'',b'\xff',b'\x01\x00\x00',b'\x02\x00\x00\x00\x00\x00\x00',b'\x03\x00\x00']:
            with self.assertRaises(ValueError):
                decode_page(page,3)
