import unittest
from level_probe import experiment, compact, physical, periodic_physical


class FixedLevelTests(unittest.TestCase):
    def test_locality_and_counterexamples(self):
        r=experiment()
        self.assertEqual(r["checks"],2040)
        self.assertEqual(r["cases"]["constant"]["logical_nodes"],1)
        p=r["cases"]["period17"]["edits"]["insert"]
        self.assertEqual(p["logical"]["radius"],26)
        self.assertEqual(p["physical"]["radius"],3865)
        self.assertEqual(p["periodic_physical"]["radius"],3860)
        self.assertEqual(r["cases"]["constant"]["edits"]["delete"]["physical"]["radius"],3840)

    def test_empty(self):
        self.assertEqual(compact(b"")[0],[])
        self.assertEqual(physical([],256),[])
        self.assertEqual(periodic_physical([],256),[])
