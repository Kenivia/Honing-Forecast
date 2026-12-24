"""
Says whether the installed game client has anything that changes the scanner, and offers to put it in.

    pnpm run check-game-files [--force] [--game <game folder>]

Extracts the client into scanner_setup/game_files/check and runs the generators (chests.py, decoys.py, fonts.py)
there, then compares what they wrote with the tracked files. On a "y" the new files replace the tracked ones and
those of extract.py, and the scanner's config and wasm are built again. A build that had nothing is not looked at
twice, unless --force. Exits with 1 when something was found and not put in.
Whatever the answer, a build that history.py does not have yet is decrypted whole and stored there.
It cannot see a change to how the game draws its windows: pnpm scanner-check on a new capture is the test for that.
"""

import argparse
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from pathlib import Path

import history
import numpy as np
from PIL import Image

from extract import GAME

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
STAGE = HERE / "check"
CHECKED = HERE / "checked.txt"
TEMPLATES = ROOT / "scanner_setup/templates"
PUBLIC_FONTS = ROOT / "public/fonts"
ARCHIVES = ["config.lpk", "data1.lpk", "data2.lpk", "data3.lpk", "data4.lpk", "font.lpk"]

bare = lambda title: title.strip().replace(" (Bound)", "")


def run(script, files, templates, *args):
    start = time.time()
    env = {**os.environ, "GAME_FILES": str(files), "TEMPLATES": str(templates)}
    done = subprocess.run([sys.executable, HERE / script, *args], env=env, capture_output=True, text=True, errors="replace")
    if done.returncode:
        sys.exit(f"{script} failed on the installed client, which a patch can cause:\n{done.stdout[-1000:]}{done.stderr[-3000:]}")
    print(f"  {script} ({time.time() - start:.0f} s): {done.stdout.strip().splitlines()[-1]}", flush=True)


# game.py reading one folder's files
def game_at(files):
    os.environ["GAME_FILES"] = str(files)
    spec = importlib.util.spec_from_file_location(f"game_{files.name}", HERE / "game.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read(path, *keys):
    return {tuple(row[key] for key in keys): row for row in json.loads(path.read_text(encoding="utf-8"))}


def compare_chests(old, new):
    old, new = read(old / "chests.json", "id"), read(new / "chests.json", "id")
    name = lambda row: f"{row['title']} ({row['id']}{', irrelevant' if row.get('irrelevant') else ''})"
    out = [f"new chest: {name(new[key])}" for key in sorted(new.keys() - old.keys())]
    out += [f"chest gone: {name(old[key])}" for key in sorted(old.keys() - new.keys())]
    for key in sorted(old.keys() & new.keys()):
        fields = [field for field in sorted(old[key].keys() | new[key].keys()) if old[key].get(field) != new[key].get(field)]
        if fields:
            out.append(f"chest changed: {name(new[key])}: {', '.join(fields)}")
    return out


def compare_decoys(old, new):
    old, new = read(old / "decoys.json", "icon", "rarity"), read(new / "decoys.json", "icon", "rarity")
    out = [f"new lookalike: {'@'.join(key)}, like {new[key]['like']}" for key in sorted(new.keys() - old.keys())]
    out += [f"lookalike gone: {'@'.join(key)}" for key in sorted(old.keys() - new.keys())]
    return out + [f"lookalike changed: {'@'.join(key)}" for key in sorted(old.keys() & new.keys()) if old[key] != new[key]]


# art both have that is drawn differently: what is new or gone shows in the tables
def compare_art(old, new):
    pixels = lambda path: np.asarray(Image.open(path).convert("RGBA"))
    both = sorted({path.name for path in old.iterdir()} & {path.name for path in new.iterdir()})
    return [f"redrawn: {old.name}/{name}" for name in both if not np.array_equal(pixels(old / name), pixels(new / name))]


def compare_fonts():
    return [
        f"slot number font changed: {path.name}"
        for path in sorted((STAGE / "public_fonts").iterdir())
        if not (PUBLIC_FONTS / path.name).exists() or path.read_bytes() != (PUBLIC_FONTS / path.name).read_bytes()
    ]


# the materials of items.json, which is written by hand: what the generators cannot put in
def compare_materials(old, new):
    titles = {title for (title,) in read(TEMPLATES / "items.json", "title")}

    def drawn(game):
        out = {}
        for _, title, rarity, icon in game.load_index():
            if bare(title) in titles:
                out.setdefault(bare(title), set()).add((icon, rarity))
        return out

    before, now = drawn(old), drawn(new)
    out = [f"material no longer in the game under its title: {title}" for title in sorted(before.keys() - now.keys())]
    for title in sorted(before.keys() & now.keys()):
        if before[title] != now[title]:
            out.append(f"material has other art or rarity: {title}: {sorted(before[title])} -> {sorted(now[title])}")
    art = {pair for pairs in before.values() for pair in pairs}
    for icon in sorted({icon for icon, _ in art} & new.icon_info().keys() & old.icon_info().keys()):
        if not np.array_equal(np.asarray(old.icon_art(icon)), np.asarray(new.icon_art(icon))):
            out.append(f"material art redrawn: {icon}")

    categories_of = lambda game: dict(game.table("Item").execute("select PrimaryKey, Category from Item"))
    old_category, new_category = categories_of(old), categories_of(new)
    old_items = {item[0]: item for item in old.load_index()}
    categories = {old_category[item_id] for item_id, item in old_items.items() if bare(item[1]) in titles}
    for item_id, title, rarity, icon in new.load_index():
        if item_id in old_items or bare(title) in titles:
            continue
        if (icon, rarity) in art:
            out.append(f"new item drawn like a material: {title} ({item_id}, {icon}@{rarity})")
        elif new_category[item_id] in categories:
            out.append(f"new item of a material's category: {title} ({item_id}, {icon}@{rarity})")
    return out


def put_in():
    for name in ("chests.json", "decoys.json"):
        shutil.copy(STAGE / "templates" / name, TEMPLATES)
    for name in ("ChestIcons", "DecoyIcons"):
        shutil.rmtree(TEMPLATES / name)
        shutil.copytree(STAGE / "templates" / name, TEMPLATES / name)
    shutil.copytree(STAGE / "public_fonts", PUBLIC_FONTS, dirs_exist_ok=True)
    # the client's own files go with them: the next check compares with these
    for name in ("tables", "fonts"):
        shutil.copytree(STAGE / name, HERE / name, dirs_exist_ok=True)
    shutil.rmtree(HERE / "atlas", ignore_errors=True)
    shutil.move(STAGE / "atlas", HERE / "atlas")
    shutil.move(STAGE / "icons.npz", HERE / "icons.npz")
    subprocess.run([sys.executable, TEMPLATES / "make_msg_pack.py"], check=True)
    subprocess.run("pnpm run wasm", shell=True, cwd=ROOT, check=True)


# the Steam build with what it was compared with
def stamp(build):
    compared = b"".join((TEMPLATES / name).read_bytes() for name in ("items.json", "chests.json", "decoys.json"))
    return f"{build} {hashlib.sha256(compared).hexdigest()}"


# decrypts the whole client, beside whatever else is going on
def start_decrypting(game):
    command = ["dotnet", "run", "-c", "Release", "--project", HERE / "dump_all", "--", f"{game}/EFGame", STAGE / "decrypted", *ARCHIVES]
    return subprocess.Popen(command, stdout=subprocess.DEVNULL)


def keep(build, decrypting, atlas):
    print("\nStoring this client in the history, a few minutes", flush=True)
    assert decrypting.wait() == 0, "the client was not decrypted whole, so it is not stored"
    last = history.tags("20*")[-1:]
    tag = f"{date.today().isoformat()}-b{build}"
    history.store(tag, [("decrypted", STAGE / "decrypted"), ("extracted/atlas", atlas)], f"Game files of {date.today().isoformat()}, Steam build {build}")
    history.pack()
    if last:
        print(f"What changed since {last[0]}: python scanner_setup/game_files/history.py diff {last[0]} {tag}")


def show(title, lines):
    if lines:
        print(f"\n{title}")
        print("\n".join(f"  - {line}" for line in lines))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--force", action="store_true", help="look again at a build that had nothing")
    parser.add_argument("--game", default=GAME)
    args = parser.parse_args()
    os.environ.pop("CLIENT", None)

    manifest = (Path(args.game).parent.parent / "appmanifest_1599340.acf").read_text(encoding="utf-8")
    build, state = (re.search(rf'"{key}"\s+"(\d+)"', manifest).group(1) for key in ("buildid", "StateFlags"))
    if state != "4":
        print("Steam has an update for the game that is not installed: this checks the client as it is now.")
    kept = history.has_build(build)
    if not args.force and kept and CHECKED.exists() and CHECKED.read_text() == stamp(build):
        print(f"Build {build} was checked before: nothing affects the scanner (--force looks again).")
        return

    print(f"Checking build {build}, about a minute", flush=True)
    shutil.rmtree(STAGE, ignore_errors=True)
    # the generators need the hand-written templates beside what they write
    for name in ("templates", "same_client"):
        (STAGE / name).mkdir(parents=True)
        shutil.copy(TEMPLATES / "items.json", STAGE / name)
    for name in ("Icons", "Backgrounds"):
        shutil.copytree(TEMPLATES / name, STAGE / "templates" / name)
    with ThreadPoolExecutor() as pool:
        # the client the tracked files came from, today: what differs is only chests that expired since
        same_client = pool.submit(run, "chests.py", HERE, STAGE / "same_client")
        run("extract.py", STAGE, STAGE / "templates", args.game)
        run("chests.py", STAGE, STAGE / "templates")
        fonts = pool.submit(run, "fonts.py", STAGE, STAGE / "templates", STAGE / "public_fonts")
        run("decoys.py", STAGE, STAGE / "templates")
        same_client.result()
        fonts.result()

    old, new = game_at(HERE), game_at(STAGE)
    generated = compare_chests(STAGE / "same_client", STAGE / "templates") + compare_decoys(TEMPLATES, STAGE / "templates")
    generated += [line for name in ("ChestIcons", "DecoyIcons") for line in compare_art(TEMPLATES / name, STAGE / "templates" / name)]
    generated += compare_fonts()
    by_hand = compare_materials(old, new)
    for game in (old, new):
        for name in ("Item", "GameMsg"):
            game.table(name).close()

    show("Affects the scanner, the generators put it in:", generated)
    show("Affects the scanner, needs a look by hand (scanner_setup/templates/items.json):", by_hand)
    show("Not from a patch, only expired since the last run:", compare_chests(TEMPLATES, STAGE / "same_client"))
    encrypted = new.icon_list()[1]
    if encrypted:
        print(f"\n{len(encrypted)} icons are still encrypted (not released yet): {', '.join(encrypted)}")

    decrypting = None if kept else start_decrypting(args.game)
    found = generated + by_hand
    if not found:
        print("\nNothing affects the scanner.")
        CHECKED.write_text(stamp(build))
    else:
        try:
            answer = input("\nUpdate the scanner's files to this client and build the wasm? [y/N] ")
        except EOFError:
            answer = ""
        if answer.strip().lower() in ("y", "yes"):
            put_in()
            found = []
            CHECKED.write_text(stamp(build))
            print("\nDone. Read the git diff, then run pnpm scanner-check.")
            show("Still to do by hand:", by_hand)
    if decrypting:
        keep(build, decrypting, STAGE / "atlas" if (STAGE / "atlas").exists() else HERE / "atlas")
    shutil.rmtree(STAGE)
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    main()
