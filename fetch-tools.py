"""Downloads Java (jdk/) and the portable toolchains (tools/<name>) next to KavIDE.exe.
No admin rights needed. The real work is done by assets/get-tools.ps1 (plain PowerShell),
which KavIDE also runs for "Tools: Install Java & Language Tools".
usage: python fetch-tools.py [root] [name ...]     (root = folder of this script)
names: jdk mingw python node go kotlin ruby php dart lua busybox dotnet rust"""
import os, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
root = here
if args and os.path.isdir(args[0]):
    root = args.pop(0)
ps1 = os.path.join(here, "assets", "get-tools.ps1")
sys.exit(subprocess.call(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ps1, "-Root", root, "-Force", *args]
                         if args else ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ps1, "-Root", root]))
