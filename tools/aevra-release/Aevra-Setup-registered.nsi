; Aevra Preview 29 experimental with read-only OneDrive and Google Drive, plus RAW thumbnail improvements. No automatic Explorer takeover, COM registration, administrator
; access, updater or modification of the original Arke installation. Folder default is optional after installation.
Unicode true
!include "MUI2.nsh"
Name "Aevra Preview 29"
OutFile "Aevra-Setup-Preview29-Windows-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Aevra Preview 29"
RequestExecutionLevel user
!define INSTALL_NAME "Aevra Preview 29"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AevraPreview29"
!define START_LINK "$SMPROGRAMS\Aevra Preview 29.lnk"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
!define MUI_ICON "Aevra.ico"
!define MUI_UNICON "Aevra.ico"
!define MUI_ABORTWARNING
BrandingText "Aevra"
Var AevraPageIcon
Var AevraPageFont
!define MUI_PAGE_CUSTOMFUNCTION_SHOW AevraWelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_DESTROYED AevraPageDestroyed
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ValidateDestination
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW AevraFinishShow
!define MUI_PAGE_CUSTOMFUNCTION_DESTROYED AevraPageDestroyed
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Keep the native MUI navigation, license, directory and progress pages.
; The welcome/finish pages use a compact centered brand block instead of the
; oversized default NSIS side banner. No new assets or UI runtime are needed.
Function AevraWelcomeShow
  ShowWindow $mui.WelcomePage.Image ${SW_HIDE}
  ShowWindow $mui.WelcomePage.Title ${SW_HIDE}
  ShowWindow $mui.WelcomePage.Text ${SW_HIDE}
  StrCpy $1 "Welcome to Aevra"
  StrCpy $2 "Preview 29 · Windows x64"
  StrCpy $3 "A lightweight file manager for Windows.$\r$\nChoose where to install on the next steps."
  Call AevraBrandBlock
FunctionEnd

Function AevraFinishShow
  ; Retain MUI's reboot controls if an installer operation ever requires them.
  IfRebootFlag done
  ShowWindow $mui.FinishPage.Image ${SW_HIDE}
  ShowWindow $mui.FinishPage.Title ${SW_HIDE}
  ShowWindow $mui.FinishPage.Text ${SW_HIDE}
  StrCpy $1 "Aevra is ready"
  StrCpy $2 "Preview 29 · Windows x64"
  StrCpy $3 "Find Aevra in your Start menu.$\r$\nClick Finish to close Setup."
  Call AevraBrandBlock
  done:
FunctionEnd

Function AevraBrandBlock
  StrCpy $AevraPageIcon 0
  StrCpy $AevraPageFont 0
  ; Dialog units scale with the user's Windows font and DPI.
  ${NSD_CreateIcon} 147u 26u 26u 26u ""
  Pop $0
  ${NSD_SetIconFromInstaller} $0 $AevraPageIcon

  ${NSD_CreateLabel} 16u 59u 286u 29u "$1"
  Pop $0
  ${NSD_AddStyle} $0 ${SS_CENTER}
  SetCtlColors $0 "243041" "FFFFFF"
  CreateFont $AevraPageFont "$(^Font)" "17" "700"
  SendMessage $0 ${WM_SETFONT} $AevraPageFont 1

  ${NSD_CreateLabel} 16u 91u 286u 15u "$2"
  Pop $0
  ${NSD_AddStyle} $0 ${SS_CENTER}
  SetCtlColors $0 "52647A" "FFFFFF"

  ${NSD_CreateLabel} 32u 117u 254u 42u "$3"
  Pop $0
  ${NSD_AddStyle} $0 ${SS_CENTER}
  SetCtlColors $0 "243041" "FFFFFF"
FunctionEnd

Function AevraPageDestroyed
  StrCmp $AevraPageIcon 0 skip_icon
  StrCmp $AevraPageIcon "" skip_icon
  ${NSD_FreeIcon} $AevraPageIcon
  skip_icon:
  StrCpy $AevraPageIcon 0
  StrCmp $AevraPageFont 0 done
  StrCmp $AevraPageFont "" done
  System::Call 'gdi32::DeleteObject(p $AevraPageFont)'
  StrCpy $AevraPageFont 0
  done:
FunctionEnd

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
  File "verify-installer-registration.yml"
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
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "0.1.0-preview.29"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Aevra Project"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Aevra.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall-Aevra.exe"'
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
  Delete "$INSTDIR\source\verify-installer-registration.yml"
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
