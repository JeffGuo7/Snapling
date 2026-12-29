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
    for lang in ("zh-CN", "en-US", "ja-JP", "ko-KR"):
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
