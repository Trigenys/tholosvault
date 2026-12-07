import unittest
from verify_real_versions import verify
from prepare_real_versions import VERSIONS, REPOSITORY


def fixture():
    size = 8 << 20
    files, versions = [], []
    for phase, version, commit in VERSIONS:
        path = f"{phase}/sqlite-{version}.tar"
        row = dict(phase=phase, version=version, path=path, bytes=size)
        versions.append(dict(row, commit=commit, sha256="aa"*32))
        files.append(dict(row, blake3="bb"*32, r4_refs=50))
    methods = []
    for method in ("fastcdc-production", "fastcdc-calibrated", "r4-optimized"):
        for p in (0, 5):
            methods.append(dict(method=method, parity_percent=p,
                                chunk_avg_parameter=131072, elapsed_ns_raw=[1, 2, 3],
                                outcome=dict(files=2, input_bytes=2*size, refs=100,
                                             unique_chunks=30, root="ab"*32,
                                             archive_blake3="cd"*32, payload_bytes=500,
                                             metadata_bytes=320, parity_bytes=100 if p else 0,
                                             archive_bytes=920 if p else 820)))
    return dict(schema="tholos-real-archive-probe/1", source_manifest=dict(
        schema="tholos-real-versions/1", repository=REPOSITORY, versions=versions),
        files=files, min=65536, max=262144, r4_avg=131072, tolerance=.05,
        train_bytes=2*size, train_r4_refs=100, selected_avg=131072,
        candidates=[dict(avg=n*1024, refs=100 if n == 128 else 150)
                    for n in range(64, 257, 8)],
        holdout=dict(kind="sqlite-source-history", input_files=2,
                     input_bytes=2*size, methods=methods))


class RealVersionsTests(unittest.TestCase):
    def test_valid(self):
        self.assertTrue(verify(fixture())["comparable"])

    def test_pin_mismatch(self):
        d = fixture()
        d["source_manifest"]["versions"][0]["commit"] = "0"*40
        with self.assertRaises(AssertionError):
            verify(d)

    def test_incomplete_coverage(self):
        d = fixture()
        d["files"][3]["r4_refs"] = 49
        with self.assertRaises(AssertionError):
            verify(d)

    def test_holdout_failure_is_retained(self):
        d = fixture()
        d["files"][3]["r4_refs"] = 70
        for row in d["holdout"]["methods"]:
            if row["method"] == "r4-optimized":
                row["outcome"]["refs"] = 120
        self.assertFalse(verify(d)["comparable"])
