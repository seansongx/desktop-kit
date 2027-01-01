//! 设备标识：系统机器码和软件的 slug 做 HMAC-SHA256。官网收不到机器码，不同软件之间也对不上。
//!
//! **算法不能改**，改了以后已经激活的用户会变成没激活，还会多占一个设备名额。

use base64::{prelude::BASE64_URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// 由机器码算出设备标识。首尾的空白不算。
///
/// 机器码取不到时，软件可以把一个随机值存在本地，当作机器码传进来；也可以不用这个函数，
/// 直接把随机值当设备标识（用 [`is_device_id`] 检查）。选定以后不能换。
pub fn device_id(product: &str, machine_id: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(format!("xiaofany:{product}").as_bytes())
        .expect("HMAC 的密钥多长都行");
    mac.update(machine_id.trim().as_bytes());
    BASE64_URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// 官网收不收这个设备标识：16–128 位的字母、数字、连字符或下划线。
pub fn is_device_id(id: &str) -> bool {
    (16..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// 系统的机器码。只用来算设备标识，不要写进日志，也不要发出去。
///
/// 取不到时返回原因。
pub fn machine_id() -> Result<String, String> {
    let id = read_machine_id()?;
    match id.trim() {
        "" => Err("机器码是空的".to_owned()),
        id => Ok(id.to_owned()),
    }
}

#[cfg(windows)]
fn read_machine_id() -> Result<String, String> {
    windows_registry::LOCAL_MACHINE
        .options()
        .read()
        .wow64_64()
        .open(r"SOFTWARE\Microsoft\Cryptography")
        .and_then(|key| key.get_string("MachineGuid"))
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn read_machine_id() -> Result<String, String> {
    let output = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-rd1", "-c", "IOPlatformExpertDevice"])
        .output()
        .map_err(|error| error.to_string())?;
    // "IOPlatformUUID" = "…"
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| line.contains("\"IOPlatformUUID\""))
        .and_then(|line| line.split('"').nth(3))
        .map(str::to_owned)
        .ok_or_else(|| "ioreg 里没有 IOPlatformUUID".to_owned())
}

#[cfg(target_os = "linux")]
fn read_machine_id() -> Result<String, String> {
    std::fs::read_to_string("/etc/machine-id").map_err(|error| error.to_string())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn read_machine_id() -> Result<String, String> {
    Err("不支持这个系统".to_owned())
}
