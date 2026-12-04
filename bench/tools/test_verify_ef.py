import unittest
from itertools import combinations_with_replacement
from bisect import bisect_right
from ef_probe import EF, Checkpoints, U64

class EFTests(unittest.TestCase):
    def test_exhaustive(self):
        n=0
        for k in range(7):
            for seq in combinations_with_replacement(range(8),k):
                for sample in (1,3,32):
                    ef=EF(seq,sample)
                    self.assertEqual([ef.at(i) for i in range(k)],list(seq))
                    for x in range(-1,9): self.assertEqual(ef.pred(x),bisect_right(seq,x)-1)
                n+=1
        self.assertEqual(n,3003)
    def test_large_and_bounds(self):
        seq=[0,1,1<<63,U64]; ef=EF(seq,2)
        self.assertEqual([ef.at(i) for i in range(len(seq))],seq)
        self.assertEqual(ef.pred(U64),3)
        for s in ([1,0],[-1],[U64+1]):
            with self.assertRaises(ValueError): EF(s)
        with self.assertRaises(IndexError): ef.at(4)
    def test_checkpoint(self):
        c=Checkpoints([1,3,2,7],2)
        self.assertEqual([c.pred(x) for x in range(13)],[0]+[1]*3+[2]*2+[3]*7)
        with self.assertRaises(IndexError): c.pred(13)
        with self.assertRaises(ValueError): Checkpoints([0])
