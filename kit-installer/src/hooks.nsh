; 检查 path 是否正在运行，结果（1 或 0）放进 result。会改动 $0 到 $3 和 $R7。
!macro KIT_IS_RUNNING path result
  StrCpy ${result} 0
  !insertmacro RestartManager_StartSession $R7
  ${If} $R7 != ""
    !insertmacro RestartManager_RegisterFile $R7 "${path}"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(p R7, *i .r1, *i .r2, p 0, *i .r3) i .r0'
      ; ERROR_MORE_DATA 表示还有进程在用这个文件
      ${If} $0 = ${ERROR_MORE_DATA}
        StrCpy ${result} 1
      ${EndIf}
    ${EndIf}
    !insertmacro RestartManager_EndSession $R7
  ${EndIf}
!macroend

; 双击安装包时，已经装了旧版本或同一版本就直接覆盖：带上软件内更新用的参数重新运行自己，
; 只显示进度，装到原来的目录，装好后打开。第一次安装、装着更新的版本时，照常一页页来。
;
; 只管不带参数的运行，软件内更新（/P /UPDATE）和静默安装（/S）不受影响。
; 本文件在模板的开头引入，用不了后面才定义的 $PassiveMode、${VERSION} 等，所以从注册表和
; 安装包自己的文件版本读。$(^Name) 是软件名。
!define MUI_CUSTOMFUNCTION_GUIINIT kitUpgradeInPlace
Function kitUpgradeInPlace
  ${GetParameters} $R0
  ${If} $R0 != ""
    Return
  ${EndIf}

  ; 模板的 .onInit 已经把 $INSTDIR 设成上次安装的目录
  StrCpy $R1 "Software\Microsoft\Windows\CurrentVersion\Uninstall\$(^Name)"
  ReadRegStr $R2 SHCTX "$R1" "DisplayVersion"
  ReadRegStr $R3 SHCTX "$R1" "MainBinaryName"
  ${If} $R2 == ""
  ${OrIf} $R3 == ""
  ${OrIfNot} ${FileExists} "$INSTDIR\$R3"
    Return
  ${EndIf}

  GetDllVersion "$EXEPATH" $R4 $R5
  IntOp $0 $R4 >> 16
  IntOp $0 $0 & 0xFFFF
  IntOp $1 $R4 & 0xFFFF
  IntOp $2 $R5 >> 16
  IntOp $2 $2 & 0xFFFF
  ${VersionCompare} "$0.$1.$2" "$R2" $R4
  ${If} $R4 = 2 ; 装着的更新
    Return
  ${EndIf}

  ; 带 /P 安装时模板不问就关掉正在运行的软件，所以在这里先问
  StrCpy $R6 ""
  !insertmacro KIT_IS_RUNNING "$INSTDIR\$R3" $R5
  ${If} $R5 = 1
    ${If} $LANGUAGE = 2052
      StrCpy $R4 "$(^Name)正在运行。$\n$\n点「确定」会关闭它并继续安装。${KIT_RUNNING_ZH}"
    ${Else}
      StrCpy $R4 "$(^Name) is running.$\n$\nClick OK to close it and continue.${KIT_RUNNING_EN}"
    ${EndIf}
    ${If} ${Cmd} `MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "$R4" IDCANCEL`
      Quit
    ${EndIf}
    StrCpy $R6 " /CLOSEAPP"
  ${EndIf}

  ClearErrors
  Exec '"$EXEPATH" /P /UPDATE /R$R6'
  ${IfNot} ${Errors}
    Quit
  ${EndIf}
FunctionEnd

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
