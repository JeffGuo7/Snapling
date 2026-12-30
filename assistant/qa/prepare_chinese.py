"""Reproduce the optional local Chinese CPU graph, never download weights.

Build-machine only. Usage: python qa/prepare_chinese.py SOURCE NEW_DIRECTORY
Use a trusted copy of the unmodified sherpa-onnx Paraformer Small 2024-03-09.
The installed preview never imports Python or performs this conversion.
"""

import hashlib
import platform
import shutil
import sys
import tempfile
from pathlib import Path

UPSTREAM = "3ef6c19369b912f7caf3cef8e545c5ccd1a33d9d7ec792a46668dc41c4b229ec"
VOCAB = "4b2d964e18b9cf139b473003b6698fb2ed9a2a5ec55b93daa677b28f578897aa"
LOCAL_CPU = "e46692e1b5d27cda58a6fb690854a610625bd6f61e3bc9204b7dccf3a2bad29b"


def check(path, digest):
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != digest:
            raise ValueError(f"Unrecognized {path.name}. Keep the portable model.")


def prepare(source, target):
    if sys.platform != "win32" or platform.machine().lower() not in ("amd64", "x86_64"):
        raise SystemExit("This optional graph was tested on Windows x64 CPU only.")
    if target.exists():
        raise FileExistsError(target)
    model = source / "model.int8.onnx"
    tokens = source / "tokens.txt"
    check(tokens, VOCAB)
    check(model, UPSTREAM)
    import onnxruntime as ort

    if ort.__version__ != "1.28.0":
        raise SystemExit("Use onnxruntime==1.28.0 to reproduce the pinned graph.")
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        folder = Path(temp) / "paraformer"
        folder.mkdir()
        optimized = folder / "model.cpu.int8.onnx"
        opts = ort.SessionOptions()
        opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_EXTENDED
        opts.intra_op_num_threads = opts.inter_op_num_threads = 1
        opts.optimized_model_filepath = str(optimized)
        ort.InferenceSession(
            str(model), sess_options=opts, providers=["CPUExecutionProvider"]
        )
        check(optimized, LOCAL_CPU)
        shutil.copyfile(tokens, folder / tokens.name)
        check(folder / tokens.name, VOCAB)
        shutil.copyfile(
            Path(__file__).resolve().parents[1] / "speech" / "NOTICE.md",
            folder / "NOTICE.md",
        )
        folder.rename(target)
    print(LOCAL_CPU, target, flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    prepare(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).absolute())
