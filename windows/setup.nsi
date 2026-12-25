; The Windows installer. windows.sh runs it and passes VERSION, EXE and OUT.
; It installs for one person, so it needs no administrator.
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true
!include MUI2.nsh
!include x64.nsh

!define DATA "Software\Microsoft\Windows\CurrentVersion\Uninstall\Glint"
Name "Glint"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Glint"
InstallDirRegKey HKCU "${DATA}" "InstallLocation"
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
!define MUI_FINISHPAGE_RUN "$INSTDIR\Glint.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Glint"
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

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Glint needs 64-bit Windows 10 or 11."
    Abort
  ${EndIf}
FunctionEnd

Section "Glint" Main
  SectionIn RO
  !insertmacro WaitUntilClosed
  SetOutPath "$INSTDIR"
  File "/oname=Glint.exe" "${EXE}"
  File "/oname=Licenses.txt" "${LICENSES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Glint.lnk" "$INSTDIR\Glint.exe"
  WriteRegStr HKCU "${DATA}" "DisplayName" "Glint"
  WriteRegStr HKCU "${DATA}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${DATA}" "DisplayIcon" "$INSTDIR\Glint.exe"
  WriteRegStr HKCU "${DATA}" "Publisher" "mnetm1555"
  WriteRegStr HKCU "${DATA}" "URLInfoAbout" "https://github.com/mnetm1555/glint"
  WriteRegStr HKCU "${DATA}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${DATA}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${DATA}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${DATA}" "NoModify" 1
  WriteRegDWORD HKCU "${DATA}" "NoRepair" 1
  SectionGetSize ${Main} $0
  WriteRegDWORD HKCU "${DATA}" "EstimatedSize" $0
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
  DeleteRegKey HKCU "${DATA}"
  MessageBox MB_OK|MB_ICONINFORMATION "Glint is gone. Your worlds, mods and settings are still in $APPDATA\Glint. Delete that folder too if you don't want them." /SD IDOK
SectionEnd
