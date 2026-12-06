import copy
import unittest
from verify_pipeline import verify, KINDS, METHODS, WORKERS


def fixture():
    cases = []
    for kind in sorted(KINDS):
        rows = []
        for method in sorted(METHODS):
            for w in sorted(WORKERS):
                rows.append(dict(method=method, workers=w, elapsed_ns_raw=[100, 200, 300],
                                 outcome=dict(bytes=16 << 20, chunks=128, boundary_digest="b",
                                              frame_digest="f" if w else None,
                                              reconstructed="s" if w else None,
                                              compressed_bytes=100 if w else 0,
                                              max_frame_bytes=10 if w else 0,
                                              max_pending=2*w)))
        cases.append(dict(kind=kind, source_blake3="s", methods=rows))
    return dict(schema="tholos-stream-pipeline/1", fixture_bytes=16 << 20,
                max_chunk_bytes=262144, repetitions=3, level=3, cases=cases)


class PipelineEvidenceTests(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(len(verify(fixture())), 56)

    def test_wrong_order_or_payload(self):
        for key in ("boundary_digest", "frame_digest", "reconstructed"):
            doc = fixture()
            doc["cases"][0]["methods"][2]["outcome"][key] = "different"
            with self.assertRaises(AssertionError):
                verify(doc)

    def test_queue_bound(self):
        doc = fixture()
        doc["cases"][0]["methods"][1]["outcome"]["max_pending"] = 3
        with self.assertRaises(AssertionError):
            verify(doc)

    def test_unresolved_timer(self):
        doc = fixture()
        doc["cases"][0]["methods"][0]["elapsed_ns_raw"] = [0, 0, 1]
        self.assertIsNone(verify(doc)[0]["mib_per_second"])
