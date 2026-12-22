"""Package release binaries without fetching dependencies or publishing them."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
dist = root / "dist"
dist.mkdir(exist_ok=True)
version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("platform", choices=["windows", "macos", "linux"])
parser.add_argument("--windows-target", default="x86_64-pc-windows-msvc")
args = parser.parse_args()
arch = "universal" if args.platform == "macos" else "x86_64"
name = f"SonicDesk-{version}-{args.platform}-{arch}"


def macos(folder):
    app = folder / "SonicDesk.app"
    contents = app / "Contents"
    executable = contents / "MacOS/SonicDesk"
    executable.parent.mkdir(parents=True)
    inputs = [target / f"{cpu}-apple-darwin/release/sonicdesk" for cpu in ("x86_64", "aarch64")]
    lipo = "lipo" if sys.platform == "darwin" else "llvm-lipo"
    subprocess.run([lipo, "-create", *inputs, "-output", executable], check=True)
    executable.chmod(0o755)
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleName": "SonicDesk",
        "CFBundleExecutable": "SonicDesk",
        "CFBundleIdentifier": "org.sonicdesk.SonicDesk",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "CFBundlePackageType": "APPL",
        "LSMinimumSystemVersion": "12.0",
        "LSUIElement": True,
    }))
    framework = contents / "Frameworks/SDL3.framework"
    shutil.copytree(Path(os.environ["SDL3_DIR"]) / "SDL3.framework", framework,
                    symlinks=True, ignore=shutil.ignore_patterns("Headers", "_CodeSignature"))
    if sys.platform == "darwin":
        for item in (framework, app):
            subprocess.run(["codesign", "--force", "--sign", "-", item], check=True)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    else:
        subprocess.run(["rcodesign", "sign", app], check=True)
        # Ad hoc builds have no CMS identity. Use Apple codesign in macOS CI
        # for strict verification. Check both universal binaries here.
        for file in (executable, framework / "SDL3"):
            subprocess.run([lipo, file, "-verify_arch", "arm64", "x86_64"], check=True)
            subprocess.run(["rcodesign", "print-signature-info", file],
                           stdout=subprocess.DEVNULL, check=True)
    archive = dist / f"{name}.zip"
    if sys.platform == "darwin":
        subprocess.run(["ditto", "-c", "-k", "--keepParent", folder, archive], check=True)
    else:
        subprocess.run(["bsdtar", "--format=zip", "-cf", archive, "-C", folder.parent, name], check=True)
    return archive


def windows(folder):
    lib = Path(os.environ["SDL3_DIR"])
    dll = lib / "SDL3.dll"
    if not dll.exists():
        dll = lib.parent / "bin/SDL3.dll"
    shutil.copy2(dll, folder)
    shutil.copy2(lib.parents[1] / "LICENSE.txt", folder / "SDL3-LICENSE.txt")
    shutil.copy2(target / args.windows_target / "release/sonicdesk.exe", folder / "SonicDesk.exe")
    archive = dist / f"{name}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as out:
        for file in folder.iterdir():
            out.write(file, file.relative_to(folder.parent))
    return archive


def linux(folder):
    for tool in ("sonicdesk", "sonicdesk-settings"):
        shutil.copy2(target / "release" / tool, folder)
    for file in ("sonicdesk.service", "sonicdesk.desktop"):
        shutil.copy2(Path("packaging") / file, folder)
    archive = dist / f"{name}.tar.gz"
    with tarfile.open(archive, "w:gz") as out:
        out.add(folder, arcname=name)
    return archive


with tempfile.TemporaryDirectory() as temp:
    stage = Path(temp) / name
    stage.mkdir()
    shutil.copy2("LICENSE", stage)
    shutil.copy2("config/default.toml", stage)
    shutil.copy2("assets/soundpacks/mechanical/README.md", stage / "SOUNDS.md")
    shutil.copy2("packaging/START-HERE.txt", stage)
    archive = {"macos": macos, "linux": linux, "windows": windows}[args.platform](stage)
digest = hashlib.sha256(archive.read_bytes()).hexdigest()
Path(f"{archive}.sha256").write_text(f"{digest}  {archive.name}\n")
print(archive)
