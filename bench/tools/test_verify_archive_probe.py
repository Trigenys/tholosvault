import unittest
from verify_archive_probe import verify, KINDS, METHODS


def fixture():
    cases = []
    for kind in sorted(KINDS):
        rows = []
        for method in sorted(METHODS):
            for parity in (0, 5):
                rows.append(dict(method=method, parity_percent=parity, elapsed_ns_raw=[1, 2, 3],
                                 outcome=dict(files=8, input_bytes=1000, payload_bytes=500,
                                              metadata_bytes=320, parity_bytes=100 if parity else 0,
                                              archive_bytes=920 if parity else 820, refs=8,
                                              unique_chunks=4, root="ab"*32, archive_blake3="cd"*32)))
        cases.append(dict(kind=kind, input_files=8, input_bytes=1000, methods=rows))
    return dict(schema="tholos-full-archive-probe/1", level=3, repetitions=3, cases=cases)


class ArchiveEvidenceTests(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(len(verify(fixture())), 32)

    def test_wrong_size(self):
        d = fixture()
        d["cases"][0]["methods"][0]["outcome"]["archive_bytes"] += 1
        with self.assertRaises(AssertionError):
            verify(d)

    def test_wrong_root(self):
        d = fixture()
        d["cases"][0]["methods"][1]["outcome"]["root"] = "ee"*32
        with self.assertRaises(AssertionError):
            verify(d)

    def test_wrong_parity(self):
        d = fixture()
        d["cases"][0]["methods"][1]["outcome"]["parity_bytes"] = 0
        d["cases"][0]["methods"][1]["outcome"]["archive_bytes"] = 820
        with self.assertRaises(AssertionError):
            verify(d)
