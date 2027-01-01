//! 读懂官网的回答。
//!
//! 最要紧的是分清“官网明确说不行”和“这次没问成”：断网、超时、429、5xx、回的不是约定的
//! 内容，都不代表授权失效，本地的授权文件没过期就接着用。

use std::fmt;

use serde_json::Value;

/// 激活、续期、试用成功时的回答。
///
/// `license` 要先用 [`verify`](crate::verify) 验证，再存起来。
#[derive(Clone, PartialEq, Eq)]
pub struct Issued {
    pub license: String,
    /// 官网建议多少秒以后续期。
    pub refresh_after: Option<i64>,
    /// 这个激活码已经激活了几台设备，试用时没有。
    pub devices: Option<u32>,
}

impl fmt::Debug for Issued {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Issued")
            .field("refresh_after", &self.refresh_after)
            .field("devices", &self.devices)
            .finish_non_exhaustive()
    }
}

/// 没成。没连上的时候没有回答可读，由软件自己处理。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 官网明确说不行。`message` 是官网给的说明。
    Rejected { code: Code, message: String },
    /// 太频繁，稍后再试。
    TooMany,
    /// 官网出错，或者回的内容看不懂。不代表授权失效。
    Unavailable { status: u16 },
}

impl Failure {
    /// 续期或解绑时，官网是不是明确说本地的授权文件不能用了。**只有这时才能删掉它**。
    ///
    /// 激活和试用的回答不要看这个：激活时说“已作废”，指的是刚输入的激活码。
    pub fn ends_license(&self) -> bool {
        matches!(self, Self::Rejected { code, .. } if code.ends_license())
    }
}

/// 可以写进日志：不带官网给的说明，不能保证里面没有激活码。
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected { code, .. } => write!(f, "官网拒绝了：{}", code.as_str()),
            Self::TooMany => f.write_str("太频繁，官网返回 429"),
            Self::Unavailable { status } => write!(f, "官网的回答不能用，状态码 {status}"),
        }
    }
}

impl std::error::Error for Failure {}

/// 官网的错误码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Code {
    /// 激活码不对。
    InvalidCode,
    /// 激活码是别的软件的。
    WrongProduct,
    /// 激活的设备数满了。
    DeviceLimit,
    /// 激活码作废了。
    LicenseRevoked,
    /// 这台设备被解绑了。
    DeviceUnbound,
    /// 官网不认这个授权文件。
    InvalidLicense,
    /// 这款软件没有试用。
    TrialUnavailable,
    /// 试用到期了。
    TrialExpired,
    /// 软件不存在，或者没有开通授权。
    ProductNotFound,
    /// 这个版本不认识的。
    Other(String),
}

impl Code {
    fn parse(text: &str) -> Option<Self> {
        let known = text.len() <= 40
            && !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
        known.then(|| match text {
            "invalid_code" => Self::InvalidCode,
            "wrong_product" => Self::WrongProduct,
            "device_limit" => Self::DeviceLimit,
            "license_revoked" => Self::LicenseRevoked,
            "device_unbound" => Self::DeviceUnbound,
            "invalid_license" => Self::InvalidLicense,
            "trial_unavailable" => Self::TrialUnavailable,
            "trial_expired" => Self::TrialExpired,
            "product_not_found" => Self::ProductNotFound,
            other => Self::Other(other.to_owned()),
        })
    }

    /// 官网接口里的写法。
    pub fn as_str(&self) -> &str {
        match self {
            Self::InvalidCode => "invalid_code",
            Self::WrongProduct => "wrong_product",
            Self::DeviceLimit => "device_limit",
            Self::LicenseRevoked => "license_revoked",
            Self::DeviceUnbound => "device_unbound",
            Self::InvalidLicense => "invalid_license",
            Self::TrialUnavailable => "trial_unavailable",
            Self::TrialExpired => "trial_expired",
            Self::ProductNotFound => "product_not_found",
            Self::Other(code) => code,
        }
    }

    fn ends_license(&self) -> bool {
        matches!(
            self,
            Self::LicenseRevoked | Self::DeviceUnbound | Self::InvalidLicense | Self::TrialExpired
        )
    }
}

/// 读激活、续期、试用的回答。
pub fn read_issued(status: u16, body: &[u8]) -> Result<Issued, Failure> {
    let reply = read(status, body)?;
    let license = reply["license"]
        .as_str()
        .filter(|license| !license.is_empty())
        .ok_or(Failure::Unavailable { status })?;
    Ok(Issued {
        license: license.to_owned(),
        refresh_after: reply["refreshAfter"].as_i64(),
        devices: reply["devices"].as_u64().and_then(|n| n.try_into().ok()),
    })
}

/// 读解绑的回答。有的网络要先登录，什么网址都返回 200，所以要看到官网的 `ok` 才算。
pub fn read_done(status: u16, body: &[u8]) -> Result<(), Failure> {
    if read(status, body)?["ok"] == true {
        Ok(())
    } else {
        Err(Failure::Unavailable { status })
    }
}

fn read(status: u16, body: &[u8]) -> Result<Value, Failure> {
    let reply = serde_json::from_slice::<Value>(body).ok();
    match (status, reply) {
        (200..=299, Some(reply)) => Ok(reply),
        (429, _) => Err(Failure::TooMany),
        (400..=499, Some(reply)) => match reply["code"].as_str().and_then(Code::parse) {
            Some(code) => Err(Failure::Rejected {
                code,
                message: reply["error"]
                    .as_str()
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            }),
            None => Err(Failure::Unavailable { status }),
        },
        _ => Err(Failure::Unavailable { status }),
    }
}
