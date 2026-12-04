import hashlib
import itertools
import random
import unittest
from virtual_runs_probe import VirtualRun, canonical, MAX_LENGTH, MAX_READ


class VirtualRunTests(unittest.TestCase):
    def test_exhaustive_ranges(self):
        checks = 0
        for p in range(1, 5):
            for pattern in itertools.product(range(2), repeat=p):
                pattern = bytes(pattern)
                try:
                    motif = canonical(pattern)
                except ValueError:
                    continue
                if motif != pattern:
                    continue
                for phase in range(p):
                    for length in range(2*p, 3*p+2):
                        run = VirtualRun(motif, phase, length)
                        self.assertEqual(VirtualRun.decode(run.encode()), run)
                        oracle = bytes(motif[(phase+i) % p] for i in range(length))
                        for start in range(length+1):
                            for end in range(start, length+1):
                                self.assertEqual(run.read(start, end-start), oracle[start:end])
                                checks += 1
                        self.assertEqual(run.content_sha256(3), hashlib.sha256(oracle).hexdigest())
        self.assertGreater(checks, 1000)
        print('VirtualRun exhaustive ranges:', checks)

    def test_large_virtual_ranges(self):
        rng = random.Random(61098)
        for p in (1, 4, 17, 63):
            run = VirtualRun(bytes(range(p)), p-1, 1 << 40)
            for _ in range(1000):
                n = rng.randrange(4097)
                start = rng.randrange(run.length-n+1)
                expected = bytes((p-1+start+i) % p for i in range(n))
                self.assertEqual(run.read(start, n), expected)
            self.assertEqual(run.read(run.length, 0), b'')
        run = VirtualRun(b'\x00\x01', 1, MAX_LENGTH)
        self.assertEqual(run.read(MAX_LENGTH-3, 3), b'\x01\x00\x01')

    def test_invalid_inputs(self):
        for args in ((b'',0,10),(b'aa',0,10),(b'ba',0,10),(b'a',1,10),(b'a',0,1),(b'a',0,MAX_LENGTH+1)):
            with self.assertRaises(ValueError):
                VirtualRun(*args)
        run = VirtualRun(b'ab',0,2*MAX_READ)
        raw = run.encode()
        for invalid in [raw[:i] for i in range(len(raw))] + [raw+b'x', b'BAD!'+raw[4:]]:
            with self.assertRaises(ValueError):
                VirtualRun.decode(invalid)
        for start,n in ((-1,0),(0,-1),(0,MAX_READ+1),(run.length,1),(run.length+1,0)):
            with self.assertRaises(ValueError):
                run.read(start,n)


if __name__ == '__main__':
    unittest.main()
