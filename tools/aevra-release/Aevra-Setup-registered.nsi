; Aevra Preview 22 experimental with read-only OneDrive and Google Drive, plus RAW thumbnail improvements. No automatic Explorer takeover, COM registration, administrator
; access, updater or modification of the original Arke installation. Folder default is optional after installation.
Unicode true
!include "MUI2.nsh"
Name "Aevra Preview 22"
OutFile "Aevra-Setup-Preview22-Registered-Windows-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Aevra Preview 22 Registered Private"
RequestExecutionLevel user
!define INSTALL_NAME "Aevra Preview 22 (Private)"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AevraPreview22Private"
!define START_LINK "$SMPROGRAMS\Aevra Preview 22 (Private).lnk"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
!define MUI_ICON "Aevra.ico"
!define MUI_UNICON "Aevra.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ValidateDestination
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function CheckRegistration
  SetShellVarContext current
  SetRegView 64
  ClearErrors
  EnumRegValue $0 HKCU "${UNINSTALL_KEY}" 0
  IfErrors check_shortcut
    MessageBox MB_ICONEXCLAMATION "This preview already has an Installed apps entry. Uninstall it before reinstalling."
    Abort
  check_shortcut:
  IfFileExists "${START_LINK}" 0 +3
    MessageBox MB_ICONEXCLAMATION "This preview's Start menu shortcut already exists. Uninstall the previous registered copy or use its existing shortcut."
    Abort
FunctionEnd

Function ValidateDestination
  Call CheckRegistration
  ; Do not write into an existing directory, including a folder containing
  ; an existing installation or data. New location only.
  IfFileExists "$INSTDIR\." 0 +3
    MessageBox MB_ICONEXCLAMATION "Choose a new folder that does not already exist."
    Abort
FunctionEnd

Section "Aevra Preview" Main
  Call CheckRegistration
  ; Recheck immediately before writing, even in a silent invocation.
  IfFileExists "$INSTDIR\." 0 +3
    MessageBox MB_ICONEXCLAMATION "Choose a new folder that does not already exist."
    Abort
  SetOutPath "$INSTDIR"
  File "..\Aevra.exe"
  File "..\README.txt"
  File "..\SHA256SUMS.txt"
!ifdef AEVRA_PRIVATE_ICONS
  SetOutPath "$INSTDIR\aevra-icons"
  File "..\aevra-icons\pack.bin"
!endif
  SetOutPath "$INSTDIR\source"
  File "LICENSE"
  File "NOTICE"
  File "THIRD_PARTY_LICENSES.md"
  File "THIRD_PARTY_NOTICES.md"
  File "TRADEMARK.md"
  File "PAPER2-NOTICE.md"
  File "PAPER-NOTICE.md"
  File "verify-cloud-raw-preview.yml"
  File "BUILD.txt"
  File "build.log"
  File "size.txt"
  File "Aevra.ico"
  File "Aevra-Setup.nsi"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall-Aevra.exe"
  ; Install marker enables the explicit settings action, never registration itself.
  ClearErrors
  FileOpen $0 "$INSTDIR\aevra-installed.txt" w
  IfErrors marker_failed
  FileWrite $0 "Aevra installed preview$\r$\n"
  FileClose $0
  Goto marker_done
  marker_failed:
  MessageBox MB_ICONEXCLAMATION "Could not write the integration marker. The file manager still works in portable mode."
  marker_done:
  ; Only this preview's own per-user app entry and Start menu shortcut.
  ; Does not claim Windows file types, change folder defaults, or enable autostart.
  SetShellVarContext current
  SetRegView 64
  ClearErrors
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${INSTALL_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "0.1.0-preview.22"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Aevra Project"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Aevra.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$"$INSTDIR\Uninstall-Aevra.exe$"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  IfErrors registration_failed
  CreateShortCut "${START_LINK}" "$INSTDIR\Aevra.exe" "" "$INSTDIR\Aevra.exe" 0
  IfErrors shortcut_failed
  Goto registered
  registration_failed:
  ; No other installation held this key when we started.
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  MessageBox MB_ICONEXCLAMATION "The app was installed, but Windows Installed apps registration failed. You can use Uninstall-Aevra.exe directly."
  Goto registered
  shortcut_failed:
  MessageBox MB_ICONEXCLAMATION "The app was installed, but its Start menu shortcut could not be created."
  registered:
SectionEnd

Section "Uninstall"
  ; Restore only this installation's defaults BEFORE removing its executable.
  ; Failure aborts uninstall, leaving the app and its recovery command available.
  IfFileExists "$INSTDIR\Aevra.exe" restore_owned missing_exe
  missing_exe:
    MessageBox MB_ICONEXCLAMATION "Aevra.exe is missing. Reinstall or use a newer Aevra's Restore previous button before uninstalling."
    Abort
  restore_owned:
    ClearErrors
    ExecWait '"$INSTDIR\Aevra.exe" --aevra-restore-owned-folders' $0
    IfErrors restore_failed
    IntCmp $0 0 restore_ok restore_failed restore_failed
  restore_failed:
    MessageBox MB_ICONEXCLAMATION "Folder defaults could not be restored safely. Aevra was not removed. Open Settings > Integration and use Restore previous."
    Abort
  restore_ok:
  ; A running Aevra may still hold its executable. Do not remove the marker,
  ; recovery files or uninstaller before the executable was actually deleted.
  ClearErrors
  Delete "$INSTDIR\Aevra.exe"
  IfErrors exe_in_use
  Goto exe_removed
  exe_in_use:
    MessageBox MB_ICONEXCLAMATION "Aevra could not be removed. Close all Aevra windows and retry uninstall. Folder defaults have been restored."
    Abort
  exe_removed:
  SetShellVarContext current
  SetRegView 64
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
  StrCmp $0 "$INSTDIR" own_registration skip_registration
  own_registration:
  Delete "${START_LINK}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  skip_registration:
  ; Delete only known installed files. Preserve user-created data, other files,
  ; and the destination if it is not empty.
  Delete "$INSTDIR\aevra-installed.txt"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\SHA256SUMS.txt"
  Delete "$INSTDIR\source\LICENSE"
  Delete "$INSTDIR\source\NOTICE"
  Delete "$INSTDIR\source\THIRD_PARTY_LICENSES.md"
  Delete "$INSTDIR\source\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\source\TRADEMARK.md"
  Delete "$INSTDIR\source\PAPER2-NOTICE.md"
  Delete "$INSTDIR\source\PAPER-NOTICE.md"
  Delete "$INSTDIR\source\verify-cloud-raw-preview.yml"
  Delete "$INSTDIR\source\BUILD.txt"
  Delete "$INSTDIR\source\build.log"
  Delete "$INSTDIR\source\size.txt"
  Delete "$INSTDIR\source\Aevra.ico"
  Delete "$INSTDIR\source\Aevra-Setup.nsi"
  Delete "$INSTDIR\Uninstall-Aevra.exe"
  ; Keep the user-owned icon pack, which may have been customized.
  RMDir "$INSTDIR\source"
  RMDir "$INSTDIR"
SectionEnd
