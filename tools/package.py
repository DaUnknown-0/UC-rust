"""package.py [--fast] [--only ff,atlas] [--mods] [--all] [--zip] [--into <BepInEx folder>]: packs out/ (or RUST_OUT) for the switch between C# and Rust (loader/switch).

Every mod has a repository and releases of its own. Its release carries `<assembly>-rust.zip`: the loader, the native DLL, the host and the switch.
The Mod Manager puts it into the package the player has (mods/ff/manager/src/rust_update.rs). The release of TOR - Forgotten Fixes also carries
`tor-mods-rust.zip` with all public mods, for the button of the C# version: it knows one package only.

(nothing)      out/package: all public mods, as the button unpacks them; --only: just these; --all: the private ones as well
--zip          out/tor-mods-rust.zip with its checksum
--names public|all: only prints the folders in mods/
--mods         out/mods/<assembly>-rust.zip with its checksum, one per mod
The number of a package with several mods is the one of Forgotten Fixes. Take the native DLLs from a normal build, never from FAST=1."""
import hashlib, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path
R = Path(__file__).resolve().parents[1]
OUT = R / os.environ.get("RUST_OUT", "out")
# Name, assembly of the loader, native DLL, folder of the C# mod it replaces, folder in mods/ (its version.txt), public.
MODS = [
    ("Unknown's Collection", "UnknownsCollection", "uc", "UnknownsCollection", "uc", True),
]
NATIVE = {assembly: native for _, assembly, native, *_ in MODS}
HOST, SWITCH = "TorRustHost.dll", "TorRustSwitch.dll"


def entry(kind, f, name): return f"{kind}|{hashlib.sha256(f.read_bytes()).hexdigest().upper()}|{f.stat().st_size}|{name}"
def basis(folder):
    """Version and commit of the C# mod this one was ported from."""
    return (R / f"loader/mods/{folder}/basis.txt").read_text().split()
def guid(assembly):
    text = (R / f"loader/mods/{assembly}/Plugin.cs").read_text(encoding="utf-8")
    return re.search(r'BepInPlugin\((?:"([^"]+)"|Guid)', text)[1] or re.search(r'Guid = "([^"]+)"', text)[1]
def version(home): return (R / f"mods/{home}/version.txt").read_text().strip()
def host_number(): return (R / "loader/host/number.txt").read_text().strip()
def line(mod):
    name, assembly, native, folder, home, _ = mod
    return f"mod|{guid(assembly)}|{name}|{version(home)}|{' '.join(basis(assembly))}|{assembly}|{','.join(own(mod))}"
def own(mod): return [f"{mod[1]}.dll", f"native/{mod[2]}.dll"]


def pack(mods, number, p):
    """The folder of a package: these mods, the host and the switch, and what the manifest says about them. `host`: of several packages the one with
    the higher number brings the host and the switch."""
    shutil.rmtree(p, ignore_errors=True)
    (p / "native").mkdir(parents=True)
    files = [HOST] + [f for m in mods for f in own(m)]
    for f in files: shutil.copyfile(OUT / f, p / f)
    switch = R / "loader/switch/bin/Release/net6.0" / SWITCH
    if any(f.stat().st_mtime > switch.stat().st_mtime for f in (R / "loader/switch").glob("*.cs")): sys.exit(f"{SWITCH} is older than its source, build it with tools/host.sh")
    shutil.copyfile(switch, p / SWITCH)
    for f in p.rglob("*.dll"):  # no folder of this computer in what others get
        data = f.read_bytes().lower()
        for here in {str(Path.home()).lower(), Path.home().as_posix().lower(), str(R).lower(), R.as_posix().lower()}:
            if here.encode() in data or here.encode("utf-16-le") in data: sys.exit(f"{f.name} names a folder of this computer, build it with tools/cargo.sh")
    lines = [f"version|{number}", "bits|32", f"host|{host_number()}"] + [line(m) for m in mods] + [entry("patcher", p / SWITCH, SWITCH)] + [entry("file", p / f, f) for f in files]
    (p / "manifest.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return lines
def zipped(p, to):
    to.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(to, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for f in sorted(p.rglob("*")):
            if f.is_file(): z.write(f, f.relative_to(p).as_posix())
    to.with_name(to.name + ".sha256").write_text(hashlib.sha256(to.read_bytes()).hexdigest() + f"  {to.name}\n", newline="\n")
    return f"{to.name:32} {to.stat().st_size:>10}"


def main(a):
    if "--names" in a: print(" ".join(m[4] for m in MODS if m[5] or a[a.index("--names") + 1] == "all")); return 0
    only = a[a.index("--only") + 1].split(",") if "--only" in a else None
    mods = [m for m in MODS if (m[4] in only if only else m[5] or "--all" in a)]
    if "--fast" not in a:
        if (OUT / "native/profile.txt").read_text().strip() != "release": sys.exit("out/native comes from a FAST build")
        if (R / "tools/versions.py").exists() and subprocess.run([sys.executable, str(R / "tools/versions.py"), "check", *[m[4] for m in mods]]).returncode: return 1
    p = OUT / "package"
    lines = pack(mods, version("ff" if any(m[4] == "ff" for m in mods) else mods[0][4]), p)
    if "--mods" in a:
        for m in mods:
            pack([m], version(m[4]), OUT / "mods/one")
            print(zipped(OUT / "mods/one", OUT / f"mods/{m[1]}-rust.zip"), version(m[4]))
        shutil.rmtree(OUT / "mods/one")
    if "--zip" in a: print(zipped(p, OUT / "tor-mods-rust.zip"))
    if "--into" in a:
        to = Path(a[a.index("--into") + 1]) / "rust/package"
        shutil.rmtree(to, ignore_errors=True)
        shutil.copytree(p, to)
    print("\n".join(l[:150] for l in lines)); return 0
if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
