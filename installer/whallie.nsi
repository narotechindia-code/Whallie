; Whallie — NaroTech Studio NSIS Installer Script
; Built with NSIS 3.10 from X:\NaroLibSpace\NSIS\nsis-3.10\makensis.exe

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APP_NAME "Whallie"
!define APP_PUBLISHER "NaroTech Studio"
!define APP_VERSION "26.12.30E"
!define APP_EXE "Whallie.exe"
!define APP_REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist\Setup\Whallie-Setup-x64.exe"
InstallDir "$PROGRAMFILES64\NaroTech Studio\Whallie"
InstallDirRegKey HKLM "Software\NaroTech Studio\Whallie" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
Unicode true

!define MUI_ICON "..\assets\brand\whallie.ico"
!define MUI_UNICON "..\assets\brand\whallie.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchWhallieAsUser
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"

Function LaunchWhallieAsUser
    ; Launch via explorer.exe so Whallie runs at normal user integrity (fixes Windows UIPI blocking drag-and-drop!)
    ExecShell "" "$WINDIR\explorer.exe" '"$INSTDIR\${APP_EXE}"'
FunctionEnd

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\docs\THIRD_PARTY_LICENSES.md"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Whallie (Required)" SecMain
    SectionIn RO
    ; Close any running instance cleanly so in-app updates can overwrite binaries
    nsExec::Exec 'taskkill /F /IM ${APP_EXE}'
    Sleep 500
    SetOutPath "$INSTDIR"

    File /r /x "portable.flag" /x "data" /x "*.pdb" "..\dist\Portable\*.*"

    SetOutPath "$INSTDIR\Documentation"
    File "..\docs\USER_GUIDE.md"
    File "..\docs\KEYBOARD_SHORTCUTS.md"
    File "..\docs\SUPPORTED_FORMATS.md"
    File "..\docs\THIRD_PARTY_LICENSES.md"

    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"

    ; Start Menu shortcuts
    CreateDirectory "$SMPROGRAMS\${APP_NAME}"
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"

    ; Registry metadata
    WriteRegStr HKLM "Software\NaroTech Studio\Whallie" "InstallDir" "$INSTDIR"
    WriteRegStr HKLM "${APP_REGKEY}" "DisplayName" "${APP_NAME} — Music & Video Player"
    WriteRegStr HKLM "${APP_REGKEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKLM "${APP_REGKEY}" "Publisher" "${APP_PUBLISHER}"
    WriteRegStr HKLM "${APP_REGKEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
    WriteRegStr HKLM "${APP_REGKEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "${APP_REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKLM "${APP_REGKEY}" "NoModify" 1
    WriteRegDWORD HKLM "${APP_REGKEY}" "NoRepair" 1

    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    IntFmt $0 "0x%08X" $0
    WriteRegDWORD HKLM "${APP_REGKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Desktop Shortcut" SecDesktop
    CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

Section "Uninstall"
    Delete "$DESKTOP\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
    RMDir "$SMPROGRAMS\${APP_NAME}"

    RMDir /r "$INSTDIR\Documentation"
    RMDir /r "$INSTDIR"

    DeleteRegKey HKLM "${APP_REGKEY}"
    DeleteRegKey HKLM "Software\NaroTech Studio\Whallie"
SectionEnd
