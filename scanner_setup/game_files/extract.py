"""
Pulls what the scripts here read out of the installed game: the tables into scanner_setup/game_files/tables,
the fonts into scanner_setup/game_files/fonts and the icon sheets into scanner_setup/game_files/atlas. None is
tracked. Run again after a game patch.

    python scanner_setup/game_files/extract.py [game folder]

Needs the .NET SDK, lostark-explorer under scanner_setup/game_files/reader/, and the Lost Ark build of umodel with
SDL2_64.dll in scanner_setup/game_files/reader/umodel/.
"""

import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from string import ascii_uppercase

from game import ATLAS, CLIENT, FONTS, HERE, ROOT, TABLES

GAME = r"C:\Program Files (x86)\Steam\steamapps\common\Lost Ark"
UMODEL = ROOT / "scanner_setup/game_files/reader" / "umodel" / "umodel_lostark_v7.exe"


# one package at a time: umodel has crashed on EFUI_IconAtlas_* as a whole
def export(game, letter):
    package = f"EFUI_IconAtlas_{letter}"
    packages = f"{game}/EFGame/ReleasePC/Packages"
    command = [UMODEL, "-export", "-png", "-na", "-game=lostark", "-nameresolve", f"-path={packages}", f"-out={ATLAS}", package]
    done = subprocess.run(command, capture_output=True, text=True, errors="replace")
    if "unable to find package" in done.stdout + done.stderr:
        return
    assert done.returncode == 0 and "Exported" in done.stdout, f"umodel failed on {package}:\n{done.stdout[-500:]}{done.stderr[-500:]}"


def main():
    assert not CLIENT, "this reads the installed client: run it without CLIENT"
    game = sys.argv[1] if len(sys.argv) > 1 else GAME
    tables = subprocess.Popen(["dotnet", "run", "-c", "Release", "--project", HERE / "extract", "--", game, TABLES, FONTS])
    shutil.rmtree(ATLAS, ignore_errors=True)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda letter: export(game, letter), ascii_uppercase))
    assert tables.wait() == 0, "the tables were not extracted"
    print(f"{len(list(ATLAS.rglob('*.png')))} icon sheets")


if __name__ == "__main__":
    main()
