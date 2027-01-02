; An update also runs this installer for a copy of the program that was never installed.
; There it only changes the program: no uninstaller, and nothing in the applications of Windows.
!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
  ${AndIfNot} ${FileExists} "$INSTDIR\uninstall.exe"
    !insertmacro CheckIfAppIsRunning "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    File "${MAINBINARYSRCPATH}"
    SetAutoClose true
    Return
  ${EndIf}
!macroend
