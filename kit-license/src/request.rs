//! 四个授权接口的请求。只拼内容，由软件自己发。

use std::fmt;

use serde_json::{json, Value};

/// 软件和系统的信息。除了 `product`，都只用来在官网后台显示，空着就不带。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct App {
    /// 官网上的 slug。
    pub product: String,
    pub version: String,
    pub os_version: String,
    pub device_name: String,
}

/// 要用 POST 发出去的请求，内容是 JSON。
///
/// 里面有激活码或授权文件，所以 `Debug` 只显示地址。
#[derive(Clone, PartialEq)]
pub struct Request {
    /// 接在官网地址后面，以 `/` 开头。
    pub path: &'static str,
    pub body: Value,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl App {
    /// 用激活码激活。`code` 可以直接给用户输入的，会先用 [`clean_code`] 整理；
    /// 里面没有激活码时是 `None`。
    pub fn activate(&self, device_id: &str, code: &str) -> Option<Request> {
        let code = clean_code(code);
        if code.is_empty() {
            return None;
        }
        let mut body = self.with_device(device_id);
        body["code"] = code.into();
        Some(Request {
            path: "/api/v1/licenses/activate",
            body,
        })
    }

    /// 开始试用。同一台设备再次申请，得到的是同一个到期时间。
    pub fn trial(&self, device_id: &str) -> Request {
        Request {
            path: "/api/v1/licenses/trial",
            body: self.with_device(device_id),
        }
    }

    /// 续期。过期的授权文件也可以，试用的也用它。
    pub fn refresh(&self, license: &str) -> Request {
        let mut body = self.info();
        body["license"] = license.into();
        Request {
            path: "/api/v1/licenses/refresh",
            body,
        }
    }

    /// 解绑本机。
    pub fn deactivate(&self, license: &str) -> Request {
        Request {
            path: "/api/v1/licenses/deactivate",
            body: json!({ "product": self.product, "license": license }),
        }
    }

    fn with_device(&self, device_id: &str) -> Value {
        let mut body = self.info();
        body["deviceId"] = device_id.into();
        body
    }

    fn info(&self) -> Value {
        let mut body = json!({ "product": self.product, "platform": std::env::consts::OS });
        for (name, value) in [
            ("appVersion", &self.version),
            ("osVersion", &self.os_version),
            ("deviceName", &self.device_name),
        ] {
            let value = value.trim();
            if !value.is_empty() {
                body[name] = value.into();
            }
        }
        body
    }
}

/// 整理激活码：从聊天里复制来的常带着空格、换行、全角字符和“激活码：”这样的字。
pub fn clean_code(code: &str) -> String {
    code.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            c => c,
        })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}
