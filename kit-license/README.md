# kit-license

授权里各软件都一样的部分：验证授权文件、算设备标识、拼请求、读懂回答。接口见官网仓库的 `docs/接口参考.md`「授权」。

不联网、不存文件，也不管试用和过期以后怎么限制，这些由软件自己决定。

## 用法

```rust
// 设备标识
let machine = kit_license::machine_id(); // 取不到时用软件自己存的随机值
let device = kit_license::device_id("myapp", &machine?);

// 激活：软件自己用 POST 发 request.body
let app = kit_license::App { product: "myapp".into(), version: "1.0.0".into(), ..Default::default() };
let request = app.activate(&device, "用户输入的激活码").ok_or("请输入激活码")?;
let issued = kit_license::read_issued(status, &bytes)?;

// 验证过才存到本地，每次启动也要验证
let keys = [kit_license::PublicKey::parse("<官网后台的公钥>").unwrap()];
let license = kit_license::verify(&issued.license, &keys, "myapp", |id| id == device)?;
let usable = now < license.expires_at;
```

## 要知道的

- **设备标识的算法、软件取不到机器码时的做法，定了就不能改**，改了以后激活过的用户会变成没激活。
- 只有续期或解绑的 `Failure::ends_license()` 是 `true` 时，才能删本地的授权文件。断网、429、5xx 都不算；激活失败也不算，那说的是刚输入的激活码。
- `verify` 返回 `UnknownKey` 或 `Newer` 时也不要删，更新软件以后还能用。
- `verify` 不看过没过期。
- 只有某款软件才有的限额在 `License::extra` 里。
- 激活码、授权文件、机器码不要写进日志。
