"""Builds the release zip of one version: KavIDE-vX.Y.Z-windows-x64.zip

Everything except the toolchains: KavIDE.exe (window), KavIDE-TUI.exe (terminal
mode, from v0.6.0 on), README, the tool installer
(get-tools.ps1 + "Install Tools.cmd", no admin rights needed) and empty
Projects/ and themes/ folders. Java and the languages are installed later,
from inside KavIDE (Alt+P -> "Tools: Install Java & Language Tools") or with
"Install Tools.cmd".

Usage:  python make-release-zip.py [vX.Y.Z ...] [--out DIR]
        (no version = the current one from Cargo.toml; files come from versions/vX.Y.Z)
"""
import os
import re
import sys
import zipfile

ROOT = os.path.dirname(os.path.abspath(__file__))

INSTALL_TXT = """KavIDE {v}
==========

1. Start KavIDE.exe{tui} (Windows may warn: "More info" -> "Run anyway").
2. Install Java and the languages you want - no admin rights needed:
     in KavIDE: Alt+P -> "Tools: Install Java & Language Tools"
     or double-click "Install Tools.cmd" in this folder.
   They go into jdk\\ and tools\\ here. Nothing is installed into Windows.

Your projects go into Projects\\, your settings into data\\.
To remove KavIDE, delete this folder.
"""


def current():
    txt = open(os.path.join(ROOT, "Cargo.toml"), encoding="utf-8").read()
    return "v" + re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M).group(1)


def build(v, out_dir):
    vdir = os.path.join(ROOT, "versions", v)
    readme = os.path.join(vdir, "source", "README.md")
    name = f"KavIDE-{v}-windows-x64"
    out = os.path.join(out_dir, name + ".zip")
    with zipfile.ZipFile(out + ".part", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(os.path.join(vdir, "KavIDE.exe"), f"{name}/KavIDE.exe")
        tui = os.path.join(vdir, "KavIDE-TUI.exe")
        if os.path.isfile(tui):
            z.write(tui, f"{name}/KavIDE-TUI.exe")
        if os.path.isfile(readme):
            z.write(readme, f"{name}/README.md")
        z.write(os.path.join(ROOT, "assets", "get-tools.ps1"), f"{name}/get-tools.ps1")
        z.write(os.path.join(ROOT, "assets", "Install Tools.cmd"), f"{name}/Install Tools.cmd")
        z.writestr(f"{name}/INSTALL.txt", INSTALL_TXT.format(v=v, tui=" (window) or KavIDE-TUI.exe (terminal mode)" if os.path.isfile(tui) else "").replace("\n", "\r\n"))
        for d in ("Projects", "themes", "data"):
            z.writestr(f"{name}/{d}/", "")
    os.replace(out + ".part", out)
    return out


def main():
    args = sys.argv[1:]
    out_dir = os.path.join(ROOT, "dist")
    if "--out" in args:
        i = args.index("--out")
        out_dir = args[i + 1]
        del args[i:i + 2]
    os.makedirs(out_dir, exist_ok=True)
    for v in args or [current()]:
        p = build(v, out_dir)
        print(f"{p}  {os.path.getsize(p) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
