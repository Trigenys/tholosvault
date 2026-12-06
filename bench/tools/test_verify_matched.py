import unittest
from verify_matched import verify, KINDS, METHODS


def fixture():
    cases = []
    for kind in sorted(KINDS):
        candidates = [dict(avg=n*1024, refs=100 if n == 128 else 150)
                      for n in range(64, 257, 8)]
        methods = []
        for method in sorted(METHODS):
            for parity in (0, 5):
                methods.append(dict(method=method, parity_percent=parity,
                                    chunk_avg_parameter=131072, elapsed_ns_raw=[1, 2, 3],
                                    outcome=dict(files=8, input_bytes=16<<20, refs=100,
                                                 unique_chunks=20, root="ab"*32,
                                                 archive_blake3="cd"*32, payload_bytes=500,
                                                 metadata_bytes=320, parity_bytes=100 if parity else 0,
                                                 archive_bytes=920 if parity else 820)))
        cases.append(dict(kind=kind, train_bytes=16<<20, train_r4_refs=100,
                          train_hashes=["aa"*32]*8, holdout_hashes=["bb"*32]*8,
                          candidates=candidates, selected_avg=131072,
                          holdout=dict(kind=kind, input_files=8, input_bytes=16<<20, methods=methods)))
    return dict(schema="tholos-matched-granularity/1", train_seeds=[61301,61302],
                holdout_seeds=[61311,61312], min=65536, max=262144,
                r4_avg=131072, tolerance=.05, cases=cases)


class MatchedTests(unittest.TestCase):
    def test_matched(self):
        self.assertTrue(all(x["comparable"] for x in verify(fixture())))

    def test_holdout_failure_is_retained(self):
        d = fixture()
        for row in d["cases"][0]["holdout"]["methods"]:
            if row["method"] == "r4-optimized":
                row["outcome"]["refs"] = 120
        self.assertFalse(verify(d)[0]["comparable"])

    def test_selection_not_retuned(self):
        d = fixture()
        d["cases"][0]["selected_avg"] = 65536
        with self.assertRaises(AssertionError):
            verify(d)
