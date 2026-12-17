"""Downloads the official portable toolchains of KavIDE into <root>/tools/<name>.
usage: python fetch-tools.py [root] [name ...]     (root = folder of this script)
names: mingw python node go kotlin ruby php dart lua busybox dotnet rust"""
import json, os, re, shutil, subprocess, sys, urllib.request, zipfile, concurrent.futures as cf

ROOT = sys.argv[1] if len(sys.argv) > 1 and os.path.isdir(sys.argv[1]) else os.path.dirname(os.path.abspath(__file__))
if len(sys.argv) > 1 and os.path.isdir(sys.argv[1]):
    sys.argv.pop(1)
TOOLS = os.path.join(ROOT, "tools")
DL = os.path.join(ROOT, "tools", ".downloads")
os.makedirs(TOOLS, exist_ok=True)
os.makedirs(DL, exist_ok=True)
UA = {"User-Agent": "portable-toolchain-fetcher"}


def log(*a):
    print(*a, flush=True)


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
        return r.read()


def js(url):
    return json.loads(get(url))


def download(url, name):
    dst = os.path.join(DL, name)
    if os.path.exists(dst) and os.path.getsize(dst) > 0:
        return dst
    log("  downloading", url)
    subprocess.run(["curl", "-L", "--fail", "--retry", "3", "-s", "-o", dst + ".part", url], check=True)
    os.replace(dst + ".part", dst)
    return dst


def gh_asset(repo, pat, latest=True):
    rels = [js(f"https://api.github.com/repos/{repo}/releases/latest")] if latest else js(f"https://api.github.com/repos/{repo}/releases?per_page=15")
    for rel in rels:
        if rel.get("prerelease"):
            continue
        for a in rel["assets"]:
            if re.search(pat, a["name"]):
                return a["browser_download_url"], a["name"]
    raise RuntimeError(f"no asset {pat} in {repo}")


def unzip_into(archive, dest, strip_single=True):
    """Extract; if the archive has one top folder, its contents become dest."""
    tmp = dest + ".tmp"
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    if archive.endswith(".zip") or archive.endswith(".nupkg"):
        with zipfile.ZipFile(archive) as z:
            z.extractall(tmp)
    else:
        subprocess.run(["7z", "x", "-y", f"-o{tmp}", archive], check=True, stdout=subprocess.DEVNULL)
    src = tmp
    items = os.listdir(tmp)
    if strip_single and len(items) == 1 and os.path.isdir(os.path.join(tmp, items[0])):
        src = os.path.join(tmp, items[0])
    shutil.rmtree(dest, ignore_errors=True)
    shutil.move(src, dest)
    shutil.rmtree(tmp, ignore_errors=True)


def t_mingw():
    url, name = gh_asset("brechtsanders/winlibs_mingw", r"^winlibs-x86_64-posix-seh-gcc-[\d.]+-mingw-w64msvcrt-[\d.]+-r\d+\.zip$", latest=False)
    unzip_into(download(url, name), os.path.join(TOOLS, "mingw"))
    return name


def t_python():
    vs = js("https://api.nuget.org/v3-flatcontainer/python/index.json")["versions"]
    v = [x for x in vs if re.fullmatch(r"\d+\.\d+\.\d+", x)][-1]
    f = download(f"https://api.nuget.org/v3-flatcontainer/python/{v}/python.{v}.nupkg", f"python.{v}.zip")
    tmp = os.path.join(DL, "py_x")
    shutil.rmtree(tmp, ignore_errors=True)
    with zipfile.ZipFile(f) as z:
        z.extractall(tmp)
    dest = os.path.join(TOOLS, "python")
    shutil.rmtree(dest, ignore_errors=True)
    shutil.move(os.path.join(tmp, "tools"), dest)
    shutil.rmtree(tmp, ignore_errors=True)
    subprocess.run([os.path.join(dest, "python.exe"), "-m", "ensurepip", "--default-pip"], check=False, stdout=subprocess.DEVNULL)
    # portable pip launchers (pip.exe would hard-code the drive letter)
    for n in ("pip", "pip3"):
        open(os.path.join(dest, n + ".cmd"), "w", newline="\r\n").write('@"%~dp0python.exe" -m pip %*\n')
    return "python " + v


def t_node():
    rel = next(r for r in js("https://nodejs.org/dist/index.json") if r["lts"])
    v = rel["version"]
    f = download(f"https://nodejs.org/dist/{v}/node-{v}-win-x64.zip", f"node-{v}.zip")
    dest = os.path.join(TOOLS, "node")
    unzip_into(f, dest)
    # TypeScript compiler preinstalled so TS projects build offline
    env = dict(os.environ, PATH=dest + os.pathsep + os.environ["PATH"])
    subprocess.run([os.path.join(dest, "npm.cmd"), "install", "-g", "--prefix", dest, "typescript"], check=True, env=env, stdout=subprocess.DEVNULL, shell=False)
    return "node " + v


def t_go():
    rel = next(r for r in js("https://go.dev/dl/?mode=json") if r["stable"])
    fn = next(x["filename"] for x in rel["files"] if x["os"] == "windows" and x["arch"] == "amd64" and x["kind"] == "archive")
    unzip_into(download("https://go.dev/dl/" + fn, fn), os.path.join(TOOLS, "go"))
    return rel["version"]


def t_kotlin():
    url, name = gh_asset("JetBrains/kotlin", r"^kotlin-compiler-[\d.]+\.zip$")
    dest = os.path.join(TOOLS, "kotlin")
    unzip_into(download(url, name), dest)
    # the extension-less files are bash scripts; kavsh (busybox) would pick them over the .bat
    b = os.path.join(dest, "bin")
    for f in os.listdir(b):
        if "." not in f:
            os.remove(os.path.join(b, f))
    return name


def t_ruby():
    url, name = gh_asset("oneclick/rubyinstaller2", r"^rubyinstaller-[\d.]+-\d+-x64\.7z$")
    unzip_into(download(url, name), os.path.join(TOOLS, "ruby"))
    return name


def t_php():
    rels = js("https://windows.php.net/downloads/releases/releases.json")
    best = max(rels.keys(), key=lambda k: [int(x) for x in k.split(".")])
    rel = rels[best]
    key = next(k for k in rel if k.startswith("nts-") and k.endswith("-x64"))
    fn = rel[key]["zip"]["path"]
    dest = os.path.join(TOOLS, "php")
    unzip_into(download("https://windows.php.net/downloads/releases/" + fn, fn), dest, strip_single=False)
    ini = os.path.join(dest, "php.ini-development")
    if os.path.exists(ini) and not os.path.exists(os.path.join(dest, "php.ini")):
        s = open(ini, encoding="utf-8", errors="replace").read()
        s = s.replace(';extension_dir = "ext"', 'extension_dir = "ext"')
        for e in ("curl", "mbstring", "openssl", "pdo_sqlite", "sqlite3", "fileinfo"):
            s = s.replace(f";extension={e}", f"extension={e}")
        open(os.path.join(dest, "php.ini"), "w", encoding="utf-8").write(s)
    # PHP needs the newest VC++ runtime; ship it app-local (allowed by Microsoft)
    for dll in ("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"):
        sysdll = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", dll)
        if os.path.exists(sysdll):
            shutil.copy(sysdll, dest)
    return fn


def t_dart():
    fn = "dartsdk-windows-x64-release.zip"
    unzip_into(download("https://storage.googleapis.com/dart-archive/channels/stable/release/latest/sdk/" + fn, fn), os.path.join(TOOLS, "dart"))
    return open(os.path.join(TOOLS, "dart", "version")).read().strip()


def t_lua():
    # LuaBinaries: newest 5.x folder that has Windows x64 executables
    page = get("https://sourceforge.net/projects/luabinaries/files/").decode("utf-8", "replace")
    vers = sorted(set(re.findall(r"/files/(5\.\d+\.\d+)/", page)), key=lambda v: [int(x) for x in v.split(".")], reverse=True)
    for v in vers:
        fn = f"lua-{v}_Win64_bin.zip"
        try:
            f = download(f"https://sourceforge.net/projects/luabinaries/files/{v}/Tools%20Executables/{fn}/download", fn)
            with zipfile.ZipFile(f):
                pass
        except Exception:
            p = os.path.join(DL, fn)
            if os.path.exists(p):
                os.remove(p)
            continue
        dest = os.path.join(TOOLS, "lua")
        unzip_into(f, dest, strip_single=False)
        for x in os.listdir(dest):
            m = re.fullmatch(r"lua(\d+)\.exe", x)
            if m:
                shutil.copy(os.path.join(dest, x), os.path.join(dest, "lua.exe"))
            m = re.fullmatch(r"luac(\d+)\.exe", x)
            if m:
                shutil.copy(os.path.join(dest, x), os.path.join(dest, "luac.exe"))
        return "lua " + v
    raise RuntimeError("no lua found")


def t_busybox():
    dest = os.path.join(TOOLS, "busybox")
    os.makedirs(dest, exist_ok=True)
    f = download("https://frippery.org/files/busybox/busybox64u.exe", "busybox64u.exe")
    shutil.copy(f, os.path.join(dest, "busybox.exe"))
    # busybox picks the applet from its own file name
    for n in ("bash", "sh"):
        shutil.copy(f, os.path.join(dest, f"{n}.exe"))
    return "busybox-w32"


def t_dotnet():
    dest = os.path.join(TOOLS, "dotnet")
    ps1 = download("https://dot.net/v1/dotnet-install.ps1", "dotnet-install.ps1")
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ps1, "-Channel", "LTS", "-InstallDir", dest, "-NoPath"], check=True, stdout=subprocess.DEVNULL)
    return "dotnet " + subprocess.run([os.path.join(dest, "dotnet.exe"), "--version"], capture_output=True, text=True).stdout.strip()


def t_rust():
    base = os.path.join(TOOLS, "rust")
    env = dict(os.environ, RUSTUP_HOME=os.path.join(base, "rustup"), CARGO_HOME=os.path.join(base, "cargo"))
    init = download("https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe", "rustup-init.exe")
    subprocess.run([init, "-y", "--no-modify-path", "--profile", "minimal", "--default-host", "x86_64-pc-windows-gnu",
                    "--default-toolchain", "stable-x86_64-pc-windows-gnu", "-c", "rustfmt"], check=True, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    r = subprocess.run([os.path.join(base, "cargo", "bin", "rustc.exe"), "--version"], capture_output=True, text=True, env=env)
    return r.stdout.strip()


ALL = {k[2:]: v for k, v in globals().items() if k.startswith("t_")}
names = sys.argv[1:] or list(ALL)


def run(n):
    try:
        return n, "OK  " + ALL[n]()
    except Exception as e:
        return n, f"FAIL {type(e).__name__}: {e}"


with cf.ThreadPoolExecutor(6) as ex:
    for n, res in ex.map(run, names):
        log(f"{n:8} {res}")
