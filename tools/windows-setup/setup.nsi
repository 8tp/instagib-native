; The Windows setup program, for the player's own account: no administrator, so the app can go on
; updating itself. tools/pack-windows.sh makes it, with the program that is also in the zip.
;
;   FILES    folder with Instagib Arena.exe and Licences.txt
;   VERSION  0.1.0
;   OUT      the setup program
;   COMMIT   abcdef1, what the program says it was built from
;   REMOVER  the program that removes the app: written there first, taken from there once signed

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "WinVer.nsh"
!include "WordFunc.nsh"

; crates/app/src/ship/installed.rs keeps the version there right after an update.
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Instagib Arena"
!define REMOVE "Remove Instagib Arena.exe"
; The program once it is out of its place and about to go. crates/app/src/ship/forget.rs knows that name.
!define GONE "Instagib Arena.removed.exe"
; Held by whoever installs or removes the game, for as long as it takes, questions to the player included.
!define ONE "Local\Instagib Arena setup"
; In the updater's own folder, which the app clears away should this be stopped in the middle. Whatever else
; lies in there may be the way back from a version that has yet to show that it runs, and is the app's to end.
!define UPDATES "$INSTDIR\.instagib-update"
!define BESIDE "${UPDATES}\setup"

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
LangString IsOpen ${LANG_ENGLISH} "Instagib Arena is open, or is being installed or removed. Close it to go on."
LangString TooOld ${LANG_ENGLISH} "Instagib Arena needs Windows 10 or newer."
LangString Broken ${LANG_ENGLISH} "This copy of Instagib Arena does not start here, so nothing was changed. Is the disk full? If not, please download it again."
LangString Newer ${LANG_ENGLISH} "Instagib Arena $There is installed, and this is the older ${VERSION}. Install the older one all the same?"
LangString Remove ${LANG_ENGLISH} "Remove Instagib Arena?"
LangString RemoveNow ${LANG_ENGLISH} "Remove"
LangString Everything ${LANG_ENGLISH} "Delete my settings too"
LangString FilesStay ${LANG_ENGLISH} "Some files are still in $LOCALAPPDATA\Instagib Arena."
LangString SomeStay ${LANG_ENGLISH} "Windows does not let go of some files in $INSTDIR, so they are still there. Try again in a moment."
LangString ProgramStays ${LANG_ENGLISH} "Windows does not let go of Instagib Arena, so it is still there. Try again in a moment."
LangString NotBack ${LANG_ENGLISH} "Windows does not let go of Instagib Arena, so it is not back in its place. Try again in a moment. If that does not help, install it again."
LangString CopyStays ${LANG_ENGLISH} "Some files of Instagib Arena are still in $INSTDIR."

Var All
Var Box
Var Older
Var Lock
Var There
Var Code
Var One

; A setup and a removal at the same time would take each other's files: a remover that waits for an answer would
; go on in a game that was installed meanwhile. $0: 1 when it is our turn.
!macro OneAtATime un
Function ${un}OneAtATime
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 15
    System::Call 'kernel32::CreateMutexW(p 0, i 0, w "${ONE}") p .r2 ?e'
    Pop $0
    StrCpy $One $2
    ; ERROR_ALREADY_EXISTS. Without one at all nobody is kept from anything.
    ${If} $0 != 183
      StrCpy $0 1
      Return
    ${EndIf}
    Call ${un}NextOne
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
  StrCpy $0 0
FunctionEnd

; It is the next one's turn. When this program ends, that happens by itself.
Function ${un}NextOne
  System::Call 'kernel32::CloseHandle(p $One)'
FunctionEnd
!macroend
!insertmacro OneAtATime ""
!insertmacro OneAtATime "un."

; A program that runs can't be replaced. A virus scanner holds it for a moment only. $0: 1 when it is closed.
!macro WaitUntilClosed un
Function ${un}WaitUntilClosed
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 15
    ClearErrors
    ${If} ${FileExists} "$INSTDIR\Instagib Arena.exe"
      FileOpen $0 "$INSTDIR\Instagib Arena.exe" a
      FileClose $0
    ${EndIf}
    ${IfNot} ${Errors}
      StrCpy $0 1
      Return
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
  StrCpy $0 0
FunctionEnd
!macroend
!insertmacro WaitUntilClosed ""
!insertmacro WaitUntilClosed "un."

; Our own things beside the app, and nothing else that lies there. Whoever never got its turn has none: what lies
; there then belongs to the setup that has it.
Function LetGo
  ; A folder that somebody works in can't go.
  SetOutPath "$TEMP"
  ${If} $Lock != ""
    Delete "${BESIDE}\Instagib Arena.exe"
    Delete "${BESIDE}\Licences.txt"
    Delete "${BESIDE}\${REMOVE}"
    ; Only when nothing is in them.
    RMDir "${BESIDE}"
    FileClose $Lock
    StrCpy $Lock ""
    Delete "${UPDATES}\lock"
  ${EndIf}
  RMDir "${UPDATES}"
FunctionEnd

; Stops, and leaves what was installed before as it was.
!macro GiveUp CODE
  Call LetGo
  RMDir "$INSTDIR"
  SetErrorLevel ${CODE}
  Quit
!macroend

; What could not even be unpacked. Windows has a word for it already.
Function .onInstFailed
  Call LetGo
  SetErrorLevel 6
FunctionEnd

; Whoever changes the app holds this file: another setup, or the app's own helper (engine/update/src/helper.rs).
; It is ours until this program ends, however it ends.
Function TakeTurn
  CreateDirectory "${UPDATES}"
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 15
    ClearErrors
    ; NSIS opens a file to write for itself alone.
    FileOpen $Lock "${UPDATES}\lock" a
    ${IfNot} ${Errors}
      Return
    ${EndIf}
    StrCpy $Lock ""
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  ${IfNot} ${FileExists} "${UPDATES}\lock"
    ; Nobody has it: nothing can be written here.
    MessageBox MB_ICONSTOP "$(Broken)" /SD IDOK
    !insertmacro GiveUp 6
  ${EndIf}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
  !insertmacro GiveUp 3
FunctionEnd

; Written whole, and on the disk before its name is: otherwise the power could go and leave a program of
; nothing. FileOpen's number is the system's own.
!macro OnTheDisk NAME
  Push "${NAME}"
  Call OnTheDisk
!macroend
Function OnTheDisk
  Exch $2
  StrCpy $1 0
  ${DoWhile} $1 < 15
    ClearErrors
    FileOpen $3 "${BESIDE}\$2" a
    ${IfNot} ${Errors}
      System::Call 'kernel32::FlushFileBuffers(p r3) i .r0'
      FileClose $3
      ${If} $0 != 0
        Pop $2
        Return
      ${EndIf}
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_ICONSTOP "$(Broken)" /SD IDOK
  !insertmacro GiveUp 6
FunctionEnd

; From beside the app into its place, in one step: whoever pulls the plug has the one before or this one.
!macro PutInPlace NAME
  Push "${NAME}"
  Call PutInPlace
!macroend
Function PutInPlace
  Exch $2
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 15
    ; MOVEFILE_REPLACE_EXISTING and MOVEFILE_WRITE_THROUGH.
    System::Call 'kernel32::MoveFileExW(w "${BESIDE}\$2", w "$INSTDIR\$2", i 9) i .r0'
    ${If} $0 != 0
      Pop $2
      Return
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
  !insertmacro GiveUp 3
FunctionEnd

Function .onInit
  SetShellVarContext current
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(TooOld)" /SD IDOK
    SetErrorLevel 4
    Quit
  ${EndIf}
  ; For an older version without a window: /S /OLDER
  StrCpy $Older 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/OLDER" $1
  ${IfNot} ${Errors}
    StrCpy $Older 1
  ${EndIf}
FunctionEnd

; Nothing here removes a folder with what is in it: NSIS follows a link and empties what it leads to.
; The app does it, crates/app/src/ship/forget.rs.
Section
  Call OneAtATime
  ${If} $0 == 0
    SetErrorLevel 3
    Quit
  ${EndIf}
  SetOutPath "$INSTDIR"
  Call TakeTurn
  Call WaitUntilClosed
  ${If} $0 == 0
    !insertmacro GiveUp 3
  ${EndIf}
  SetOutPath "${BESIDE}"
  ClearErrors
  File "${FILES}\Instagib Arena.exe"
  File "${FILES}\Licences.txt"
  WriteUninstaller "${BESIDE}\${REMOVE}"
  StrCpy $0 "error"
  ${IfNot} ${Errors}
    !insertmacro OnTheDisk "Licences.txt"
    !insertmacro OnTheDisk "${REMOVE}"
    !insertmacro OnTheDisk "Instagib Arena.exe"
    nsExec::ExecToStack /TIMEOUT=60000 '"${BESIDE}\Instagib Arena.exe" --self-check'
    Pop $0
    Pop $2
    ; Its version and its commit: another program, or the same one of another day, is not what this brings.
    StrLen $1 "instagib ${VERSION} ${COMMIT}"
    StrCpy $2 $2 $1
  ${EndIf}
  ; The disk was full, a virus scanner took something out, or it is no program for this computer.
  ${If} $0 != 0
  ${OrIf} $2 != "instagib ${VERSION} ${COMMIT}"
    MessageBox MB_ICONSTOP "$(Broken)" /SD IDOK
    !insertmacro GiveUp 6
  ${EndIf}
  ; Somebody has found an old file again. What a newer version wrote may be more than this one can read.
  nsExec::ExecToStack /TIMEOUT=60000 '"$INSTDIR\Instagib Arena.exe" --version'
  Pop $0
  Pop $2
  StrCpy $There ""
  StrCpy $1 $2 9
  ${If} $0 == 0
  ${AndIf} $1 == "instagib "
    ${WordFind} "$2" " " "+2" $There
  ${Else}
    ; It does not start, or not in time. Its version stands in the file all the same, unless that is no program any
    ; more, and then any other is better.
    ${GetFileVersion} "$INSTDIR\Instagib Arena.exe" $There
  ${EndIf}
  ${If} $There != ""
  ${AndIf} $Older == 0
    ${VersionCompare} "$There" "${VERSION}" $0
    ${If} $0 == 1
      MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONEXCLAMATION "$(Newer)" /SD IDNO IDYES older
      !insertmacro GiveUp 7
    ${EndIf}
  ${EndIf}
  older:
  SetOutPath "$INSTDIR"
  ; The program last: as long as it is the old one, this was not installed. By the licences the app knows its
  ; folder, and both have them.
  !insertmacro PutInPlace "Licences.txt"
  !insertmacro PutInPlace "${REMOVE}"
  !insertmacro PutInPlace "Instagib Arena.exe"
  Call LetGo
  ; Of a removal that was stopped.
  Delete "$INSTDIR\${GONE}"
  SetOutPath "$INSTDIR"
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
  ; The last page may stay open for long.
  Call NextOne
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
; computer, or while a virus scanner looks at them, both files are held for a moment longer. As long as one of
; them stays, so does the way to remove it: the entry among the installed apps.
!macro DeleteSoon NAME
  Push "${NAME}"
  Call un.DeleteSoon
!macroend
Function un.DeleteSoon
  Exch $2
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 25
    Delete "$INSTDIR\$2"
    ${IfNot} ${FileExists} "$INSTDIR\$2"
      Pop $2
      Return
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ProgramStays)" /SD IDCANCEL IDRETRY again
  SetErrorLevel 5
  Quit
FunctionEnd

; First of all, and then nobody can start it any more while the rest goes: whatever is asked or stopped from here
; on, the game is either back in its place with all it needs, or can be removed once more.
Function un.TakeOut
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 25
    ; Of a removal that was stopped, before the game was installed again.
    Delete "$INSTDIR\${GONE}"
    Rename "$INSTDIR\Instagib Arena.exe" "$INSTDIR\${GONE}"
    ${IfNot} ${FileExists} "$INSTDIR\Instagib Arena.exe"
      Return
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ProgramStays)" /SD IDCANCEL IDRETRY again
  SetErrorLevel 5
  Quit
FunctionEnd

; The player stops here, and keeps the game.
Function un.PutBack
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 25
    ${If} ${FileExists} "$INSTDIR\Instagib Arena.exe"
      ; A new version has moved in meanwhile, or this one is back.
      Delete "$INSTDIR\${GONE}"
      ${Break}
    ${EndIf}
    Rename "$INSTDIR\${GONE}" "$INSTDIR\Instagib Arena.exe"
    ${If} ${FileExists} "$INSTDIR\Instagib Arena.exe"
      ${Break}
    ${EndIf}
    Sleep 200
    IntOp $1 $1 + 1
  ${Loop}
  ${IfNot} ${FileExists} "$INSTDIR\Instagib Arena.exe"
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(NotBack)" /SD IDCANCEL IDRETRY again
  ${EndIf}
  SetErrorLevel $Code
  Quit
FunctionEnd

; What the program answers: crates/app/src/ship/forget.rs. 3: another copy has the player's folder open and would
; write the sign-in again, or a new version is moving in. 5: some files stay. 1 is also what it stays at when the
; program does not even start.
Section Uninstall
  Call un.OneAtATime
  ${If} $0 == 0
    SetErrorLevel 3
    Quit
  ${EndIf}
  Call un.WaitUntilClosed
  ${If} $0 == 0
    SetErrorLevel 3
    Quit
  ${EndIf}
  asked:
  ${If} ${FileExists} "$INSTDIR\Instagib Arena.exe"
    Call un.TakeOut
  ${EndIf}
  StrCpy $Code 0
  ${IfNot} ${FileExists} "$INSTDIR\${GONE}"
    ; Something else has taken the program, and nobody knows what there is besides. Or this was stopped at its very
    ; end, and then only what the player wanted to keep is there.
    ${If} ${FileExists} "$LOCALAPPDATA\Instagib Arena\session.json"
      StrCpy $Code 5
    ${ElseIf} $All == 1
    ${AndIf} ${FileExists} "$LOCALAPPDATA\Instagib Arena\*.*"
      StrCpy $Code 5
    ${EndIf}
    ${If} $Code != 0
      MessageBox MB_ICONEXCLAMATION "$(FilesStay)" /SD IDOK
    ${EndIf}
    ; The way back of a version that had yet to show that it runs.
    RMDir "${UPDATES}"
    ${If} ${FileExists} "${UPDATES}\*.*"
      StrCpy $Code 5
      MessageBox MB_ICONEXCLAMATION "$(CopyStays)" /SD IDOK
    ${EndIf}
    Goto taken
  ${EndIf}
  StrCpy $Code 1
  ${If} $All == 1
    ExecWait '"$INSTDIR\${GONE}" --forget all --removing' $Code
  ${Else}
    ExecWait '"$INSTDIR\${GONE}" --forget sign-in --removing' $Code
  ${EndIf}
  ${If} $Code == 3
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY asked
    Call un.PutBack
  ${ElseIf} $Code == 5
    ; Nobody is there to ask: then it is all there for another time.
    MessageBox MB_ABORTRETRYIGNORE|MB_DEFBUTTON2|MB_ICONEXCLAMATION "$(FilesStay)" /SD IDABORT IDRETRY asked IDIGNORE goes_on
    Call un.PutBack
  ${ElseIf} $Code != 0
    ; Another time would be no better.
    StrCpy $Code 5
    MessageBox MB_ABORTRETRYIGNORE|MB_DEFBUTTON2|MB_ICONEXCLAMATION "$(FilesStay)" /SD IDIGNORE IDRETRY asked IDIGNORE goes_on
    Call un.PutBack
  ${EndIf}
  goes_on:
  ; The way back of a version that has yet to show that it runs. From here on nobody gets the game back.
  StrCpy $0 1
  ExecWait '"$INSTDIR\${GONE}" --forget copy' $0
  ${If} $0 == 3
  ${OrIf} $0 == 5
    StrCpy $2 $0
    ; Once more from the first step: a new version may have moved in since.
    MessageBox MB_ABORTRETRYIGNORE|MB_DEFBUTTON2|MB_ICONEXCLAMATION "$(SomeStay)" /SD IDABORT IDRETRY asked IDIGNORE left
    ; The entry among the installed apps stays too, and by that it goes on from here.
    SetErrorLevel $2
    Quit
  ${EndIf}
  left:
  ${If} $0 != 0
    StrCpy $Code 5
  ${EndIf}
  !insertmacro DeleteSoon "${GONE}"
  taken:
  ; Not before: by this file the program knows its folder.
  Delete "$INSTDIR\Licences.txt"
  Delete "$SMPROGRAMS\Instagib Arena.lnk"
  Delete "$DESKTOP\Instagib Arena.lnk"
  ; One that was told not to make a copy of itself (_?=) can't go.
  ${If} $EXEDIR != $INSTDIR
    !insertmacro DeleteSoon "${REMOVE}"
  ${EndIf}
  DeleteRegKey HKCU "${KEY}"
  ; Only when nothing of the player's own is in it.
  RMDir "$INSTDIR"
  SetErrorLevel $Code
SectionEnd
