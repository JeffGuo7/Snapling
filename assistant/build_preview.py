"""Build a pinned local launcher and optional companions in target/. No installer."""

import argparse
import hashlib
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SUFFIX = ".exe" if os.name == "nt" else ""


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--sheets", action="store_true", help="include the local sheet plugin"
    )
    parser.add_argument(
        "--listen",
        type=Path,
        help="trusted first-party speech worker (without weights)",
    )
    args = parser.parse_args()
    env = os.environ.copy()
    for key in [
        "SNAPLING_PREVIEW_SHEETS_SHA256",
        "SNAPLING_LISTEN_SHA256",
        "SNAPLING_ASSISTANT_SHA256",
    ]:
        env.pop(key, None)
    out = ROOT.parent / "target"
    out.mkdir(exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix="hub-", dir=out))

    def build(project, name, dest):
        # Distinct target directories keep the root launcher and UI feature sets separate.
        target = project / "target"
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--bin",
                name,
                "--target-dir",
                str(target),
            ],
            cwd=project,
            env=env,
            check=True,
        )
        result = stage / (dest + SUFFIX)
        shutil.copy2(target / "release" / (name + SUFFIX), result)
        return digest(result)

    if args.listen:
        folder = stage / "speech"
        folder.mkdir()
        worker = folder / ("snapling-listen" + SUFFIX)
        shutil.copy2(args.listen, worker)
        env["SNAPLING_LISTEN_SHA256"] = digest(worker)
    if args.sheets:
        env["SNAPLING_PREVIEW_SHEETS_SHA256"] = build(
            ROOT, "snapling-assistant", "snapling-sheets"
        )
    env["SNAPLING_ASSISTANT_SHA256"] = build(ROOT, "snapling-hub", "snapling-hub")
    env["SNAPLING_LAB"] = "1"
    build(ROOT.parent, "snapling", "snapling")
    print(stage)


if __name__ == "__main__":
    main()
