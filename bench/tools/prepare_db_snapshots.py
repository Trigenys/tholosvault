"""SQLite backups of public OWID CO2 records; synthetic review transactions."""
import argparse
import csv
import json
import sqlite3
import tempfile
import urllib.request
from pathlib import Path
from prepare_real_versions import digest

PINS = (
    ("train", "c67340b1f482f61b3c342a191ff4c6ecfc065266"),
    ("holdout", "a499dd34c1372468f2335a370c5dd13cc3a72d90"),
)
SOURCE = "https://github.com/owid/co2-data"
MAX_CSV = 128 << 20
MAX_DB = 512 << 20


def download(pin, path):
    url = f"https://raw.githubusercontent.com/owid/co2-data/{pin}/owid-co2-data.csv"
    with urllib.request.urlopen(url, timeout=120) as response, path.open("wb") as out:
        total = 0
        while block := response.read(1 << 20):
            total += len(block)
            if total > MAX_CSV:
                raise ValueError("CSV too large")
            out.write(block)
    return url


def backup(conn, path):
    dst = sqlite3.connect(path)
    try:
        conn.backup(dst)
        assert dst.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    finally:
        dst.close()


def build(csv_path, directory):
    directory.mkdir()
    with tempfile.TemporaryDirectory() as temp:
        conn = sqlite3.connect(Path(temp) / "live.sqlite")
        try:
            conn.execute("PRAGMA page_size=4096")
            conn.execute("PRAGMA journal_mode=DELETE")
            conn.execute("CREATE TABLE observations(id INTEGER PRIMARY KEY, country TEXT NOT NULL, year INTEGER NOT NULL, record TEXT NOT NULL, review INTEGER NOT NULL DEFAULT 0)")
            conn.execute("CREATE INDEX country_year ON observations(country,year)")
            with csv_path.open(encoding="utf-8-sig", newline="") as f:
                reader = csv.DictReader(f)
                def rows():
                    for row in reader:
                        yield row["country"], int(row["year"]), json.dumps(row, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
                conn.executemany("INSERT INTO observations(country,year,record) VALUES(?,?,?)", rows())
            conn.commit()
            count = conn.execute("SELECT COUNT(*) FROM observations").fetchone()[0]
            assert count > 0
            backup(conn, directory / "base.sqlite")
            conn.execute("CREATE TABLE audit(observation_id INTEGER PRIMARY KEY REFERENCES observations(id), action TEXT NOT NULL)")
            updated = conn.execute("UPDATE observations SET review=1 WHERE id%97=0").rowcount
            conn.execute("INSERT INTO audit SELECT id,'reviewed' FROM observations WHERE review=1")
            conn.commit()
            backup(conn, directory / "edited.sqlite")
            return count, updated
        finally:
            conn.close()


def materialize(root):
    root.mkdir(parents=True, exist_ok=False)
    sources, snapshots = [], []
    with tempfile.TemporaryDirectory() as temp:
        for phase, pin in PINS:
            path = Path(temp) / "data.csv"
            url = download(pin, path)
            count, updated = build(path, root / phase)
            sources.append(dict(phase=phase, commit=pin, url=url, sha256=digest(path),
                                rows=count, reviewed=updated))
            for variant in ("base", "edited"):
                relative = f"{phase}/{variant}.sqlite"
                p = root / relative
                size = p.stat().st_size
                print(f"SQLite snapshot {relative}: {size} bytes", flush=True)
                if not (1 << 20) <= size <= MAX_DB:
                    raise ValueError(f"{relative}: {size} bytes outside SQLite snapshot budget")
                snapshots.append(dict(path=relative, bytes=size, sha256=digest(p)))
    manifest = dict(schema="tholos-db-snapshots/1", source=SOURCE,
                    sqlite_version=sqlite3.sqlite_version, page_size=4096,
                    sources=sources, snapshots=snapshots,
                    workload="review id modulo 97; append audit table; original CSV values unchanged")
    (root/"manifest.json").write_text(json.dumps(manifest, indent=2)+"\n", encoding="utf-8")
    print("SQLite DB snapshots:", len(snapshots), "bytes:", sum(x["bytes"] for x in snapshots))


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=Path, required=True)
    materialize(p.parse_args().out)
