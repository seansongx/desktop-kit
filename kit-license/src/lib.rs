//! 授权里各软件都一样的部分：验证授权文件、算设备标识、拼请求、读懂回答。
//!
//! 不联网、不存文件，也不管试用和过期以后怎么限制，这些由软件自己决定。

mod device;
mod reply;
mod request;
mod token;

pub use device::{device_id, is_device_id, machine_id};
pub use reply::{read_done, read_issued, Code, Failure, Issued};
pub use request::{clean_code, App, Request};
pub use token::{verify, Invalid, Kind, License, PublicKey};
