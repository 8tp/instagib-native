; The Windows setup program, for the player's own account: no administrator, so the app can go on
; updating itself. tools/pack-windows.sh makes it, with the program that is also in the zip.
;
;   FILES    folder with Instagib Arena.exe and Licences.txt
;   VERSION  0.1.0
;   OUT      the setup program
;   REMOVER  the program that removes the app: written there first, taken from there once signed

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "WinVer.nsh"

; crates/app/src/ship/installed.rs keeps the version there right after an update.
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Instagib Arena"
!define REMOVE "Remove Instagib Arena.exe"

Name "Instagib Arena"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Instagib Arena"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
BrandingText " "
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow

!ifdef SIGNED
  !uninstfinalize 'cp "${REMOVER}" "%1"'
!else
  !uninstfinalize 'cp "%1" "${REMOVER}"'
!endif

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "Instagib Arena"
VIAddVersionKey /LANG=1033 "CompanyName" "Instagib Arena"
VIAddVersionKey /LANG=1033 "FileDescription" "Instagib Arena"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Instagib Arena"

!define MUI_ICON "instagib.ico"
!define MUI_UNICON "instagib.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_FINISHPAGE_TITLE "$(Done)"
!define MUI_FINISHPAGE_TEXT " "
!define MUI_FINISHPAGE_BUTTON "$(Finish)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Instagib Arena.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(Start)"
; The page has two boxes to tick, and the second one is made for a text file.
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(Desktop)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopIcon

!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW OneButton
!insertmacro MUI_PAGE_FINISH
UninstPage custom un.Ask un.Answer
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
SetFont /LANG=${LANG_ENGLISH} "Segoe UI" 9

LangString Done ${LANG_ENGLISH} "Instagib Arena is installed"
LangString Finish ${LANG_ENGLISH} "Finish"
LangString Start ${LANG_ENGLISH} "Start Instagib Arena"
LangString Desktop ${LANG_ENGLISH} "Icon on the desktop"
LangString IsOpen ${LANG_ENGLISH} "Instagib Arena is open. Close it to go on."
LangString TooOld ${LANG_ENGLISH} "Instagib Arena needs Windows 10 or newer."
LangString Remove ${LANG_ENGLISH} "Remove Instagib Arena?"
LangString RemoveNow ${LANG_ENGLISH} "Remove"
LangString Everything ${LANG_ENGLISH} "Delete my settings too"
LangString FilesStay ${LANG_ENGLISH} "Some files are still in $LOCALAPPDATA\Instagib Arena."

Var All
Var Box

; A program that runs can't be written to. A virus scanner holds it for a moment only.
!macro WaitUntilClosed un
Function ${un}WaitUntilClosed
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 15
    ${IfNot} ${FileExists} "$INSTDIR\Instagib Arena.exe"
      Return
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\Instagib Arena.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      Return
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
  SetErrorLevel 3
  Quit
FunctionEnd
!macroend
!insertmacro WaitUntilClosed ""
!insertmacro WaitUntilClosed "un."

Function .onInit
  SetShellVarContext current
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(TooOld)" /SD IDOK
    SetErrorLevel 4
    Quit
  ${EndIf}
FunctionEnd

; Nothing here removes a folder with what is in it: NSIS follows a link and empties what it leads to.
; The app does it, crates/app/src/ship/forget.rs.
Section
  Call WaitUntilClosed
  SetOutPath "$INSTDIR"
  ; An update that was on its way ends here, and one that moves in at this moment is waited for.
  waits:
  ${If} ${FileExists} "$INSTDIR\.instagib-update\*.*"
    StrCpy $0 1
    ExecWait '"$INSTDIR\Instagib Arena.exe" --forget update' $0
    ${If} $0 == 3
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY waits
      SetErrorLevel 3
      Quit
    ${EndIf}
  ${EndIf}
  File "${FILES}\Instagib Arena.exe"
  File "${FILES}\Licences.txt"
  ; The one before was damaged, or did not know the word yet.
  ${If} ${FileExists} "$INSTDIR\.instagib-update\*.*"
    ExecWait '"$INSTDIR\Instagib Arena.exe" --forget update' $0
  ${EndIf}
  WriteUninstaller "$INSTDIR\${REMOVE}"
  CreateShortcut "$SMPROGRAMS\Instagib Arena.lnk" "$INSTDIR\Instagib Arena.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Instagib Arena"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Instagib Arena.exe"
  WriteRegStr HKCU "${KEY}" "Publisher" "Instagib Arena"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "https://instagib.win"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\${REMOVE}"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\${REMOVE}" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
SectionEnd

; It is done: there is nothing to go back to or to cancel.
Function OneButton
  GetDlgItem $0 $HWNDPARENT 2
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 3
  ShowWindow $0 ${SW_HIDE}
FunctionEnd

Function DesktopIcon
  CreateShortcut "$DESKTOP\Instagib Arena.lnk" "$INSTDIR\Instagib Arena.exe"
FunctionEnd

Function un.onInit
  SetShellVarContext current
  StrCpy $All 0
  ; For a removal without a window: /S /ALL
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ALL" $1
  ${IfNot} ${Errors}
    StrCpy $All 1
  ${EndIf}
FunctionEnd

Function un.Ask
  !insertmacro MUI_HEADER_TEXT "$(Remove)" ""
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 0 100% 12u "$(Everything)"
  Pop $Box
  ${NSD_SetState} $Box $All
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:$(RemoveNow)"
  nsDialogs::Show
FunctionEnd

Function un.Answer
  ${NSD_GetState} $Box $All
FunctionEnd

; The program has only just ended, and so has the remover that started this copy of itself: on a busy
; computer, or while a virus scanner looks at them, both files are held for a moment longer.
!macro DeleteSoon FILE
  StrCpy $1 0
  ${DoWhile} $1 < 25
    Delete "${FILE}"
    ${IfNot} ${FileExists} "${FILE}"
      ${ExitDo}
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
!macroend

Section Uninstall
  Call un.WaitUntilClosed
  asked:
  ; What it stays at when the app cannot even start.
  StrCpy $0 1
  ${If} $All == 1
    ExecWait '"$INSTDIR\Instagib Arena.exe" --forget all --removing' $0
  ${Else}
    ExecWait '"$INSTDIR\Instagib Arena.exe" --forget sign-in --removing' $0
  ${EndIf}
  ; Another copy has the player's folder open and would write the sign-in again, or a new version is
  ; moving in.
  ${If} $0 == 3
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY asked
    SetErrorLevel 3
    Quit
  ${EndIf}
  ; 5, or the game could not even start: crates/app/src/ship/forget.rs.
  ${If} $0 != 0
    MessageBox MB_ABORTRETRYIGNORE|MB_DEFBUTTON2|MB_ICONEXCLAMATION "$(FilesStay)" /SD IDIGNORE IDRETRY asked IDIGNORE goes_on
    SetErrorLevel $0
    Quit
  ${EndIf}
  goes_on:
  !insertmacro DeleteSoon "$INSTDIR\Instagib Arena.exe"
  ; Not before: whoever stops above keeps the app, and by this file it knows its folder.
  Delete "$INSTDIR\Licences.txt"
  ; One that was told not to make a copy of itself (_?=) can't go.
  ${If} $EXEDIR != $INSTDIR
    !insertmacro DeleteSoon "$INSTDIR\${REMOVE}"
  ${EndIf}
  ; Only when nothing of the player's own is in it.
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Instagib Arena.lnk"
  Delete "$DESKTOP\Instagib Arena.lnk"
  DeleteRegKey HKCU "${KEY}"
  SetErrorLevel $0
SectionEnd
