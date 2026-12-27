; Additions to the installer that Tauri generates.
;
; The background service runs from the directory of the installation. Windows can neither
; replace nor remove a program that is running, so it has to end first.

!macro RCLINC_STOP COMMAND
  ${If} ${FileExists} "$INSTDIR\rclinc.exe"
    nsExec::Exec '"$INSTDIR\rclinc.exe" service ${COMMAND}'
    Pop $0
    ; The program that starts the service at login ends a moment after it.
    Sleep 1000
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro RCLINC_STOP stop
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode = 1
    !insertmacro RCLINC_STOP stop
  ${Else}
    !insertmacro RCLINC_STOP stop
    !insertmacro RCLINC_STOP uninstall
    ; The interface at login, see `open_at_login` in src/system.rs.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "io.github.vito-lin-dev.rclinc"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "io.github.vito-lin-dev.rclinc"
  ${EndIf}
!macroend
