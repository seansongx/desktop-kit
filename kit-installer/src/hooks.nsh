!define MUI_CUSTOMFUNCTION_GUIINIT kitUpgradeInPlace

; 软件内更新时，tauri-plugin-updater 先启动安装程序，再结束旧进程。旧进程还没退完时，
; 模板里的 CheckIfAppIsRunning 会因为无权关闭正在退出的进程，报「权限不足，无法关闭」并中止安装。
; 所以先最多等 10 秒，等它退出；超时后照常交给 CheckIfAppIsRunning 处理。普通安装不等。
; 带 /CLOSEAPP 时用户已经同意关闭（见 kitUpgradeInPlace），它不会自己退出，也不等。
!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
    Push $0
    Push $1
    Push $2
    Push $3
    Push $R7
    Push $R8
    Push $R9
    StrCpy $R8 0
    ${GetParameters} $R9
    ClearErrors
    ${GetOptions} $R9 "/CLOSEAPP" $R9
    ${IfNot} ${Errors}
      StrCpy $R8 20
    ${EndIf}
    kit_wait_old_app:
      !insertmacro KIT_IS_RUNNING "$INSTDIR\${MAINBINARYNAME}.exe" $R9
      ${If} $R9 = 1
      ${AndIf} $R8 < 20
        Sleep 500
        IntOp $R8 $R8 + 1
        Goto kit_wait_old_app
      ${EndIf}
    Pop $R9
    Pop $R8
    Pop $R7
    Pop $3
    Pop $2
    Pop $1
    Pop $0
    ClearErrors
  ${EndIf}
!macroend
