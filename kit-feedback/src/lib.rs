//! 意见反馈：检查内容、拼请求、读懂回答。不联网，由软件自己发。

use std::fmt;

use serde_json::{json, Value};

/// 接在官网地址后面，用 POST 发，内容是 JSON。
pub const PATH: &str = "/api/v1/feedback";
/// 反馈内容最多几个字。
pub const CONTENT_MAX: usize = 1000;
/// 联系方式最多几个字。
pub const CONTACT_MAX: usize = 200;

/// 一条反馈。除了 `product` 和 `content`，空着就不带。
#[derive(Clone, Copy, Default)]
pub struct Feedback<'a> {
    /// 官网上的 slug。
    pub product: &'a str,
    pub content: &'a str,
    pub contact: &'a str,
    pub app_version: &'a str,
    pub os_version: &'a str,
    /// 本地的授权文件，官网用它对应到激活码。
    pub license: &'a str,
}

/// 填的内容不对，不用发。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    Empty,
    /// 超过 [`CONTENT_MAX`]。
    ContentTooLong,
    /// 超过 [`CONTACT_MAX`]。官网会截掉后面的，所以先拦下来。
    ContactTooLong,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("请输入反馈内容"),
            Self::ContentTooLong => write!(f, "反馈内容最多 {CONTENT_MAX} 字"),
            Self::ContactTooLong => write!(f, "联系方式最多 {CONTACT_MAX} 字"),
        }
    }
}

impl std::error::Error for Invalid {}

impl Feedback<'_> {
    /// 检查并得到要发的内容。
    pub fn body(&self) -> Result<Value, Invalid> {
        let (content, contact) = (clean(self.content), clean(self.contact));
        if content.is_empty() {
            return Err(Invalid::Empty);
        }
        if length(&content) > CONTENT_MAX {
            return Err(Invalid::ContentTooLong);
        }
        if length(&contact) > CONTACT_MAX {
            return Err(Invalid::ContactTooLong);
        }
        let mut body = json!({
            "product": self.product,
            "content": content,
            "platform": std::env::consts::OS,
        });
        for (name, value) in [
            ("contact", contact.as_str()),
            ("appVersion", self.app_version),
            ("osVersion", self.os_version),
            ("license", self.license),
        ] {
            if !value.is_empty() {
                body[name] = value.into();
            }
        }
        Ok(body)
    }
}

/// 官网存不了空字符。
fn clean(text: &str) -> String {
    text.replace('\0', "").trim().to_owned()
}

/// 官网按 UTF-16 数字数，一个表情算两个。
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// 没收下。写好的内容要留着；重发一样的，官网不会存成两条。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 太频繁，或者今天的次数用完了。`message` 是官网给的说明，可以直接给用户看，可能是空的。
    TooMany { message: String },
    /// 别的原因。`code` 是官网明确给的错误码，没有时是空的。
    Refused { status: u16, code: String },
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany { .. } => f.write_str("提交得太频繁"),
            Self::Refused { status, code } => write!(f, "没有收下，官网返回 {status} {code}"),
        }
    }
}

impl std::error::Error for Failure {}

/// 读官网的回答。有的网络要先登录，什么网址都返回 200，所以要看到官网的 `ok` 才算收下。
pub fn read_reply(status: u16, body: &[u8]) -> Result<(), Failure> {
    let reply: Value = serde_json::from_slice(body).unwrap_or_default();
    match status {
        200..=299 if reply["ok"] == true => Ok(()),
        429 => Err(Failure::TooMany {
            message: reply["error"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        }),
        _ => Err(Failure::Refused {
            status,
            code: match status {
                400..=499 => reply["code"].as_str().unwrap_or_default().to_owned(),
                _ => String::new(),
            },
        }),
    }
}
