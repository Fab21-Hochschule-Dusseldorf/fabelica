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
    Delete "$R9\uninstall.exe"
    RMDir "$R9"
  ${EndIf}
!macroend
