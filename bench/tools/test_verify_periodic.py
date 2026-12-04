import unittest
from periodic_probe import experiment, describe, materialize


class PeriodicProbeTests(unittest.TestCase):
    def test_invariants_and_negative_result(self):
        r = experiment()
        self.assertEqual(r["exhaustive_words"], 2046)
        for p in (1,2,17,63):
            self.assertEqual(r["periodic"][str(p)]["motif_bytes"], p)
            self.assertLessEqual(r["periodic"][str(p)]["max_chunk"], 4096)
        self.assertEqual(r["hierarchy"]["constant"]["final"], 8192)
        self.assertEqual(r["hierarchy"]["constant"]["max_bytes"], 1)

    def test_reject_unsupported_region(self):
        self.assertIsNone(describe(b"abcde"))
        self.assertIsNone(describe(b"ab" * 10, max_period=1))
        with self.assertRaises(ValueError):
            list(materialize(describe(b"abcabc"), 2))
