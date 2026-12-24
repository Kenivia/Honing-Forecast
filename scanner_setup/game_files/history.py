"""
Every client's game files, one git commit each, in the bare repo scanner_setup/game_files/history (local, not
tracked by the main repo). check.py stores a client it has not seen; its files are not kept anywhere else.

    python scanner_setup/game_files/history.py list
    python scanner_setup/game_files/history.py diff <tag> <tag>                     tables by rows added and removed
    python scanner_setup/game_files/history.py restore <tag> [part of a path]...    into snapshots/<tag>/
    python scanner_setup/game_files/history.py import <tag> <folder> [--branch kr] [--message text]
    python scanner_setup/game_files/history.py verify <tag> <folder> [<tag> <folder>]...

From a script, history.table(tag, "Item") opens a table of a client and history.file(tag, end of its path) is any
other file. Both restore what they need into snapshots/<tag>/ the first time. The tag "latest" is the newest NA client.
game.py does the same for all it reads with CLIENT=<tag> set.

A table is stored as text so that git keeps only the rows a patch changed: <name>.db/ holds schema.json and a
<table>.jsonl with a row a line. Everything else is stored as it is. sources.json has the hash of each .db, which
tells what did not change. A restored .db has the same tables and rows, not the same bytes.
"""

import argparse
import hashlib
import json
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from functools import cache
from multiprocessing import Pool
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE / "history"
SNAPSHOTS = HERE / "snapshots"
WORKERS = 8
# of a snapshot folder: the archives that decrypted/ holds, copies of what is in it, and builds
LEFT_OUT = re.compile(r"raw_lpk/.*\.lpk|lpk/(?!.*data4).*|extracted/(tables|fonts)/.*|(.*/)?(bin|obj)/.*")


def git(*args, **options):
    return subprocess.run(["git", "-C", REPO, *args], check=True, capture_output=True, **options).stdout


def oid_of(data):
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def tags(pattern="*"):
    return git("tag", "-l", pattern, "--sort=creatordate").decode().split() if REPO.exists() else []


def has_build(build):
    return bool(tags(f"*-b{build}"))


# a tag, or the newest NA client for "latest"
def resolve(tag):
    if tag == "latest":
        return tags("20*")[-1]
    assert tags(tag), f"no client {tag} in the history: {', '.join(tags())}"
    return tag


# path -> oid of a commit's files
@cache
def tree(commit):
    rows = git("ls-tree", "-r", "-z", commit).decode().split("\0")
    return {path: meta.split()[2] for meta, path in (row.split("\t") for row in rows if row)}


def open_db(path):
    return sqlite3.connect(f"file:{Path(path).as_posix()}?immutable=1", uri=True)


def schema(path):
    db = open_db(path)
    rows = [list(row) for row in db.execute("select name, sql from sqlite_master where sql is not null")]
    db.close()
    return rows


def dump_table(job):
    path, name, out = job
    with open(out, "wb") as file:
        for row in open_db(path).execute(f"select * from [{name}] order by rowid"):
            file.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode() + b"\n")
    return out


# folder: a table's jsonl files and schema.json
def build_db(folder, path):
    path.unlink(missing_ok=True)
    db = sqlite3.connect(path)
    db.execute("pragma page_size=1024")
    db.execute("pragma synchronous=off")
    db.execute("pragma journal_mode=off")
    for name, sql in json.loads((folder / "schema.json").read_bytes()):
        db.execute(sql)
        with open(folder / f"{name}.jsonl", "rb") as lines:
            marks = ",".join("?" * len(db.execute(f"pragma table_info([{name}])").fetchall()))
            db.executemany(f"insert into [{name}] values ({marks})", map(json.loads, lines))
    db.commit()
    db.close()


# writes the blobs of a commit, by oid, under a folder: what cat-file --batch streams
def write_blobs(files, root):
    process = subprocess.Popen(["git", "-C", REPO, "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    with ThreadPoolExecutor(1) as feeder, ThreadPoolExecutor(WORKERS) as writers:

        def feed():
            process.stdin.write("".join(f"{oid}\n" for _, oid in files).encode())
            process.stdin.close()

        def write(path, data):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

        feeder.submit(feed)
        for path, _ in files:
            size = int(process.stdout.readline().split()[2])
            data = process.stdout.read(size)
            process.stdout.read(1)
            # big ones here, so that they do not pile up in memory
            write(root / path, data) if size > 1 << 20 else writers.submit(write, root / path, data)
    process.wait()


# folders: (where in the commit, folder). A commit on top of the branch's last one, and a tag
def store(tag, folders, message, branch="na", when=None):
    start = time.time()
    if not REPO.exists():
        subprocess.run(["git", "init", "-q", "--bare", "-b", "na", REPO], check=True)
        # the icon sheets are compressed already: trying to pack one as a change of another only takes time
        (REPO / "info/attributes").write_text("*.png -delta\n")
    assert not tags(tag), f"{tag} is stored already"
    parent = subprocess.run(["git", "-C", REPO, "rev-parse", "-q", "--verify", f"refs/heads/{branch}"], capture_output=True, text=True).stdout.strip()
    before = tree(parent) if parent else {}
    old_sources = json.loads(git("cat-file", "blob", before["sources.json"])) if parent else {}
    old_tables = {}
    for path, oid in before.items():
        if ".db/" in path:
            old_tables.setdefault(path.rpartition("/")[0], {})[path] = oid

    files = []
    for prefix, folder in folders:
        for path in Path(folder).rglob("*"):
            inside = path.relative_to(folder).as_posix()
            if path.is_file() and not LEFT_OUT.fullmatch(inside):
                files.append((f"{prefix}/{inside}" if prefix else inside, path))
    plain = [file for file in files if file[1].suffix.lower() != ".db"]
    databases = [file for file in files if file[1].suffix.lower() == ".db"]

    name, email = (git("config", key).decode().strip() for key in ("user.name", "user.email"))
    seconds = int((when or datetime.now()).timestamp())
    known, now, sources = set(before.values()), {}, {}
    importer = subprocess.Popen(["git", "-C", REPO, "-c", "core.compression=1", "fast-import", "--quiet", "--depth=0"], stdin=subprocess.PIPE)

    def add(path, data):
        now[path] = oid_of(data)
        if now[path] not in known:
            known.add(now[path])
            importer.stdin.write(b"blob\ndata %d\n" % len(data) + data + b"\n")

    with tempfile.TemporaryDirectory(dir=HERE) as temp, Pool(WORKERS) as pool, ThreadPoolExecutor(WORKERS) as readers:
        for start_at in range(0, len(plain), 5000):
            chunk = plain[start_at : start_at + 5000]
            for (path, _), data in zip(chunk, readers.map(lambda file: file[1].read_bytes(), chunk)):
                add(path, data)
        jobs = []
        for path, source in databases:
            with open(source, "rb") as file:
                sources[path] = hashlib.file_digest(file, "sha256").hexdigest()
            if sources[path] == old_sources.get(path):
                now |= old_tables[path]
                continue
            tables = schema(source)
            add(f"{path}/schema.json", json.dumps(tables, indent=1).encode() + b"\n")
            jobs += [(f"{path}/{table}.jsonl", (source, table, Path(temp) / f"{len(jobs) + i}")) for i, (table, _) in enumerate(tables)]
        for (path, _), out in zip(jobs, pool.imap(dump_table, [job for _, job in jobs])):
            add(path, out.read_bytes())
            out.unlink()
    add("sources.json", json.dumps(sources, indent=1, sort_keys=True).encode() + b"\n")

    text = message.encode()
    lines = [f"commit refs/heads/{branch}\ncommitter {name} <{email}> {seconds} +0000\ndata {len(text)}\n".encode() + text + b"\n"]
    lines += [f"from {parent}\n".encode()] if parent else []
    lines += [b"deleteall\n"] + [f"M 100644 {oid} {path}\n".encode() for path, oid in now.items()]
    importer.stdin.write(b"".join(lines) + b"\ndone\n")
    importer.stdin.close()
    assert importer.wait() == 0, "git fast-import failed"
    git("tag", tag, branch)
    changed = sum(before.get(path) != oid for path, oid in now.items())
    print(f"Stored {tag}: {len(now)} files, {changed} new or changed ({time.time() - start:.0f} s)", flush=True)


# packs what was stored as changes of what was there
def pack():
    start = time.time()
    git("-c", "pack.windowMemory=512m", "-c", f"pack.threads={WORKERS}", "repack", "-a", "-d", "-q")
    size = sum(path.stat().st_size for path in REPO.rglob("*") if path.is_file())
    print(f"The history is {size / 1e6:,.0f} MB ({time.time() - start:.0f} s to pack)", flush=True)


def show_diff(old, new):
    old, new = resolve(old), resolve(new)
    rows = []
    for line in git("diff", "--numstat", "--no-renames", old, new, "--", "*.jsonl").decode().splitlines():
        added, removed, path = line.split("\t")
        rows.append((int(added), int(removed), path.rpartition("/")[2].removesuffix(".jsonl")))
    for added, removed, name in sorted(rows, reverse=True):
        print(f"  {name}: +{added} -{removed}")
    others = git("diff", "--name-only", "--no-renames", old, new, "--", ":!*.jsonl", ":!sources.json", ":!*/schema.json").decode().splitlines()
    print(f"  {len(rows)} tables and {len(others)} other files differ")


def rebuild(job):
    folder, path = job
    built = path.with_name(path.name + ".new")
    build_db(folder, built)
    shutil.rmtree(folder)
    built.rename(path)


# where a stored file is once restored: a table's texts are its .db
def restored(path):
    return path.rpartition("/")[0] if ".db/" in path else path


# puts files of a client into snapshots/<tag>/, tables as .db, and leaves what is there already
def place(tag, files):
    root = SNAPSHOTS / tag
    files = [(path, oid) for path, oid in files if not (root / restored(path)).exists()]
    # a table's text goes beside where its .db will be
    write_blobs([(path.replace(".db/", ".db.text/"), oid) for path, oid in files], root)
    folders = sorted({restored(path) for path, _ in files if ".db/" in path})
    jobs = [(root / f"{path}.text", root / path) for path in folders]
    # one alone without processes: a script that has no main guard cannot start them
    if len(jobs) == 1:
        rebuild(jobs[0])
    elif jobs:
        with Pool(WORKERS) as pool:
            pool.map(rebuild, jobs, chunksize=1)


def restore(tag, wanted):
    tag = resolve(tag)
    files = [(path, oid) for path, oid in tree(tag).items() if not wanted or any(part.lower() in path.lower() for part in wanted)]
    assert files, "nothing in it has that in its path"
    place(tag, files)
    print(f"{len({restored(path) for path, _ in files})} files in {SNAPSHOTS / tag}")


# the file of a client whose path ends like this
@cache
def file(tag, ending):
    tag = resolve(tag)
    files = [(path, oid) for path, oid in tree(tag).items() if restored(path).endswith(f"/{ending}")]
    found = {restored(path) for path, _ in files}
    assert len(found) == 1, f"{ending} is {len(found)} files of {tag}: {sorted(found)[:5]}"
    place(tag, files)
    return SNAPSHOTS / tag / found.pop()


# a client's icon sheets
def atlas(tag):
    tag = resolve(tag)
    place(tag, [(path, oid) for path, oid in tree(tag).items() if path.startswith("extracted/atlas/")])
    return SNAPSHOTS / tag / "extracted/atlas"


# the tables are in TableData itself; its folders (KOR, DEV, jss) have others under the same names
@cache
def table(tag, name):
    connection = open_db(file(tag, f"TableData/EFTable_{name}.db"))
    connection.row_factory = sqlite3.Row
    return connection


def same_db(job):
    folder, original = job
    built = folder.with_name(folder.name + ".built")
    build_db(folder, built)
    a, b = open_db(original), open_db(built)
    same = schema(original) == schema(built)
    for name, _ in schema(original):
        mine, theirs = (db.execute(f"select rowid, * from [{name}] order by rowid") for db in (a, b))
        while same:
            x, y = mine.fetchmany(5000), theirs.fetchmany(5000)
            # as text, so that 1 is not 1.0
            same = repr(x) == repr(y)
            if not x:
                break
        # a cursor that is still there keeps the file open
        mine.close()
        theirs.close()
    a.close()
    b.close()
    built.unlink()
    shutil.rmtree(folder)
    return same


# Holds a stored client to the folder it came from: every file by its hash, every table by its rows, and what was
# left out by what it is a copy of. pairs: (tag, folder); a table two of them share is compared once.
def verify(pairs):
    good, compared = True, set()
    for tag, folder in pairs:
        start, folder, stored, wrong, jobs, copies = time.time(), Path(folder), tree(tag), [], [], []
        digests = {}
        paths = [path for path in folder.rglob("*") if path.is_file()]
        seen = set()
        with ThreadPoolExecutor(WORKERS) as readers:
            for start_at in range(0, len(paths), 5000):
                chunk = [path for path in paths[start_at : start_at + 5000] if path.suffix.lower() != ".lpk" or "data4" in path.name and "raw_lpk" not in path.parts]
                for path, data in zip(chunk, readers.map(Path.read_bytes, chunk)):
                    inside = path.relative_to(folder).as_posix()
                    if inside.startswith(("extracted/tables/", "extracted/fonts/")):
                        copies.append((inside, hashlib.sha256(data).digest()))
                    elif LEFT_OUT.fullmatch(inside):
                        continue
                    elif path.suffix.lower() == ".db":
                        jobs.append((inside, path))
                        digests[hashlib.sha256(data).digest()] = inside
                    else:
                        digests[hashlib.sha256(data).digest()] = inside
                        seen.add(inside)
                        if stored.get(inside) != oid_of(data):
                            wrong.append(inside)
        wrong += [f"{inside} (no copy of it in decrypted/)" for inside, digest in copies if digest not in digests]
        tables = {}
        for path, oid in stored.items():
            if ".db/" in path:
                tables.setdefault(path.rpartition("/")[0], []).append((path, oid))
        wrong += [f"{path} (stored, not in the folder)" for path in stored.keys() - seen - {"sources.json"} if ".db/" not in path]
        wrong += [f"{path} (table, on one side only)" for path in tables.keys() ^ {inside for inside, _ in jobs}]
        keys = {inside: (hashlib.file_digest(open(path, "rb"), "sha256").digest(), tuple(tables.get(inside, []))) for inside, path in jobs}
        todo = [(inside, path) for inside, path in jobs if inside in tables and keys[inside] not in compared]
        with tempfile.TemporaryDirectory(dir=HERE) as temp, Pool(WORKERS) as pool:
            write_blobs([file for inside, _ in todo for file in tables[inside]], Path(temp))
            results = pool.map(same_db, [(Path(temp) / inside, path) for inside, path in todo], chunksize=1)
        for (inside, _), same in zip(todo, results):
            compared.add(keys[inside]) if same else wrong.append(f"{inside} (rows)")
        print(f"{tag}: {len(seen)} files, {len(jobs)} tables ({len(todo)} compared now), {len(copies)} copies, {len(wrong)} wrong ({time.time() - start:.0f} s)", *wrong[:20], sep="\n  ", flush=True)
        good &= not wrong
    return good


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["list", "diff", "restore", "import", "verify"])
    parser.add_argument("rest", nargs="*")
    parser.add_argument("--branch", default="na")
    parser.add_argument("--message")
    args = parser.parse_args()
    if args.command == "list":
        print(git("for-each-ref", "--sort=creatordate", "--format=%(refname:short)  %(subject)", "refs/tags").decode().strip())
    elif args.command == "diff":
        show_diff(*args.rest)
    elif args.command == "restore":
        restore(args.rest[0], args.rest[1:])
    elif args.command == "import":
        tag, folder = args.rest
        store(tag, [("", folder)], args.message or f"Game files of {tag}", args.branch, datetime.fromisoformat(tag[-10:]))
        pack()
    else:
        sys.exit(0 if verify(list(zip(args.rest[::2], args.rest[1::2]))) else 1)


if __name__ == "__main__":
    main()
