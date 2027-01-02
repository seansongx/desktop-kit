# kit-installer

Tauri 软件的 Windows 安装程序（NSIS）脚本。双击安装包时：

| 电脑上 | 会怎样 |
| --- | --- |
| 没装过 | 和 Tauri 默认的一样，一页页来，可以选目录 |
| 装着旧版本或同一版本 | 直接覆盖到原来的目录，只显示进度，装好后打开 |
| 装着更新的版本 | 和 Tauri 默认的一样，先问 |
| 软件开着 | 先问要不要关闭 |

软件内更新和静默安装照旧，只多一步：软件内更新时最多等 10 秒，让旧的先退完。

## 用法

在软件的 `build.rs` 里生成脚本，再让 Tauri 打包时用它：

```toml
[build-dependencies]
kit-installer = { git = "https://github.com/seansongx/desktop-kit", rev = "<提交号>" }
```

```rust
kit_installer::write("gen/installer.nsh", kit_installer::Warning {
    zh: "正在录制的话，请点「取消」，先退出软件。",
    en: "If it is recording, click Cancel and quit it first.",
})
.expect("写不了安装脚本");
```

```json
"nsis": { "installMode": "currentUser", "installerHooks": "./gen/installer.nsh" }
```

生成的文件不提交，加进 `.gitignore`。

脚本占用了 `NSIS_HOOK_PREINSTALL` 和 `MUI_CUSTOMFUNCTION_GUIINIT`。

## 软件有自己的脚本

自己的脚本里已经用了上面两个，并且会在安装前请软件自己退出时，改用 `kit_installer::write_upgrade("gen/upgrade.nsh")`。它只管直接覆盖，软件开着时不问：

```nsis
!include "${__FILEDIR__}\..\gen\upgrade.nsh"
!define MUI_CUSTOMFUNCTION_GUIINIT myGuiInit
Function myGuiInit
  Call kitUpgradeInPlace
FunctionEnd
```
