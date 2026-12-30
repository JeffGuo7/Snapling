# Speech recognition in the local preview

**Paraformer Small Chinese** · The local Windows development preview uses the INT8 model `sherpa-onnx-paraformer-zh-small-2024-03-09`. [Upstream model](https://www.modelscope.cn/models/crazyant/speech_paraformer_asr_nat-zh-cn-16k-common-vocab8358-onnx/summary) by crazyant, [ONNX files and tokenizer](https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-zh-small-2024-03-09/tree/63ddc3cd0f2810b68289a7b3876e62ef5d53d6df) from the [sherpa-onnx ASR models](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models). The optional local CPU graph is prepared with ONNX Runtime 1.28.0 extended graph optimizations. Its weights and vocabulary are not covered by Snapling's MIT license. We could not verify a specific redistribution grant for this checkpoint. Keep it out of public bundles and mirrors pending confirmation.

**SenseVoiceSmall (FunAudioLLM, Alibaba Group)** · Copyright © 2023 Alibaba Group. All rights reserved.

The preview can reuse [SenseVoiceSmall](https://github.com/FunAudioLLM/SenseVoice) for Chinese input. It was converted to ONNX by [k2-fsa / sherpa-onnx](https://k2-fsa.github.io/sherpa/onnx/sense-voice/pretrained.html). Model name **sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17**. The model weights remain subject to the [FunASR model license](https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE). Preserve attribution, author and model name with the files.

The model and native dependencies are separate from the Snapling source license. This source tree contains no weights. The recognizer reads mono audio through a private pipe and exits after each utterance. No microphone data is sent to the model provider. An explicit online planning request may include the edited transcript.

[Native speech runtime](https://github.com/k2-fsa/sherpa-onnx) · [ONNX Runtime](https://github.com/microsoft/onnxruntime)
