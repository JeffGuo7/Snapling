"""Share identical OPUS embeddings without changing inference or quantization."""
from pathlib import Path

import onnx
from onnx.external_data_helper import set_external_data

ROOT = Path(__file__).resolve().parents[1]
FILES = ("encoder_model_quantized.onnx", "decoder_model_merged_quantized.onnx")


def compact(pair):
    src = ROOT / "portable" / "models" / pair
    dst = ROOT / "target" / "compact-models" / pair
    dst.mkdir(parents=True, exist_ok=True)
    shared = None
    for name in FILES:
        model = onnx.load(src / name)
        # Require exactly one 65001 x 512 UINT8 table on each side.
        table, = (t for t in model.graph.initializer
                  if list(t.dims) == [65001, 512] and t.data_type == onnx.TensorProto.UINT8)
        if len(table.raw_data) != 65001 * 512:
            raise ValueError(f"{pair}/{name}: unexpected embedding size")
        if shared is None:
            shared = table.raw_data
            (dst / "shared.bin").write_bytes(shared)
        elif shared != table.raw_data:
            raise ValueError(f"{pair}: different embeddings, cannot share")
        set_external_data(table, location="shared.bin", offset=0, length=len(shared))
        table.ClearField("raw_data")
        (dst / name).write_bytes(model.SerializeToString())
        # Reload from disk so that offset, path and data are verified too.
        restored = onnx.load(dst / name)
        # The ONNX loader sets the default field explicitly on external data.
        for tensor in restored.graph.initializer:
            if tensor.name == table.name and tensor.data_location == onnx.TensorProto.DEFAULT:
                tensor.ClearField("data_location")
        if restored != onnx.load(src / name):
            raise ValueError(f"{pair}/{name}: model changed after round trip")
    print(pair, "verified identical models, shared bytes:", len(shared))


if __name__ == "__main__":
    for direction in ("en-zh", "zh-en"):
        compact(direction)
