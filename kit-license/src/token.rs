//! 授权文件：`第一段.第二段`。第一段是 base64url 的 JSON，第二段是对第一段字符本身的
//! Ed25519 签名。

use std::fmt;

use base64::{
    alphabet,
    engine::{general_purpose::STANDARD, DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    Engine as _,
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

const URL_SAFE: GeneralPurpose = GeneralPurpose::new(
    &alphabet::URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// 一把验签公钥。
#[derive(Debug, Clone)]
pub struct PublicKey {
    kid: String,
    key: VerifyingKey,
}

impl PublicKey {
    /// 从官网后台显示的 base64 公钥（32 字节）得到，格式不对时是 `None`。
    pub fn parse(text: &str) -> Option<Self> {
        let raw = <[u8; 32]>::try_from(STANDARD.decode(text.trim()).ok()?).ok()?;
        let kid = Sha256::digest(raw)[..4]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let key = VerifyingKey::from_bytes(&raw).ok()?;
        Some(Self { kid, key })
    }

    /// 编号：公钥 SHA-256 的前 8 位十六进制，授权文件用它指明是哪把签的。
    pub fn kid(&self) -> &str {
        &self.kid
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 用激活码激活的正式授权。
    License,
    Trial,
}

/// 验证过的授权文件。时间都是 Unix 秒。
///
/// **验证通过不代表没过期**，要自己看 [`expires_at`](Self::expires_at)。
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct License {
    pub kind: Kind,
    /// 签发给哪台设备。
    pub device: String,
    #[serde(rename = "iat")]
    pub issued_at: i64,
    #[serde(rename = "exp")]
    pub expires_at: i64,
    /// 更新有效期，没有表示不限。在这之前发布的版本都能一直用。
    #[serde(rename = "updatesUntil")]
    pub updates_until: Option<i64>,
    /// 激活码的编号。
    #[serde(rename = "lid")]
    pub id: Option<String>,
    /// 激活码的最后一组，显示用。
    #[serde(rename = "tail")]
    pub code_tail: Option<String>,
    #[serde(rename = "maxDevices")]
    pub max_devices: Option<u32>,
    /// 其余的内容，例如只有某款软件才有的限额。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 授权文件为什么不能用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    /// 内容坏了。
    Malformed,
    /// 没有这个编号的公钥：多半是官网换了密钥。**不要删文件，也不要用试用的盖掉它**，
    /// 更新软件以后还能用。
    UnknownKey,
    /// 签名不对。
    Signature,
    /// 签名是对的，但格式比这个版本新。和 [`UnknownKey`](Self::UnknownKey) 一样，不要删。
    Newer,
    /// 是别的软件的。
    OtherProduct,
    /// 是别的设备的，例如复制了数据目录。
    OtherDevice,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "授权文件坏了",
            Self::UnknownKey => "没有对应的验签公钥",
            Self::Signature => "授权文件的签名不对",
            Self::Newer => "授权文件的格式比这个版本新",
            Self::OtherProduct => "是别的软件的授权文件",
            Self::OtherDevice => "是别的设备的授权文件",
        })
    }
}

impl std::error::Error for Invalid {}

/// 验证签名，并核对软件和设备。不看过没过期。
///
/// `is_this_device` 收到授权文件里的设备标识，回答是不是本机。一般直接比较；
/// 机器码一时取不到时怎么算，由软件决定。
pub fn verify(
    token: &str,
    keys: &[PublicKey],
    product: &str,
    is_this_device: impl FnOnce(&str) -> bool,
) -> Result<License, Invalid> {
    let (body, signature) = token.split_once('.').ok_or(Invalid::Malformed)?;
    let mut content: Map<String, Value> = URL_SAFE
        .decode(body)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or(Invalid::Malformed)?;
    let signature = URL_SAFE
        .decode(signature)
        .ok()
        .and_then(|bytes| Signature::from_slice(&bytes).ok())
        .ok_or(Invalid::Malformed)?;

    let kid = content
        .get("kid")
        .and_then(Value::as_str)
        .ok_or(Invalid::Malformed)?;
    let key = keys
        .iter()
        .find(|key| key.kid == kid)
        .ok_or(Invalid::UnknownKey)?;
    key.key
        .verify_strict(body.as_bytes(), &signature)
        .map_err(|_| Invalid::Signature)?;

    // 到这里内容可信。读不懂只能是格式比这个版本新
    if content.get("v").and_then(Value::as_u64) != Some(1) {
        return Err(Invalid::Newer);
    }
    if content.get("product").and_then(Value::as_str) != Some(product) {
        return Err(Invalid::OtherProduct);
    }
    for known in ["v", "kid", "product"] {
        content.remove(known);
    }
    let license: License =
        serde_json::from_value(Value::Object(content)).map_err(|_| Invalid::Newer)?;
    if !is_this_device(&license.device) {
        return Err(Invalid::OtherDevice);
    }
    Ok(license)
}
