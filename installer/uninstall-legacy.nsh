; Only the uninstaller reaches this list. 0.3.x bundled the models, and
; from 0.4.x the optional installer recorded its own OfflineKB marker.
; Never remove an unmarked tree, use wildcards or recursively remove folders.
!macro RemoveLegacyPair pair
  Delete "$INSTDIR\models\${pair}\config.json"
  Delete "$INSTDIR\models\${pair}\README.md"
  Delete "$INSTDIR\models\${pair}\source.spm"
  Delete "$INSTDIR\models\${pair}\vocab.json"
  Delete "$INSTDIR\models\${pair}\encoder_model_quantized.onnx"
  Delete "$INSTDIR\models\${pair}\decoder_model_merged_quantized.onnx"
  ${If} $0 > 0
    Delete "$INSTDIR\models\${pair}\shared.bin"
  ${EndIf}
  RMDir "$INSTDIR\models\${pair}"
!macroend

ReadRegDWORD $0 HKCU "${KEY}" "OfflineKB"
ReadRegDWORD $1 HKCU "${KEY}" "LegacyBundled"
${If} $0 > 0
${OrIf} $1 == 1
  !insertmacro RemoveLegacyPair en-zh
  !insertmacro RemoveLegacyPair zh-en
  Delete "$INSTDIR\models\words.bin"
  RMDir "$INSTDIR\models"
  Delete "$INSTDIR\onnxruntime.dll"
  Delete "$INSTDIR\onnxruntime_providers_shared.dll"
  Delete "$INSTDIR\msvcp140.dll"
  Delete "$INSTDIR\msvcp140_1.dll"
  Delete "$INSTDIR\vcruntime140.dll"
  Delete "$INSTDIR\vcruntime140_1.dll"
  Delete "$INSTDIR\Apache-2.0.txt"
  Delete "$INSTDIR\CC-BY-4.0.txt"
  Delete "$INSTDIR\ONNXRuntime-LICENSE.txt"
  Delete "$INSTDIR\ThirdPartyNotices.txt"
  Delete "$INSTDIR\ECDICT-LICENSE.txt"
${EndIf}
