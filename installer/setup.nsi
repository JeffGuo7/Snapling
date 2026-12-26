Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!define VERSION "0.9.0"
!define PRODUCT "轻划 Snapling"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling"
!define SITE "https://github.com/JeffGuo7/Snapling"

Name "$(SnaplingName)"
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
!define MUI_WELCOMEPAGE_TITLE "$(IntroTitle)"
!define MUI_WELCOMEPAGE_TEXT "$(IntroText)"
!define MUI_WELCOMEPAGE_BGCOLOR "FFFFFF"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW welcome
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(ReadyTitle)"
!define MUI_FINISHPAGE_TEXT "$(ReadyText)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\snapling.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(LaunchNow)"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "Korean"
!include "languages.nsh"

Function welcome
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:$(^InstallBtn)"
FunctionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(Only64)" /SD IDOK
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
      MessageBox MB_OK|MB_ICONSTOP "$(ExitFirst)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
!macroend

Section "Snapling"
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
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin" "" "$(PluginFile)"
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin\DefaultIcon" "" '"$INSTDIR\snapling.exe",0'
  WriteRegStr HKCU "Software\Classes\Snapling.Plugin\shell\open\command" "" '"$INSTDIR\snapling.exe" --install-plugin "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; Keep the existing shortcut name across upgrades, including legacy installs.
  ReadRegStr $1 HKCU "${KEY}" "DisplayVersion"
  ReadRegStr $3 HKCU "${KEY}" "ShortcutName"
  ${If} $3 != "Snapling"
  ${AndIf} $3 != "轻划"
    StrCpy $3 "$(ShortcutName)"
    ${If} $1 != ""
      StrCpy $3 "轻划"
    ${EndIf}
  ${EndIf}
  CreateShortcut "$DESKTOP\$3.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-swift.ico" 0 SW_SHOWNORMAL "" "$(ShortcutTip)"
  CreateShortcut "$SMPROGRAMS\$3.lnk" "$INSTDIR\snapling.exe" "" "$INSTDIR\snapling-swift.ico" 0 SW_SHOWNORMAL "" "$(ShortcutTip)"
  WriteRegStr HKCU "${KEY}" "ShortcutName" "$3"
  StrCpy $0 $1 4
  ${If} $0 == "0.3."
    ; Preserve files on upgrade and remember their ownership for uninstall.
    WriteRegDWORD HKCU "${KEY}" "LegacyBundled" 1
  ${EndIf}
  WriteRegStr HKCU "${KEY}" "DisplayName" "$(SnaplingName)"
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
  ReadRegStr $3 HKCU "${KEY}" "ShortcutName"
  ${If} $3 != "Snapling"
    StrCpy $3 "轻划"
  ${EndIf}
  Delete "$DESKTOP\$3.lnk"
  Delete "$SMPROGRAMS\$3.lnk"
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
  Delete "$INSTDIR\preferences.json"
  Delete "$INSTDIR\shortcuts.json"
  Delete "$INSTDIR\shortcuts.json.tmp"
  !include "..\target\credential-cleanup.nsh"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
