import unittest
from verify_dedup_pipeline import verify, KINDS, METHODS, WORKERS


def fixture():
    cases = []
    for kind in sorted(KINDS):
        rows = []
        for method in sorted(METHODS):
            for w in sorted(WORKERS):
                rows.append(dict(method=method, workers=w, elapsed_ns_raw=[1, 2, 3],
                                 outcome=dict(raw_bytes=1000, unique_bytes=500, payload_bytes=100,
                                              refs=8, unique_chunks=4, peak_pending=w,
                                              payload_digest="ab"*32, recipe_digest="bc"*32,
                                              index_digest="cd"*32, reconstructed_files=8)))
        cases.append(dict(kind=kind, input_files=8, input_bytes=1000, methods=rows))
    return dict(schema="tholos-dedup-pipeline/1", level=3, repetitions=3, cases=cases)


class DedupPipelineTests(unittest.TestCase):
    def test_valid(self):
        rows = verify(fixture())
        self.assertEqual(len(rows), 56)
        self.assertTrue(all(r["duplicate_percent"] == 50 for r in rows))

    def test_divergence(self):
        for field in ("recipe_digest", "payload_digest", "index_digest", "unique_chunks"):
            doc = fixture()
            doc["cases"][0]["methods"][1]["outcome"][field] = "bad"
            with self.assertRaises(AssertionError):
                verify(doc)

    def test_bounds_and_replay(self):
        for field, value in (("peak_pending", 9), ("reconstructed_files", 7)):
            doc = fixture()
            doc["cases"][0]["methods"][1]["outcome"][field] = value
            with self.assertRaises(AssertionError):
                verify(doc)

    def test_timer(self):
        doc = fixture()
        doc["cases"][0]["methods"][0]["elapsed_ns_raw"] = [0, 0, 1]
        self.assertIsNone(verify(doc)[0]["mib_per_second"])
