"""Materialize immutable public SQLite source revisions, without executing them."""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

REPOSITORY = "https://github.com/sqlite/sqlite.git"
VERSIONS = (
    ("train", "3.45.0", "f352e0a9cf3697c2bdb790705998121aa517fe36"),
    ("train", "3.45.1", "189e44dfecdc7868bb860dfb5d98eab371318c37"),
    ("holdout", "3.49.0", "659bafd05dee789298074283ce857e27e65ef675"),
    ("holdout", "3.49.1", "3cd92ce875fd4e5601e535c35fef33494a6684e3"),
)
MIN = 8 << 20
MAX = 256 << 20


def git(repo, *args):
    return subprocess.check_output(
        ["git", "-C", str(repo), "-c", "core.autocrlf=false", *args],
        timeout=180, text=True,
    ).strip()


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def materialize(root):
    root.mkdir(parents=True, exist_ok=False)
    rows = []
    with tempfile.TemporaryDirectory() as work:
        repo = Path(work)
        git(repo, "init", "--bare", "--quiet")
        for phase, version, commit in VERSIONS:
            git(repo, "fetch", "--quiet", "--depth=1", "--no-tags", REPOSITORY, commit)
            if git(repo, "rev-parse", "FETCH_HEAD^{commit}") != commit:
                raise ValueError("commit mismatch")
            relative = f"{phase}/sqlite-{version}.tar"
            path = root / relative
            path.parent.mkdir(exist_ok=True)
            git(repo, "archive", "--format=tar", "--prefix=sqlite/",
                f"--output={path.resolve()}", commit)
            size = path.stat().st_size
            if not MIN <= size <= MAX:
                raise ValueError(f"TAR size out of bounds: {size}")
            rows.append(dict(phase=phase, version=version, commit=commit,
                             path=relative, bytes=size, sha256=digest(path)))
    manifest = dict(schema="tholos-real-versions/1", repository=REPOSITORY,
                    representation="git archive --format=tar --prefix=sqlite/",
                    git_version=subprocess.check_output(["git", "--version"], text=True).strip(),
                    versions=rows)
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2)+"\n", encoding="utf-8")
    print("SQLite source versions:", len(rows), "bytes:", sum(x["bytes"] for x in rows))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    materialize(parser.parse_args().out)
