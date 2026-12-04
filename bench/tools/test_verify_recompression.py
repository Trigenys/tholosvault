import unittest
from recompression_probe import experiment, recompress, internal_runs
from local_schedule_probe import experiment as local_experiment


class RecompressionTests(unittest.TestCase):
    def test_global(self):
        r=experiment()
        self.assertEqual(r["exhaustive_words"],2046)
        self.assertEqual(r["recompression_checks"],8184)
        self.assertEqual(r["cases"]["constant"]["nodes"],32)
        self.assertEqual(r["cases"]["mixed"]["longest_run"],6144)
        self.assertEqual(r["nonlocal_witness"]["different_prefix_cuts"],list(range(1,32)))

    def test_fixed_schedule(self):
        r=local_experiment()
        self.assertEqual(r["checks"],2040)
        self.assertEqual(r["cases"]["constant"]["nodes"],32)
        self.assertTrue(all(x["max"]<=256 for x in r["cases"].values()))

    def test_empty_and_embedded_period(self):
        self.assertEqual(recompress(b"",4)[0],[])
        self.assertIn((1,7,2),internal_runs(b"XabababY",4))
