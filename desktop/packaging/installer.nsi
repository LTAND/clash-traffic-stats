; Clash Traffic Stats - Bilingual Per-User NSIS Installer (Modeled after SnapShake)
Unicode true

!define APP_NAME "Clash Traffic Stats"
!define APP_EXE "ClashTrafficStats.exe"
!define APP_VERSION "0.6.0"
!define APP_PUBLISHER "Clash Traffic Stats"
!define APP_ID "ClashTrafficStats"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
!define AUTOSTART_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

!ifndef SOURCE_EXE
  !define SOURCE_EXE "..\target\release\clash-traffic-stats-desktop.exe"
!endif
!ifndef OUTPUT_FILE
  !define OUTPUT_FILE "..\..\dist-artifacts\ClashTrafficStats-v${APP_VERSION}-windows-x64-setup.exe"
!endif

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_ID}"
InstallDirRegKey HKCU "${UNINSTALL_REG_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!include "MUI2.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"

; Language selection & pages
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${UNINSTALL_REG_KEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(LAUNCH_APP_TEXT)"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Bilingual installer languages
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString LAUNCH_APP_TEXT ${LANG_SIMPCHINESE} "立即启动 ${APP_NAME}"
LangString LAUNCH_APP_TEXT ${LANG_ENGLISH} "Launch ${APP_NAME} now"
LangString DESKTOP_SHORTCUT_TEXT ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString DESKTOP_SHORTCUT_TEXT ${LANG_ENGLISH} "Create Desktop Shortcut"
LangString UNINSTALL_TEXT ${LANG_SIMPCHINESE} "卸载 ${APP_NAME}"
LangString UNINSTALL_TEXT ${LANG_ENGLISH} "Uninstall ${APP_NAME}"
LangString CLOSING_OLD_TEXT ${LANG_SIMPCHINESE} "正在优雅退出旧版本..."
LangString CLOSING_OLD_TEXT ${LANG_ENGLISH} "Stopping existing instance gracefully..."

Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "Main" SecMain
  SectionIn RO

  ; Gracefully close any running instance before replacing binary (preserves SQLite WAL integrity)
  IfFileExists "$INSTDIR\${APP_EXE}" 0 +4
    DetailPrint "$(CLOSING_OLD_TEXT)"
    nsExec::Exec '"$INSTDIR\${APP_EXE}" --quit'
    Sleep 1500

  SetOutPath "$INSTDIR"
  File "/oname=${APP_EXE}" "${SOURCE_EXE}"
  File "..\..\README.md"
  File "..\..\README_EN.md"
  File "..\..\CHANGELOG.md"

  ; Start Menu shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\$(UNINSTALL_TEXT).lnk" "$INSTDIR\uninstall.exe"

  ; Desktop shortcut
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"

  ; Write uninstaller & per-user Uninstall registry entry
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  IfFileExists "$INSTDIR\${APP_EXE}" 0 +3
    nsExec::Exec '"$INSTDIR\${APP_EXE}" --quit'
    Sleep 1500

  ; Remove autostart registration cleanly (including legacy key name)
  DeleteRegValue HKCU "${AUTOSTART_REG_KEY}" "${APP_ID}"
  DeleteRegValue HKCU "${AUTOSTART_REG_KEY}" "ClashTrafficStatsDesktop"

  ; Remove shortcuts
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\$(UNINSTALL_TEXT).lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; Remove installed binaries (user data in %LOCALAPPDATA%\ClashTrafficStats\traffic.db is preserved)
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README_EN.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_REG_KEY}"
SectionEnd
