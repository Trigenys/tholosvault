"""Banc Python/Rust sur fichier temporaire : aucune activation de produit."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

TARGET = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug"
EXT = ".exe" if os.name == "nt" else ""
HELPER = TARGET / "examples" / ("snapshot_bridge" + EXT)
WRITER = TARGET / ("tholos" + EXT)


class BridgeTests(unittest.TestCase):
    def test_exact_snapshot_and_refusals(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            src = root / "src"
            src.mkdir()
            # Données binaires et fichier vide : vérifier les octets, pas du texte.
            data = bytes(range(256)) * 4096
            (src / "asset.bin").write_bytes(data)
            (src / "empty").write_bytes(b"")
            archive = root / "fixture.vault"
            subprocess.run(
                [str(WRITER), "pack", str(src), str(archive), "--parity", "0"],
                check=True, timeout=30, stdout=subprocess.DEVNULL,
            )
            expected = archive.read_bytes()
            identity = hashlib.sha256(expected).digest()
            with tempfile.TemporaryFile(mode="w+b", dir=root) as snapshot:
                snapshot.write(expected)
                snapshot.flush()
                snapshot.seek(0)
                self.assertEqual(hashlib.sha256(snapshot.read()).digest(), identity)
                # Le chemin original n'est plus nécessaire au consommateur.
                archive.unlink()
                for name, size, wanted in [
                    ("asset.bin", len(data), data),
                    ("empty", 0, b""),
                    ("absent", 1, None),
                    ("asset.bin", len(data) - 1, None),
                ]:
                    snapshot.seek(0)
                    with tempfile.TemporaryFile(mode="w+b", dir=root) as sink:
                        proc = subprocess.run(
                            [str(HELPER), name, str(size)],
                            stdin=snapshot, stdout=sink, stderr=subprocess.DEVNULL,
                            close_fds=True, timeout=30, check=False,
                        )
                        sink.seek(0)
                        actual = sink.read(len(data) + 1)
                        if wanted is None:
                            self.assertNotEqual(proc.returncode, 0)
                            self.assertEqual(actual, b"")
                        else:
                            self.assertEqual(proc.returncode, 0)
                            self.assertEqual(actual, wanted)
                snapshot.seek(0)
                self.assertEqual(hashlib.sha256(snapshot.read()).digest(), identity)
            # Une source non seekable ou non régulière n'est pas acceptée.
            proc = subprocess.run(
                [str(HELPER), "asset.bin", str(len(data))],
                input=b"", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                timeout=30, check=False,
            )
            self.assertNotEqual(proc.returncode, 0)


if __name__ == "__main__":
    unittest.main()
