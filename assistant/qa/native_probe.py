"""CI smoke with each platform's own WebView. Uses only Python stdlib."""

import os
import subprocess
from pathlib import Path


def run():
    root = Path(__file__).resolve().parents[1]
    exe = (
        root
        / "target/debug"
        / ("snapling-assistant.exe" if os.name == "nt" else "snapling-assistant")
    )
    env = {**os.environ, "SNAPLING_QA_PROBE": "1", "SNAPLING_QA_OFFSCREEN": "1"}
    if os.name == "nt":
        # The Windows client can launch and complete the local workflow
        # without finding a scripting runtime in the environment.
        env["PATH"] = ""
    hub = exe.with_name("snapling-hub" + exe.suffix)
    # Get a tool ID only. Nothing opens a capture overlay on this runner.
    reply = subprocess.run(
        [str(hub), "--return-tool", "--draft-stdin", "--submit-draft"],
        cwd=exe.parent,
        env=env,
        timeout=20,
        stdout=subprocess.PIPE,
        check=True,
        input="帮我打开截图".encode(),
    )
    assert reply.stdout == b"capture", reply.stdout
    for lang in ("zh-CN", "en-US", "ja-JP", "ko-KR"):
        checked = subprocess.run(
            [str(hub), "--lang", lang, "--draft-stdin", "--submit-draft"],
            cwd=exe.parent,
            env={**env, "SNAPLING_QA_HUB": "1"},
            timeout=25,
            check=False,
            input=b"(128+32)*0.85",
        )
        if checked.returncode != 73:
            raise RuntimeError(f"{lang}: agent probe failed, exit {checked.returncode}")
        print(
            f"{lang}: launcher draft, result reuse and tool dispatch passed", flush=True
        )
        result = subprocess.run(
            [str(exe), "--demo", "--lang", lang],
            cwd=exe.parent,
            env=env,
            timeout=35,
            check=False,
            stdin=subprocess.DEVNULL,
        )
        if result.returncode != 73:
            raise RuntimeError(f"{lang}: native probe failed, exit {result.returncode}")
        print(
            f"{lang}: native WebView typed task, clarification, edit, cross-sheet review, approval and undo passed",
            flush=True,
        )


if __name__ == "__main__":
    run()
