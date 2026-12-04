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

from game import ATLAS, FONTS, HERE, ROOT, TABLES

GAME = r"C:\Program Files (x86)\Steam\steamapps\common\Lost Ark"
UMODEL = ROOT / "scanner_setup/game_files/reader" / "umodel" / "umodel_lostark_v7.exe"


def main():
    game = sys.argv[1] if len(sys.argv) > 1 else GAME
    subprocess.run(["dotnet", "run", "-c", "Release", "--project", HERE / "extract", "--", game, TABLES, FONTS], check=True)
    shutil.rmtree(ATLAS, ignore_errors=True)
    packages = f"{game}/EFGame/ReleasePC/Packages"
    command = [UMODEL, "-export", "-png", "-na", "-game=lostark", "-nameresolve", f"-path={packages}", f"-out={ATLAS}", "EFUI_IconAtlas_*"]
    log = subprocess.run(command, check=True, capture_output=True, text=True).stdout
    print(log.strip().splitlines()[-1])


if __name__ == "__main__":
    main()
