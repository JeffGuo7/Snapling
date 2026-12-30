"""Explicit native test packaging. Never uploads, installs or downloads a runtime."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import companions

ROOT = Path(__file__).resolve().parents[1]
KERNEL = ("node", "models.json", "pi.cjs", "lan.cjs", "pdf.cjs", "PiNotices.txt")


def run(*args):
    subprocess.run(args, check=True, cwd=ROOT)


def collect_licenses(meta):
    result = []
    for dep in meta["packages"]:
        if not dep["source"]:
            continue
        folder = Path(dep["manifest_path"]).parent
        docs = sorted(f for f in folder.iterdir() if f.is_file()
                      and f.name.upper().startswith(("LICENSE", "NOTICE", "COPYING")))
        result.append(dep["name"] + " " + dep["version"])
        if dep["name"] == "qrcodegen":
            text = (folder / "src/lib.rs").read_text("utf8").split("*/", 1)[0]
            if "Project Nayuki" not in text:
                raise ValueError(dep["name"])
            result.append(text + "*/")
        elif docs:
            result.extend(f.read_text("utf8") for f in docs)
        else:
            raise ValueError("Check the license for " + dep["name"])
    return "\n\n".join(result)


def stage(dest, meta, executable_dir=None):
    kernel = dest / "kernel"
    kernel.mkdir(parents=True)
    binary = executable_dir or dest
    binary.mkdir(exist_ok=True)
    shutil.copy2(ROOT / "target/release/snapling", binary)
    for name in companions.BINARIES:
        shutil.copy2(companions.OUT / name, binary)
    shutil.copy2(companions.OUT / "AssistantNotices.txt", dest)
    for name in KERNEL:
        shutil.copy2(ROOT / "target/pi" / name, kernel)
    shutil.copy2(ROOT / "LICENSE", dest)
    shutil.copy2(ROOT / "portable/来源与许可.txt", dest / "Notices.txt")
    (dest / "RustNotices.txt").write_text(collect_licenses(meta), "utf8")
    run(binary / "snapling", "--help")
    run(kernel / "node", "--version")


def mac(folder, output, version, meta):
    volume = folder / "volume"
    app = volume / "Snapling.app"
    contents = app / "Contents"
    resources = contents / "Resources"
    resources.mkdir(parents=True)
    stage(resources, meta, contents / "MacOS")
    icon = folder / "Snapling.iconset"
    icon.mkdir()
    for size in [16, 32, 128, 256, 512]:
        for scale, suffix in [(1, ""), (2, "@2x")]:
            run("sips", "-Z", str(size * scale), ROOT / "assets/swift.png", "--out",
                icon / f"icon_{size}x{size}{suffix}.png")
    run("iconutil", "-c", "icns", icon, "-o", resources / "Snapling.icns")
    info = dict(CFBundleName="Snapling", CFBundleDisplayName="Snapling",
                CFBundleIdentifier="net.snapling.desktop", CFBundleIconFile="Snapling",
                CFBundleExecutable="snapling", CFBundlePackageType="APPL",
                CFBundleShortVersionString=version, CFBundleVersion=version,
                CFBundleDevelopmentRegion="en", CFBundleLocalizations=["zh_CN", "en", "ja", "ko"],
                NSHighResolutionCapable=True, LSMinimumSystemVersion="12.0",
                NSMicrophoneUsageDescription="Record only when you request offline Mandarin dictation.",
                NSDesktopFolderUsageDescription="Open files you choose for a task.",
                NSLocalNetworkUsageDescription="Share files only when you start LAN transfer.")
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    # Local testing only. Developer ID and notarization are separate release steps.
    run("codesign", "--force", "--sign", "-", resources / "kernel/node")
    run("codesign", "--force", "--sign", "-", app)
    run("codesign", "--verify", "--deep", "--strict", app)
    companions.verify(contents / "MacOS")
    (volume / "Applications").symlink_to("/Applications")
    run("hdiutil", "create", "-volname", "Snapling", "-srcfolder", volume, "-format", "UDZO", output)
    run("hdiutil", "verify", output)


def linux(folder, output, version, meta, arch, kind):
    root = folder / "Snapling.AppDir"
    usr = root / "usr"
    stage(usr / "lib/snapling", meta)
    companions.verify(usr / "lib/snapling")
    (usr / "bin").mkdir()
    (usr / "bin/snapling").symlink_to("../lib/snapling/snapling")
    icon = usr / "share/icons/hicolor/512x512/apps/snapling.png"
    icon.parent.mkdir(parents=True)
    shutil.copy2(ROOT / "assets/swift.png", icon)
    desktop = usr / "share/applications/net.snapling.desktop"
    desktop.parent.mkdir(parents=True)
    desktop.write_text("""[Desktop Entry]
Type=Application
Name=Snapling
Name[zh_CN]=轻划
Exec=snapling
Terminal=false
Icon=snapling
Categories=Utility;
""", "utf8")
    if kind == "deb":
        (root / "DEBIAN").mkdir()
        (root / "DEBIAN/control").write_text(
            f"Package: snapling\nVersion: {version}\nArchitecture: {arch}\n"
            "Maintainer: Snapling <guojeff7@gmail.com>\nSection: utils\nPriority: optional\n"
            "Depends: libc6, libstdc++6, python3, python3-gi, gir1.2-gtk-3.0, "
            "gir1.2-webkit2-4.1, libasound2t64 | libasound2, zenity, curl, libsecret-tools, libxi6, libxfixes3\n"
            "Recommends: xclip, wl-clipboard, gnome-screenshot | kde-spectacle | grim, "
            "slurp, tesseract-ocr, tesseract-ocr-eng, tesseract-ocr-chi-sim, "
            "tesseract-ocr-jpn, tesseract-ocr-kor\n"
            "Description: Snapling desktop launcher and translation tools\n", "utf8")
        run("dpkg-deb", "--build", "--root-owner-group", root, output)
        run("dpkg-deb", "--info", output)
    else:
        shutil.copy2(desktop, root)
        shutil.copy2(icon, root)
        entry = root / "AppRun"
        entry.write_text('#!/bin/sh\nexec "$APPDIR/usr/bin/snapling" "$@"\n', "utf8")
        entry.chmod(0o755)
        runtime = os.environ.get("SNAPLING_APPIMAGE_RUNTIME")
        args = ["--runtime-file", runtime] if runtime else []
        run("appimagetool", *args, root, output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=["deb", "AppImage", "dmg"])
    kind = parser.parse_args().kind
    if sys.platform != ("darwin" if kind == "dmg" else "linux"):
        parser.error("Build on the target OS and architecture")
    arch = {"x86_64": "amd64", "arm64": "arm64", "aarch64": "arm64"}[platform.machine()]
    triple = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", triple], cwd=ROOT))
    version = next(p["version"] for p in meta["packages"] if p["id"] == meta["resolve"]["root"])
    companions.build()
    run("npm", "--prefix", "kernel", "run", "build")
    run("node", "kernel/check-bundle.cjs")
    output = ROOT / "dist" / f"Snapling-{version}-{arch}.{kind}"
    output.parent.mkdir(exist_ok=True)
    checksum = output.with_name(output.name + ".sha256")
    if output.exists() or checksum.exists():
        raise FileExistsError(output)
    with TemporaryDirectory(dir=output.parent) as temp:
        folder = Path(temp)
        candidate = folder / output.name
        if kind == "dmg":
            mac(folder, candidate, version, meta)
        else:
            linux(folder, candidate, version, meta, arch, kind)
        with candidate.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        os.link(candidate, output)
        with checksum.open("x", encoding="ascii") as stream:
            stream.write(f"{digest}  {output.name}\n")
    print(output)


if __name__ == "__main__":
    main()
