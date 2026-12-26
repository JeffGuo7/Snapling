Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
Name "轻划 · 离线中英翻译组件"
OutFile "..\dist\Snapling-Offline-x64.exe"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 8
InstallDir "$LOCALAPPDATA\Programs\Snapling"
VIProductVersion "0.5.0.0"
VIAddVersionKey /LANG=2052 "ProductName" "轻划 Snapling"
VIAddVersionKey /LANG=2052 "ProductVersion" "0.5.0"
VIAddVersionKey /LANG=2052 "FileVersion" "0.5.0"
VIAddVersionKey /LANG=2052 "FileDescription" "轻划 · 离线中英翻译组件"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Snapling"
!define MUI_ICON "..\assets\snapling.ico"
!define MUI_WELCOMEPAGE_TITLE "添加离线中英翻译"
!define MUI_WELCOMEPAGE_TEXT "此组件需要先安装轻划 0.4.0 或更新版本。$\r$\n$\r$\n包含中英双向模型、英汉词典和本地推理运行库，约需 196 MiB。$\r$\n$\r$\n请先退出轻划。安装后，在轻划的「模型设置」中选择「本地离线」。组件会随轻划一起卸载。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TEXT "打开轻划，点「模型设置」，选择「本地离线」并保存。"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "SimpChinese"
Section
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Snapling"
  IfFileExists "$INSTDIR\snapling.exe" 0 missing
  IfFileExists "$INSTDIR\kernel\pi.cjs" ready missing
  missing:
    MessageBox MB_OK "请先安装轻划主程序 0.4.0 或更新版本。" /SD IDOK
    Abort
  ready:
  FindWindow $0 "Snapling.Light.1" "轻划"
  ${If} $0 != 0
    MessageBox MB_OK "请先在工具搜索中点击「退出」，然后重新安装组件。" /SD IDOK
    Abort
  ${EndIf}
  SetOverwrite on
  !include "..\target\offline-files.nsh"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling" "OfflineKB" ${APP_KB}
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling" "CoreKB"
  IntOp $0 $0 + ${APP_KB}
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling" "EstimatedSize" $0
SectionEnd
