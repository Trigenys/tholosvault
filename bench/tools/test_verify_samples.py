import copy
import unittest
from verify_samples import verify


class VerifySamplesTests(unittest.TestCase):
    def setUp(self):
        self.rows = [dict(metric='x', iteration=str(i), ns=str(100 - i))
                     for i in range(100)]
        self.metric = dict(id='x', unit='ns', samples=100, p50=50, p95=95, p99=99)
        self.report = dict(theses=[dict(metrics=[self.metric])], pass_=False)

    def test_exact_and_failed_hypothesis(self):
        self.report['pass'] = False
        self.assertEqual(verify(self.report, self.rows, True), 1)

    def test_tampering(self):
        for change in ('quantile', 'count', 'iteration', 'unknown', 'missing', 'skipped'):
            with self.subTest(change=change):
                report, rows = copy.deepcopy((self.report, self.rows))
                metric = report['theses'][0]['metrics'][0]
                if change == 'quantile':
                    metric['p95'] = 96
                elif change == 'count':
                    metric['samples'] = 99
                elif change == 'iteration':
                    rows[3]['iteration'] = '2'
                elif change == 'unknown':
                    rows.append(dict(metric='unknown', iteration='0', ns='1'))
                elif change == 'missing':
                    rows.pop()
                else:
                    metric['skipped'] = 'missing mount'
                with self.assertRaises(ValueError):
                    verify(report, rows, True)

    def test_skipped_and_scalar(self):
        report = dict(theses=[dict(metrics=[dict(id='x', samples=0, skipped='mount')])])
        self.assertEqual(verify(report, []), 0)
        with self.assertRaises(ValueError):
            verify(report, [], True)


if __name__ == '__main__':
    unittest.main()
