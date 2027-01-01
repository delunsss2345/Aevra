; Private Aevra preview. No automatic Explorer takeover, COM registration, administrator
; access, updater or modification of the original Arke installation. Folder default is optional after installation.
Unicode true
!include "MUI2.nsh"
Name "Aevra Preview 11"
OutFile "Aevra-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Aevra Preview 11"
RequestExecutionLevel user
SetCompressor /SOLID zlib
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

Function ValidateDestination
  ; Do not write into an existing directory, including a folder containing
  ; an existing installation or data. New location only.
  IfFileExists "$INSTDIR\." 0 +3
    MessageBox MB_ICONEXCLAMATION "Choose a new folder that does not already exist."
    Abort
FunctionEnd

Section "Aevra Preview" Main
  ; Recheck immediately before writing, even in a silent invocation.
  IfFileExists "$INSTDIR\." 0 +3
    MessageBox MB_ICONEXCLAMATION "Choose a new folder that does not already exist."
    Abort
  SetOutPath "$INSTDIR"
  File "..\Aevra.exe"
  File "..\README.txt"
  File "..\SHA256SUMS.txt"
  SetOutPath "$INSTDIR\source"
  File "LICENSE"
  File "NOTICE"
  File "THIRD_PARTY_LICENSES.md"
  File "THIRD_PARTY_NOTICES.md"
  File "TRADEMARK.md"
  File "Aevra-Preview-Source.patch"
  File "BUILD.txt"
  File "SHADER-TEST.txt"
  File "UI-TESTS.txt"
  File "INTEGRATION-TESTS.txt"
  File "DESIGN-REFERENCE.txt"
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
  Delete "$INSTDIR\aevra-installed.txt"
  ; Delete only known installed files. Preserve user-created data, other files,
  ; and the destination if it is not empty. The explicit restore above handles the association.
  Delete "$INSTDIR\Aevra.exe"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\SHA256SUMS.txt"
  Delete "$INSTDIR\source\LICENSE"
  Delete "$INSTDIR\source\NOTICE"
  Delete "$INSTDIR\source\THIRD_PARTY_LICENSES.md"
  Delete "$INSTDIR\source\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\source\TRADEMARK.md"
  Delete "$INSTDIR\source\Aevra-Preview-Source.patch"
  Delete "$INSTDIR\source\BUILD.txt"
  Delete "$INSTDIR\source\SHADER-TEST.txt"
  Delete "$INSTDIR\source\UI-TESTS.txt"
  Delete "$INSTDIR\source\INTEGRATION-TESTS.txt"
  Delete "$INSTDIR\source\DESIGN-REFERENCE.txt"
  Delete "$INSTDIR\source\Aevra.ico"
  Delete "$INSTDIR\source\Aevra-Setup.nsi"
  Delete "$INSTDIR\Uninstall-Aevra.exe"
  RMDir "$INSTDIR\source"
  RMDir "$INSTDIR"
SectionEnd
