; Additions to the installer that Tauri generates.
;
; - Windows can neither replace nor remove a program that is running, so the background
;   service has to end first.
; - To update, the installer of Tauri suggests to run the uninstaller of the old version, which
;   must not turn off starting at login. The uninstaller leaves a note then, and the installer
;   turns it on again.
; - Keys and settings only go if the user chooses that in the uninstaller.
; - A service of an rclinc that was installed in another way is left alone. Its entry has the
;   name that Tauri uses for the app itself, and removes.

!define RCLINC_RUN "Software\Microsoft\Windows\CurrentVersion\Run"
; See `open_at_login` in src/system.rs.
!define RCLINC_INTERFACE "io.github.vito-lin-dev.rclinc"

; The command that starts the background service at login, if there is one.
Var RclincService
; Whether it is that of this installation: "own", "other" or "none".
Var RclincWhose
Var RclincText

!macro RCLINC_LOOK
  ReadRegStr $RclincService HKCU "${RCLINC_RUN}" "rclinc"
  StrLen $RclincText '"$INSTDIR\'
  StrCpy $RclincText $RclincService $RclincText
  ${If} $RclincService == ""
    StrCpy $RclincWhose "none"
  ${ElseIf} $RclincText == '"$INSTDIR\'
    StrCpy $RclincWhose "own"
  ${Else}
    StrCpy $RclincWhose "other"
  ${EndIf}
!macroend

!macro RCLINC_RUN_SERVICE COMMAND
  nsExec::Exec '"$INSTDIR\rclinc.exe" service ${COMMAND}'
  Pop $RclincText
!macroend

; Ends the interface, which could start the service again, and then the service.
;
; The check of Tauri comes second, for an interface that does not answer. Alone it would not be
; enough: on Windows on ARM, the system itself keeps a program for x64 open while it runs, and
; then that check says that there is no permission to close it.
!macro RCLINC_STOP
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
    Pop $RclincText
    Sleep 1000
  ${EndIf}
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro RCLINC_LOOK
  ${If} $RclincWhose != "other"
  ${AndIf} ${FileExists} "$INSTDIR\rclinc.exe"
    !insertmacro RCLINC_RUN_SERVICE stop
    ; The program that starts the service at login ends a moment after it.
    Sleep 1000
  ${EndIf}
!macroend

; Moves an entry for programs that start at login to the note, or back.
!macro RCLINC_MOVE NAME FROM TO
  ReadRegStr $RclincText HKCU "${FROM}" "${NAME}"
  ${If} $RclincText != ""
    WriteRegStr HKCU "${TO}" "${NAME}" $RclincText
    DeleteRegValue HKCU "${FROM}" "${NAME}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro RCLINC_STOP
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro RCLINC_LOOK
  ${If} $RclincWhose == "none"
    !insertmacro RCLINC_MOVE "rclinc" "${MANUPRODUCTKEY}\Login" "${RCLINC_RUN}"
    !insertmacro RCLINC_LOOK
    ${If} $RclincWhose == "other"
      ; The old version was in another directory, where nothing is left.
      DeleteRegValue HKCU "${RCLINC_RUN}" "rclinc"
    ${Else}
      !insertmacro RCLINC_MOVE "${RCLINC_INTERFACE}" "${MANUPRODUCTKEY}\Login" "${RCLINC_RUN}"
    ${EndIf}
  ${EndIf}
  DeleteRegKey HKCU "${MANUPRODUCTKEY}\Login"
  ${If} $RclincWhose == "own"
    !insertmacro RCLINC_RUN_SERVICE restart
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro RCLINC_STOP
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}\Login"
    ; Otherwise it runs from a copy in another directory. See PageLeaveReinstall.
    ${If} $EXEDIR == $INSTDIR
    ${AndIf} $RclincWhose == "own"
      !insertmacro RCLINC_MOVE "rclinc" "${RCLINC_RUN}" "${MANUPRODUCTKEY}\Login"
      !insertmacro RCLINC_MOVE "${RCLINC_INTERFACE}" "${RCLINC_RUN}" "${MANUPRODUCTKEY}\Login"
    ${ElseIf} $RclincWhose == "own"
      !insertmacro RCLINC_RUN_SERVICE uninstall
    ${EndIf}
    DeleteRegValue HKCU "${RCLINC_RUN}" "${RCLINC_INTERFACE}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${RCLINC_INTERFACE}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $RclincWhose == "other"
    WriteRegStr HKCU "${RCLINC_RUN}" "rclinc" $RclincService
  ${ElseIf} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; The choice "delete the application data" of Tauri does not know this directory.
    RMDir /r "$LOCALAPPDATA\rclinc\data"
    RMDir "$LOCALAPPDATA\rclinc"
  ${EndIf}
!macroend
