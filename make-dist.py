"""Builds dist/KavIDE-v<version>-windows-x64.zip: the fully portable KavIDE.

Unzip it anywhere (USB stick, Desktop, D:\\) and start KavIDE.exe - JDK and all
toolchains are inside, nothing has to be installed. Runs on Windows 10 and 11 (x64).

Usage:  python make-dist.py            (uses the KavIDE.exe in this folder)
"""
import os
import re
import sys
import zipfile

ROOT = os.path.dirname(os.path.abspath(__file__))

# personal files of this PC stay out: the zip starts with default settings
SKIP_DATA = {"settings.json", "state.json", "usage.json", "keybindings.json", "kavsh"}
SKIP_DIRS = {".downloads", "__pycache__"}


def version():
    txt = open(os.path.join(ROOT, "Cargo.toml"), encoding="utf-8").read()
    return re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M).group(1)


def files():
    """(path on disk, path in zip) for everything that belongs to the portable app."""
    yield os.path.join(ROOT, "KavIDE.exe"), "KavIDE.exe"
    if os.path.isfile(os.path.join(ROOT, "KavIDE-TUI.exe")):
        yield os.path.join(ROOT, "KavIDE-TUI.exe"), "KavIDE-TUI.exe"
    yield os.path.join(ROOT, "README.md"), "README.md"
    for top in ("jdk", "tools", "themes", "data"):
        base = os.path.join(ROOT, top)
        for d, dirs, fs in os.walk(base):
            rel = os.path.relpath(d, ROOT)
            if top == "data" and d == base:
                dirs[:] = [x for x in dirs if x not in SKIP_DATA]
                fs = [x for x in fs if x not in SKIP_DATA]
            dirs[:] = [x for x in dirs if x not in SKIP_DIRS]
            for f in fs:
                yield os.path.join(d, f), os.path.join(rel, f).replace("\\", "/")


def main():
    v = version()
    name = f"KavIDE-v{v}-windows-x64"
    out_dir = os.path.join(ROOT, "dist")
    os.makedirs(out_dir, exist_ok=True)
    out = os.path.join(out_dir, name + ".zip")
    tmp = out + ".part"
    n = 0
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED, compresslevel=6, allowZip64=True, strict_timestamps=False) as z:
        for src, arc in files():
            z.write(src, f"{name}/{arc}")
            n += 1
            if n % 5000 == 0:
                print(f"  {n} files ...", flush=True)
        # empty folder for the user's projects
        z.writestr(f"{name}/Projects/", "")
    os.replace(tmp, out)
    # older zips are replaced: dist/ only holds the newest version
    for f in os.listdir(out_dir):
        if f.endswith(".zip") and f != name + ".zip":
            os.remove(os.path.join(out_dir, f))
    print(f"{out}  ({n} files, {os.path.getsize(out) / 1e9:.2f} GB)")


if __name__ == "__main__":
    sys.exit(main())
