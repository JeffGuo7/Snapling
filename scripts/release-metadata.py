"""Validate local CI artifacts and generate the public four-platform update manifest."""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf8"))["package"]["version"]
MANIFEST = ROOT / "website/release.json"


def verify(folder, name):
    path = folder / name
    if not path.is_file() or path.stat().st_size < 1024 * 1024:
        raise ValueError(f"Missing or truncated file: {name}")
    with path.open("rb") as stream:
        header = stream.read(16)
        if name.endswith(".exe"):
            assert header.startswith(b"MZ")
        elif name.endswith(".AppImage"):
            assert header.startswith(b"\x7fELF") and header[8:11] == b"AI\x02"
        elif name.endswith(".deb"):
            assert header.startswith(b"!<arch>\n")
        elif name.endswith(".dmg"):
            stream.seek(-512, 2)
            assert stream.read(4) == b"koly"
        stream.seek(0)
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if (folder / (name + ".sha256")).read_bytes() != f"{digest}  {name}\n".encode():
        raise ValueError(f"Checksum mismatch: {name}")
    return dict(name=name, bytes=path.stat().st_size, sha256=digest)


def metadata(folder):
    win = verify(folder, "Snapling-Setup-x64.exe")
    results = {}
    for key, arch, formats in [
        ("macos-aarch64", "arm64", ("dmg",)),
        ("macos-x86_64", "amd64", ("dmg",)),
        ("linux-x86_64", "amd64", ("deb", "AppImage")),
    ]:
        files = {kind: verify(folder, f"Snapling-{VERSION}-{arch}.{kind}") for kind in formats}
        results[key] = dict(version=VERSION, files=files)
    # Keep the original top-level Windows fields and the 4 KiB limit for old clients.
    return dict(version=VERSION, bytes=win["bytes"], sha256=win["sha256"], platforms=results)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folder", type=Path)
    cli.add_argument("--write", action="store_true")
    args = cli.parse_args()
    payload = (json.dumps(metadata(args.folder), indent=2) + "\n").encode()
    if len(payload) > 4096:
        raise ValueError("Manifest exceeds the Windows updater limit")
    if args.write:
        MANIFEST.write_bytes(payload)
    elif MANIFEST.read_bytes() != payload:
        raise ValueError("Published metadata differs from the candidate")
    print("Checked all five installers and checksum files for", VERSION, flush=True)
    if sys.platform == "win32":
        # Local NTFS integrity labels do not travel with GitHub release assets.
        # Report local execution restrictions without rejecting verified bytes.
        check = subprocess.run([sys.executable, "-I", str(ROOT / "scripts/check-setup-integrity.py"),
                                str(args.folder / "Snapling-Setup-x64.exe")])
        if check.returncode:
            print("Local setup preflight failed. Do not run the EXE in this folder.", file=sys.stderr)


if __name__ == "__main__":
    main()
