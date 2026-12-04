"""Propriétés du pilote d'ancres localement cohérentes."""
import unittest
from grammar_probe import anchors, experiment


class GrammarProbeTests(unittest.TestCase):
    def test_exhaustive_and_edit_locality(self):
        report = experiment()
        self.assertEqual(report["exhaustive"], 29523)
        self.assertEqual(report["cases"]["zeros"]["anchors"], 0)
        self.assertEqual(report["cases"]["alternating"]["max_run_gap"], 2)
        self.assertEqual(report["cases"]["period17"]["max_run_gap"], 3)
        self.assertGreater(report["cases"]["long_run"]["max_byte_gap"], 57344)
        self.assertLessEqual(report["cases"]["long_run"]["max_run_gap"], 10)

    def test_empty_and_uniform(self):
        self.assertEqual(anchors(b""), ([], [], 0))
        self.assertEqual(anchors(bytes(10000)), ([], [], 1))
