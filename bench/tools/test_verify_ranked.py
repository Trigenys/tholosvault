"""Tests du vérificateur R1 : résolution temporelle et équivalence."""
import unittest
from verify_ranked import ALGS, verify


def fixture():
    rows = []
    for case in range(14):
        for variant in ["base.bin", "insert.bin", "delete.bin", "move.bin"]:
            obs = []
            for algorithm in sorted(ALGS):
                times = [0, 0, 0] if algorithm == "fixed" else [0, 100, 200]
                obs.append(dict(algorithm=algorithm, end_offsets=[131072],
                                chunk_count=1, bytes=131072,
                                mean_chunk_bytes=131072.0, logical_reused_bytes=0,
                                unique_reused_bytes=0, unique_total_bytes=131072,
                                chunking_ns=times, locality={"regions": []}))
            rows.append(dict(case=str(case), kind="test", variant=variant,
                             observations=obs))
    return dict(schema="tholos-cdc-comparison/1", profile="ci",
                parameters=dict(min=65536, avg=131072, max=262144),
                ranked_parameters=dict(threshold_r1=50535),
                repetitions=3, results=rows)


class RankedEvidenceTests(unittest.TestCase):
    def test_zero_timer(self):
        rows = {r["algorithm"]: r for r in verify(fixture())}
        self.assertIsNone(rows["fixed"]["mib_per_second"])
        self.assertEqual(rows["fixed"]["unresolved_observations"], 56)
        self.assertEqual(rows["fixed"]["zero_samples"], 168)
        self.assertGreater(rows["tholoscdc-ranked-r1"]["mib_per_second"], 0)

    def test_negative_timer(self):
        doc = fixture()
        doc["results"][0]["observations"][0]["chunking_ns"][0] = -1
        with self.assertRaises(AssertionError):
            verify(doc)

    def test_simd_divergence(self):
        doc = fixture()
        for o in doc["results"][0]["observations"]:
            if o["algorithm"] == "tholoscdc-ranked-r1-accelerated":
                o["logical_reused_bytes"] = 1
        with self.assertRaises(AssertionError):
            verify(doc)

    def test_optimized_fallback_divergence(self):
        doc = fixture()
        for o in doc['results'][0]['observations']:
            if o['algorithm'] == 'tholoscdc-ranked-r4-optimized':
                o['logical_reused_bytes'] = 1
        with self.assertRaises(AssertionError):
            verify(doc)
