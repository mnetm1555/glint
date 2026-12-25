; The Windows installer. windows.sh runs it and passes VERSION, EXE and OUT.
; It asks for administrator rights if the account has them, and then offers to install for everyone, into
; Program Files. Without them it installs for one person.
Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
!define DATA "Software\Microsoft\Windows\CurrentVersion\Uninstall\Glint"
!define MULTIUSER_EXECUTIONLEVEL Highest
!define MULTIUSER_MUI
!define MULTIUSER_INSTALLMODE_COMMANDLINE
!define MULTIUSER_USE_PROGRAMFILES64
!define MULTIUSER_INSTALLMODE_INSTDIR "Glint"
!define MULTIUSER_INSTALLMODE_INSTDIR_REGISTRY_KEY "${DATA}"
!define MULTIUSER_INSTALLMODE_INSTDIR_REGISTRY_VALUENAME "InstallLocation"
!define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${DATA}"
!define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "InstallLocation"
!include MultiUser.nsh
!include MUI2.nsh
!include x64.nsh

Name "Glint"
OutFile "${OUT}"
BrandingText "Glint ${VERSION}. Not an official Minecraft product."
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Glint"
VIAddVersionKey "FileDescription" "Glint setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION OpenGlint
!define MUI_FINISHPAGE_RUN_TEXT "Open Glint"
!insertmacro MULTIUSER_PAGE_INSTALLMODE
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Windows can't replace or delete a program that is running.
!macro WaitUntilClosed
  ${Do}
    ClearErrors
    ${IfNot} ${FileExists} "$INSTDIR\Glint.exe"
      ${ExitDo}
    ${EndIf}
    FileOpen $0 "$INSTDIR\Glint.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Glint is open. Close it, then press Retry." /SD IDCANCEL IDRETRY +2
    Abort
  ${Loop}
!macroend

; Through the desktop, so that Glint doesn't get the installer's administrator rights.
Function OpenGlint
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\Glint.exe"'
FunctionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Glint needs 64-bit Windows 10 or 11."
    Abort
  ${EndIf}
  SetRegView 64
  !insertmacro MULTIUSER_INIT
FunctionEnd
Function un.onInit
  SetRegView 64
  !insertmacro MULTIUSER_UNINIT
FunctionEnd

Section "Glint" Main
  SectionIn RO
  !insertmacro WaitUntilClosed
  ; A copy for one person would be left over next to the one for everyone.
  ${If} $MultiUser.InstallMode == "AllUsers"
    ReadRegStr $1 HKCU "${DATA}" "InstallLocation"
    ${If} $1 != ""
    ${AndIf} $1 != $INSTDIR
    ${AndIf} ${FileExists} "$1\Uninstall.exe"
      ExecWait '"$1\Uninstall.exe" /CurrentUser /S _?=$1'
      Delete "$1\Uninstall.exe"
      RMDir "$1"
    ${EndIf}
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "/oname=Glint.exe" "${EXE}"
  File "/oname=Licenses.txt" "${LICENSES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Glint.lnk" "$INSTDIR\Glint.exe"
  WriteRegStr ShCtx "${DATA}" "DisplayName" "Glint"
  WriteRegStr ShCtx "${DATA}" "DisplayVersion" "${VERSION}"
  WriteRegStr ShCtx "${DATA}" "DisplayIcon" "$INSTDIR\Glint.exe"
  WriteRegStr ShCtx "${DATA}" "Publisher" "mnetm1555"
  WriteRegStr ShCtx "${DATA}" "URLInfoAbout" "https://github.com/mnetm1555/glint"
  WriteRegStr ShCtx "${DATA}" "InstallLocation" "$INSTDIR"
  WriteRegStr ShCtx "${DATA}" "UninstallString" '"$INSTDIR\Uninstall.exe" /$MultiUser.InstallMode'
  WriteRegStr ShCtx "${DATA}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /$MultiUser.InstallMode /S'
  WriteRegDWORD ShCtx "${DATA}" "NoModify" 1
  WriteRegDWORD ShCtx "${DATA}" "NoRepair" 1
  SectionGetSize ${Main} $0
  WriteRegDWORD ShCtx "${DATA}" "EstimatedSize" $0
SectionEnd

Section "Shortcut on the desktop"
  CreateShortcut "$DESKTOP\Glint.lnk" "$INSTDIR\Glint.exe"
SectionEnd

; Only takes away what the installer put there. Worlds and settings stay.
Section "Uninstall"
  !insertmacro WaitUntilClosed
  Delete "$INSTDIR\Glint.exe"
  Delete "$INSTDIR\Licenses.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Glint.lnk"
  Delete "$DESKTOP\Glint.lnk"
  DeleteRegKey ShCtx "${DATA}"
  MessageBox MB_OK|MB_ICONINFORMATION "Glint is gone. Your worlds, mods and settings are still in %APPDATA%\Glint, or in the folder you chose under Game files. Delete that too if you don't want them." /SD IDOK
SectionEnd
