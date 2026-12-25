Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!define VERSION "0.3.0"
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
VIProductVersion "0.3.0.0"
VIAddVersionKey /LANG=2052 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "FileDescription" "轻划 · 离线翻译与截图安装程序"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Snapling"

!define MUI_ICON "..\assets\snapling.ico"
!define MUI_UNICON "..\assets\snapling.ico"
!define MUI_WELCOMEPAGE_TITLE "安装轻划"
!define MUI_WELCOMEPAGE_TEXT "划词翻译，随手截图。$\r$\n$\r$\n本次安装包含离线中英模型和英汉词典，安装后无需联网或登录。$\r$\n$\r$\n程序将安装到当前用户目录，并创建桌面和开始菜单快捷方式。更新时会先退出正在运行的轻划。"
!define MUI_WELCOMEPAGE_BGCOLOR "FFFFFF"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW welcome
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "轻划已安装"
!define MUI_FINISHPAGE_TEXT "开始使用后，按 Alt + Q 呼出输入栏。$\r$\n$\r$\n选中文字，按鼠标中键查看译文。$\r$\n按 Ctrl + Alt + S 框选截图。$\r$\n$\r$\n右键点击托盘里的飞燕图标可退出。"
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
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\轻划.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-03.ico" 0 SW_SHOWNORMAL "" "Alt + Q 打开轻划，划词后按滚轮翻译，Ctrl + Alt + S 截图"
  CreateShortcut "$SMPROGRAMS\轻划.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-03.ico" 0 SW_SHOWNORMAL "" "离线翻译与截图"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\snapling.exe,0"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" ${APP_KB}
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  !insertmacro CloseApp
  Delete "$DESKTOP\轻划.lnk"
  Delete "$SMPROGRAMS\轻划.lnk"
  !include "..\target\uninstaller-files.nsh"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
