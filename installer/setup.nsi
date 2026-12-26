Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!define VERSION "0.8.0"
!define PRODUCT "轻划 Snapling"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling"
!define SITE "https://github.com/JeffGuo7/Snapling"

Name "${PRODUCT}"
OutFile "..\dist\Snapling-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Snapling"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 8
CRCCheck on
ShowInstDetails nevershow
ShowUninstDetails nevershow
BrandingText "Snapling  ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=2052 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "FileDescription" "轻划 · 智能翻译与截图安装程序"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Snapling"

!define MUI_ICON "..\assets\snapling.ico"
!define MUI_UNICON "..\assets\snapling.ico"
!define MUI_WELCOMEPAGE_TITLE "安装轻划"
!define MUI_WELCOMEPAGE_TEXT "划词翻译，随手截图。$\r$\n$\r$\n翻译通过内置 Pi 连接在线模型。请自行配置服务商和密钥。翻译原文将发送给所选服务，可能产生费用。截图和本机文字识别无需联网。$\r$\n$\r$\n升级保留旧版模型文件，本版不再加载它们。原先使用本地翻译的用户需在模型设置中重新选择服务。$\r$\n$\r$\n程序将安装到当前用户目录，并创建桌面和开始菜单快捷方式。更新时会先退出正在运行的轻划。"
!define MUI_WELCOMEPAGE_BGCOLOR "FFFFFF"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW welcome
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "轻划已安装"
!define MUI_FINISHPAGE_TEXT "按 Alt + Q，点「模型设置」选择在线服务和模型，填入密钥并保存。$\r$\n$\r$\n选中文字，按鼠标中键查看译文。$\r$\n按 Ctrl + Alt + S 框选，按 T 翻译截图。$\r$\n只需识别文字时，搜「提取文字」在本机处理。$\r$\n$\r$\n点工具搜索右下角的「退出」即可退出轻划。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\snapling.exe"
!define MUI_FINISHPAGE_RUN_TEXT "立即启动轻划"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Function welcome
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:安装"
FunctionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "请在 64 位 Windows 上安装轻划。" /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Snapling"
FunctionEnd

!macro CloseApp
  FindWindow $0 "Snapling.Light.1" "轻划"
  ${If} $0 != 0
    System::Call 'user32::PostMessageW(p r0, i 0x8006, p 0, p 0)'
    StrCpy $1 60
    ${Do}
      Sleep 100
      FindWindow $0 "Snapling.Light.1" "轻划"
      ${If} $0 == 0
        Sleep 400
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 - 1
    ${LoopUntil} $1 == 0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONSTOP "请从系统托盘退出轻划，然后重试。" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
!macroend

Section "轻划"
  !insertmacro CloseApp
  SetOverwrite on
  !include "..\target\installer-files.nsh"
  SetOutPath "$INSTDIR"
  Delete "$INSTDIR\snapling-03.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  ; Keep an existing per-user default. Each import asks for confirmation.
  ReadRegStr $1 HKCU "Software\Classes\.snapling" ""
  ${If} $1 == ""
    WriteRegStr HKCU "Software\Classes\.snapling" "" "Snapling.Plugin"
  ${EndIf}
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin" "" "轻划插件"
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin\DefaultIcon" "" '"$INSTDIR\snapling.exe",0'
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin\shell\open\command" "" '"$INSTDIR\snapling.exe" --install-plugin "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  CreateShortcut "$DESKTOP\轻划.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-swift.ico" 0 SW_SHOWNORMAL "" "Alt + Q 打开轻划，划词后按滚轮翻译，Ctrl + Alt + S 截图"
  CreateShortcut "$SMPROGRAMS\轻划.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-swift.ico" 0 SW_SHOWNORMAL "" "智能翻译与截图"
  ReadRegStr $1 HKCU "${KEY}" "DisplayVersion"
  StrCpy $0 $1 4
  ${If} $0 == "0.3."
    ; Preserve files on upgrade and remember their ownership for uninstall.
    WriteRegDWORD HKCU "${KEY}" "LegacyBundled" 1
  ${EndIf}
  WriteRegStr HKCU "${KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\snapling.exe,0"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "CoreKB" ${APP_KB}
  ReadRegDWORD $0 HKCU "${KEY}" "OfflineKB"
  IntOp $0 $0 + ${APP_KB}
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  !insertmacro CloseApp
  Delete "$DESKTOP\轻划.lnk"
  Delete "$SMPROGRAMS\轻划.lnk"
  !include "..\target\uninstaller-files.nsh"
  !include "uninstall-legacy.nsh"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Snapling"
  ReadRegStr $1 HKCU "Software\Classes\.snapling" ""
  ${If} $1 == "Snapling.Plugin"
    DeleteRegValue HKCU "Software\Classes\.snapling" ""
    DeleteRegKey /ifempty HKCU "Software\Classes\.snapling"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\Snapling.Plugin"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; Keep the user's note and imported plugins on uninstall.
  Delete "$INSTDIR\plugins.lock"
  Delete "$INSTDIR\provider.json"
  Delete "$INSTDIR\shortcuts.json"
  Delete "$INSTDIR\shortcuts.json.tmp"
  !include "..\target\credential-cleanup.nsh"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
