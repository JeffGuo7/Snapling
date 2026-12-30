"""Build the assistant from the leaves upward. Only pinned binaries are packaged."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ASSIST = ROOT / "assistant"
OUT = ROOT / "target/redist"
SUFFIX = ".exe" if os.name == "nt" else ""
BINARIES = ("snapling-hub", "snapling-sheets", "snapling-listen")
# k2-fsa/sherpa-onnx release v2.0.4, static library archives, no voice weights.
ARCHIVES = {
    "win-x64-static-MT-Release": "e20324f24f74efd6977b7b17bd21f0304e019c49f57f03fc81b40302c29a2be3",
    "linux-x64-static": "26b2dcc7d07885bf3d0662c656bd6f8bdd24f83dad024fead68b1571aba052ed",
    "osx-x64-static": "70a47de34c8a1708d80720940b3f197fefef690fd6837e1cbb1772527041a9a2",
    "osx-arm64-static": "9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e",
}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def libraries():
    target = {"win32": "win-x64-static-MT-Release", "linux": "linux-x64-static",
              "darwin": "osx-arm64-static" if platform.machine() == "arm64" else "osx-x64-static"}[sys.platform]
    name = f"sherpa-onnx-v2.0.4-{target}-lib.tar.bz2"
    cache = ASSIST / "speech/target/sherpa-onnx-prebuilt"
    cache.mkdir(exist_ok=True, parents=True)
    file = cache / name
    if not file.exists():
        part = file.with_suffix(".part")
        subprocess.run(["curl", "--fail", "-L", "--retry", "3", "--proto", "=https",
                        "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/" + name,
                        "-o", str(part)], check=True)
        if digest(part) != ARCHIVES[target]:
            raise ValueError("Incorrect speech dependency")
        part.replace(file)
    if digest(file) != ARCHIVES[target]:
        raise ValueError("Speech library checksum mismatch")
    return str(cache)


def notices():
    triple = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
    seen = set()
    text = [(ROOT / name).read_text("utf8") for name in (
        "installer/assistant-notices.txt", "portable/Apache-2.0.txt",
        "portable/ONNXRuntime-LICENSE.txt", "portable/ThirdPartyNotices.txt", "assistant/speech/NOTICE.md")]
    for folder in (ASSIST, ASSIST / "speech"):
        data = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version",
                                                  "1", "--filter-platform", triple], cwd=folder))
        for dep in data["packages"]:
            if not dep["source"] or dep["id"] in seen:
                continue
            seen.add(dep["id"])
            location = Path(dep["manifest_path"]).parent
            docs = sorted(f for f in location.iterdir() if f.is_file() and f.name.upper().startswith(
                ("LICENSE", "NOTICE", "COPYING", "COPYRIGHT", "LICENCE")))
            name = dep["name"]
            text.append(f"{name} {dep['version']}  {dep['license']}  {dep['repository'] or ''}")
            if name == "qrcodegen":
                text.append((location / "src/lib.rs").read_text("utf8").split("*/", 1)[0] + "*/")
            elif docs:
                text.extend(f.read_text("utf8") for f in docs)
            elif not name.startswith(("dasp_sample", "dlopen2", "webview2-com", "objc2",
                                      "dispatch2", "block2", "wasmi", "wasmparser")):
                raise ValueError(f"Missing license for {name}")
    (OUT / "AssistantNotices.txt").write_text("\n\n".join(text), encoding="utf8")


def build():
    OUT.mkdir(exist_ok=True, parents=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SNAPLING_")}
    env["SHERPA_ONNX_ARCHIVE_DIR"] = libraries()
    env.pop("SHERPA_ONNX_LIB_DIR", None)

    def compile_bin(project, name, dest):
        local = env.copy()
        if project == ASSIST / "speech":
            if os.name == "nt":
                local["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(filter(None, [
                    local.get("CARGO_ENCODED_RUSTFLAGS"), "-C", "target-feature=+crt-static"]))
            subprocess.run(["cargo", "test", "--locked", "--release"], cwd=project, check=True, env=local)
        subprocess.run(["cargo", "build", "--release", "--locked", "--bin", name],
                       cwd=project, check=True, env=local)
        path = OUT / (dest + SUFFIX)
        shutil.copy2(project / "target/release" / (name + SUFFIX), path)
        if sys.platform == "darwin":
            subprocess.run(["codesign", "--force", "--sign", "-", path], check=True)
        if path.stat().st_size > 64 * 1024**2:
            raise ValueError("Companion too large")
        return digest(path)

    env["SNAPLING_LISTEN_SHA256"] = compile_bin(ASSIST / "speech", "snapling-listen", "snapling-listen")
    env["SNAPLING_SHEETS_SHA256"] = compile_bin(ASSIST, "snapling-assistant", "snapling-sheets")
    env["SNAPLING_ASSISTANT_SHA256"] = compile_bin(ASSIST, "snapling-hub", "snapling-hub")
    subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "snapling"],
                   env=env, cwd=ROOT, check=True)
    notices()
    verify(OUT, ROOT / ("target/release/snapling" + SUFFIX))


def verify(folder, launcher=None):
    launcher = launcher or folder / ("snapling" + SUFFIX)
    hub, sheets, speech = (folder / (name + SUFFIX) for name in BINARIES)
    for parent, child in ((launcher, hub), (hub, sheets), (hub, speech), (sheets, speech)):
        if digest(child).encode() not in parent.read_bytes():
            raise ValueError(f"{parent.name} does not pin {child.name}")
    reply = subprocess.run([hub, "--return-tool", "--draft-stdin", "--submit-draft"],
                           input=b"capture", stdout=subprocess.PIPE, timeout=25, check=True)
    if reply.stdout != b"capture":
        raise ValueError("Failed to dispatch capture")


if __name__ == "__main__":
    if len(sys.argv) == 2:
        verify(Path(sys.argv[1]))
    else:
        build()
