import csv
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from prepare_db_snapshots import build


class DatabaseSnapshotTests(unittest.TestCase):
    def test_backup_transaction(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            source = root/"test.csv"
            with source.open("w", newline="", encoding="utf-8") as f:
                writer = csv.writer(f)
                writer.writerow(["country", "year", "co2"])
                writer.writerows(("Test", 1900+i, i) for i in range(194))
            count, reviewed = build(source, root/"snapshots")
            self.assertEqual((count, reviewed), (194, 2))
            with closing(sqlite3.connect(root/"snapshots/base.sqlite")) as a, closing(sqlite3.connect(root/"snapshots/edited.sqlite")) as b:
                self.assertEqual(a.execute("SELECT record FROM observations ORDER BY id").fetchall(),
                                 b.execute("SELECT record FROM observations ORDER BY id").fetchall())
                self.assertEqual(b.execute("SELECT COUNT(*) FROM audit").fetchone()[0], 2)
