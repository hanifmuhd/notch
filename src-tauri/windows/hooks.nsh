; Uninstall always removes the task-alerts events folder, even when "Delete the application
; data" is left unticked. Hooks only write when this folder exists, so leftover WSL hooks then do
; nothing instead of collecting prompt text on disk. (Windows hooks are taken out before this by
; --unhook; one left behind, e.g. if settings.json was not valid JSON, makes Claude Code report a
; missing program until it is removed by hand.) Kept on updates.
; On Windows, Claude Code's hooks run Notch's own program. Before it is deleted, Notch takes its
; hooks out of Claude's settings.json, so Claude does not keep calling a missing program, and
; leaves a note so a newer version installed next (a manual upgrade uninstalls first) turns them
; back on. Not in update mode: the new version keeps the hooks.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --unhook'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}\events"
  ${EndIf}
!macroend

; 1.7.0 renamed the app from "Claude Notch" to "Notch". Windows keeps installs by name, so the old
; copy is removed first: its shortcuts, folder and Apps entry go; settings stay, because they live
; under the app ID; and "Start with Windows" and the shortcuts move over to the new name. An update
; makes no shortcuts by itself, and Windows notifications need the Start menu one.
Var OldStartMenu
Var OldDesktop

!macro NSIS_HOOK_PREINSTALL
  StrCpy $OldStartMenu 0
  StrCpy $OldDesktop 0
  ReadRegStr $R8 HKCU "${MANUKEY}\Claude Notch" ""
  ${If} $R8 != ""
  ${AndIf} ${FileExists} "$R8\uninstall.exe"
    ReadRegStr $R9 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Claude Notch"
    ${IfThen} ${FileExists} "$SMPROGRAMS\Claude Notch.lnk" ${|} StrCpy $OldStartMenu 1 ${|}
    ${IfThen} ${FileExists} "$DESKTOP\Claude Notch.lnk" ${|} StrCpy $OldDesktop 1 ${|}
    ExecWait '"$R8\uninstall.exe" /S _?=$R8' ; _?= runs it in place, so ExecWait really waits
    Delete "$R8\uninstall.exe"
    RMDir "$R8"
    DeleteRegKey HKCU "${MANUKEY}\Claude Notch"
    ${If} $R9 != ""
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" "$INSTDIR\${MAINBINARYNAME}.exe "
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldStartMenu = 1
  ${AndIfNot} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  ${If} $OldDesktop = 1
  ${AndIfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend
