import copy
import unittest

from verify_ratios import nearest, recompute, tail, upper_median


class DerivedMetrics(unittest.TestCase):
    def test_rounding_conventions(self):
        self.assertEqual(nearest([1, 2, 3, 4]), 2)
        self.assertEqual(upper_median([1, 2, 3, 4]), 3)
        self.assertEqual(tail([1] * 400 + [100] * 200 + [1] * 400), 1)

    def test_h9_ratio_and_tampering(self):
        report = {"profile": "ci", "theses": [{"metrics": [
            {"id": "h9.aggregate_throughput_ratio", "value": 0.5},
            {"id": "h9.fetch_s_per_gb", "value": 4.0},
            {"id": "h9.curl_s_per_gb", "value": 2.0},
        ]}]}
        evidence = {"schema": "tholos-bench-repetitions/1", "profile": "ci",
                    "series": {"h9": {"fetch_ns": [20, 40, 100],
                                      "curl_ns": [10, 20, 30], "archive_bytes": 10}}}
        config = {"profiles": {"ci": {}}}
        self.assertEqual(len(recompute(report, evidence, [], config)), 3)
        for key, value in (("fetch_ns", [20, 41, 100]), ("curl_ns", [20, 30]),
                           ("archive_bytes", 11)):
            with self.subTest(key=key):
                altered = copy.deepcopy(evidence)
                altered["series"]["h9"][key] = value
                with self.assertRaises(ValueError):
                    recompute(report, altered, [], config)

    def test_skipped(self):
        report = {"profile": "ci", "theses": [{"metrics": [
            {"id": "h9.aggregate_throughput_ratio", "skipped": "curl"}]}]}
        evidence = {"schema": "tholos-bench-repetitions/1", "profile": "ci", "series": {}}
        self.assertEqual(recompute(report, evidence, [], {"profiles": {"ci": {}}}), set())


if __name__ == "__main__":
    unittest.main()
