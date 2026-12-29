"""Exercise the native web view and JSON bridge without credentials or a network."""
import json
from pathlib import Path
import queue
import subprocess
import sys
import threading
import time

root = Path(__file__).resolve().parents[1]
source = root / "src/platform/unix"
if sys.platform == "darwin":
    command = [root / "target/release/snapling", "--internal-view"]
elif sys.platform == "linux":
    command = ["/usr/bin/python3", "-I", source / "gtk.py"]
else:
    raise RuntimeError("Run on a Mac or Linux desktop")

html = (source / "desktop.html").read_text("utf8")
app = (source / "desktop.js").read_text("utf8")
probe = """
// A CI desktop can occlude the WebView and suspend animation frames.
// Observe the actual insertion of a tool and read its final label.
const toolObserver=new MutationObserver(()=>{
    const tile=document.querySelector(".tile");
    if(!tile)return;
    toolObserver.disconnect();
    send("probe",{name:tile.textContent,lang:document.documentElement.lang});
});
toolObserver.observe(document.body,{childList:true,subtree:true});
"""
labels = (source / "unix-labels.txt").read_text("utf8").splitlines()
table = [line.split("\t") for line in (root / "locales/ui.tsv").read_text("utf8").splitlines()
         if line and not line.startswith("#")]
for col, lang in enumerate(["zh-CN", "en-US", "ja-JP", "ko-KR"]):
    dictionary = {r[0]: r[col] for r in table if r[0] in labels}
    assert set(dictionary) == set(labels)
    title = dictionary["翻译"] + " <img src=x>"
    state = dict(lang=lang, font=18, dict=dictionary, list=False, order=[], store=[],
                 items=[dict(id="translate", name=title, mode="translate")])
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        events = queue.Queue()

        def read(pipe, events):
            for line in pipe:
                events.put(line)
            events.put(None)

        threading.Thread(target=read, args=(proc.stdout, events), daemon=True).start()

        def write(obj):
            print(json.dumps(obj), file=proc.stdin, flush=True)

        try:
            started = time.monotonic()
            write([html.replace("/*APP*/", app + probe)])
            for step in ("ready", "search", "probe"):
                try:
                    raw = events.get(timeout=90 if step == "ready" else 30)
                except queue.Empty as error:
                    raise TimeoutError(f"{lang}: waiting for {step}, exit={proc.poll()}") from error
                assert raw, (step, proc.poll())
                msg = json.loads(raw)
                assert msg["action"] == step, msg
                print(lang, step, f"{time.monotonic() - started:.2f}s", flush=True)
                if step == "probe":
                    assert msg["name"] == title and msg["lang"] == lang
                    break
                response = dict(state=state, icons={}) if step == "ready" else dict(ids=["translate"])
                write(dict(seq=msg["seq"], **response))
            proc.stdin.close()
            assert proc.wait(timeout=10) == 0
            print("Native desktop bridge", lang, "OK")
        finally:
            if proc.poll() is None:
                proc.kill()
