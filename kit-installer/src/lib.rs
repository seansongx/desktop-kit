//! Windows 安装程序的脚本：装过的直接覆盖，不用再选卸载和目录。用法见 README。

use std::fs;
use std::io;
use std::path::Path;

const UPGRADE: &str = include_str!("upgrade.nsh");
const HOOKS: &str = include_str!("hooks.nsh");

const NOTICE: &str = "; 由 desktop-kit 的 kit-installer 生成，不要改这里。\n\n";

/// 软件开着时安装程序会先问要不要关闭，这是问的时候多说的话，比如正在录制要先保存。可以留空。
#[derive(Debug, Clone, Copy, Default)]
pub struct Warning<'a> {
    pub zh: &'a str,
    pub en: &'a str,
}

/// 在 `build.rs` 里调用，把脚本写到 `path`。内容没变就不写，免得每次都重新编译；文件没了会重新生成。
pub fn write(path: impl AsRef<Path>, warning: Warning) -> io::Result<()> {
    save(path.as_ref(), &script(warning))
}

/// 只要直接覆盖这一步，给已经有自己的脚本、会请软件自己退出的用。在自己的脚本里引入这个文件，
/// 再在 `MUI_CUSTOMFUNCTION_GUIINIT` 指向的函数里 `Call kitUpgradeInPlace`。软件开着时这里不问。
pub fn write_upgrade(path: impl AsRef<Path>) -> io::Result<()> {
    save(path.as_ref(), &format!("{NOTICE}{UPGRADE}"))
}

fn save(path: &Path, script: &str) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", path.display());
    if fs::read(path).is_ok_and(|old| old == script.as_bytes()) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, script)
}

fn script(warning: Warning) -> String {
    format!(
        "{NOTICE}!define KIT_RUNNING_ZH \"{}\"\n!define KIT_RUNNING_EN \"{}\"\n\n{UPGRADE}\n{HOOKS}",
        line(warning.zh),
        line(warning.en),
    )
}

/// 另起一行，并转成 NSIS 字符串里的写法。
fn line(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let text = text
        .replace('$', "$$")
        .replace('"', "$\\\"")
        .replace('\r', "")
        .replace('\n', "$\\n");
    format!("$\\n{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_warning() {
        assert_eq!(line(""), "");
        assert_eq!(line("a $1 \"b\"\r\nc"), r#"$\na $$1 $\"b$\"$\nc"#);
    }

    #[test]
    fn puts_the_warning_before_the_hooks() {
        let script = script(Warning {
            zh: "先保存",
            en: "Save first.",
        });
        let zh = script.find("!define KIT_RUNNING_ZH \"$\\n先保存\"\n");
        let en = script.find("!define KIT_RUNNING_EN \"$\\nSave first.\"\n");
        assert!(zh.is_some() && en.is_some());
        assert!(en < script.find("${KIT_RUNNING_EN}"));
    }

    #[test]
    fn the_upgrade_alone_leaves_the_rest_to_the_app() {
        assert!(UPGRADE.contains("Function kitUpgradeInPlace"));
        assert!(!UPGRADE.contains("${ERROR_MORE_DATA}"));
        for taken in [
            "!define KIT_RUNNING",
            "!define MUI_CUSTOMFUNCTION_GUIINIT",
            "!macro NSIS_HOOK_",
        ] {
            assert!(!UPGRADE.contains(taken), "{taken}");
            assert!(script(Warning::default()).contains(taken), "{taken}");
        }
    }

    #[test]
    fn only_writes_changes() {
        let dir = std::env::temp_dir().join(format!("kit-installer-{}", std::process::id()));
        let path = dir.join("gen/installer.nsh");
        write(&path, Warning::default()).unwrap();
        let first = fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        write(&path, Warning::default()).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), first);
        let changed = Warning {
            zh: "变了",
            ..Default::default()
        };
        write(&path, changed).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("变了"));
        fs::remove_dir_all(dir).unwrap();
    }
}
