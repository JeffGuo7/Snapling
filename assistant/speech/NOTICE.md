# Speech recognition in the local preview

**SenseVoiceSmall (FunAudioLLM, Alibaba Group)** · Copyright © 2023 Alibaba Group. All rights reserved.

The local developer preview uses [SenseVoiceSmall](https://github.com/FunAudioLLM/SenseVoice), converted to ONNX by [k2-fsa / sherpa-onnx](https://k2-fsa.github.io/sherpa/onnx/sense-voice/pretrained.html). Model name **sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17**. The model weights remain subject to the [FunASR model license](https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE). Preserve attribution, author and model name with the files.

The model and native dependencies are separate from the Snapling source license. This source tree contains no weights. The recognizer reads mono audio through a private pipe and exits after each utterance. No microphone data is sent to the model provider. An explicit online planning request may include the edited transcript.

[Native speech runtime](https://github.com/k2-fsa/sherpa-onnx) · [ONNX Runtime](https://github.com/microsoft/onnxruntime)
