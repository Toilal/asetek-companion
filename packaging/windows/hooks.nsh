; The service must be stopped before its file is replaced or deleted. It is asked
; to, rather than killed: it never quits in the middle of an exchange with the base.
!macro STOP_SERVICE
  IfFileExists "$INSTDIR\asetek-companion.exe" 0 +4
    nsExec::Exec '"$INSTDIR\asetek-companion.exe" stop'
    Pop $0
    Sleep 1500
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro STOP_SERVICE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro STOP_SERVICE
  ; An update keeps the choice to start with the session.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AsetekCompanion"
  ${EndIf}
!macroend
