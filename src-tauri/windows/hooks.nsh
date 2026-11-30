; fabelica's installer, its hooks (tauri.conf.json bundle > windows > nsis > installerHooks).

; nomosim, fabelica's name before: an installation of it removed once fabelica is installed, so that
; the update from nomosim replaces it and does not install beside it. Silently, its data kept (its
; uninstaller deletes them only where asked to): fabelica moves them to its own folders on its first
; start. The MSI does the same by nomosim's upgrade code (bundle > windows > wix > upgradeCode).
!macro NSIS_HOOK_POSTINSTALL
  !insertmacro REMOVE_NOMOSIM HKCU
  !insertmacro REMOVE_NOMOSIM HKLM
!macroend

!macro REMOVE_NOMOSIM ROOT
  ReadRegStr $R8 ${ROOT} "Software\Microsoft\Windows\CurrentVersion\Uninstall\nomosim" "UninstallString"
  ${If} $R8 != ""
    ; ("C:\...\nomosim\uninstall.exe": its folder; _?= makes it run in place and be waited for)
    StrCpy $R9 $R8 "" 1
    StrCpy $R9 $R9 -15
    ExecWait '$R8 /S _?=$R9'
    ; (its file is still held for a moment after it ends: seen in the update from 0.2.11, which
    ; left it behind; tried again for 5 s, else at the next restart)
    StrCpy $R7 0
    ${Do}
      Delete "$R9\uninstall.exe"
      ${IfNot} ${FileExists} "$R9\uninstall.exe"
        ${Break}
      ${EndIf}
      Sleep 250
      IntOp $R7 $R7 + 1
    ${LoopUntil} $R7 >= 20
    Delete /REBOOTOK "$R9\uninstall.exe"
    RMDir /REBOOTOK "$R9"
  ${EndIf}
!macroend
