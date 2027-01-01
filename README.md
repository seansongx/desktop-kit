# xiaofany-kit

在 [xiaofany.com](https://xiaofany.com) 上发布的 Rust / Tauri 软件共用的小模块。只放逻辑，不放界面和各软件自己的规则；模块之间互不依赖，用哪个引用哪个。

| 模块 | 内容 |
| --- | --- |
| [xiaofany-update](xiaofany-update) | 按顺序查更新地址，下载失败时换备用地址，核对签名 |

## 引用

在软件的 `Cargo.toml` 里写上仓库地址，固定到一个提交：

```toml
xiaofany-update = { git = "https://github.com/seansongx/xiaofany-kit", rev = "<提交号>" }
```

模块改了不会影响已经引用的软件，换了 `rev` 才会用上新的。

## 约定

- 两款软件真的在用才放进来。
- 仓库是公开的，不放密钥。
- 测试在 GitHub Actions 里跑，本地用 `cargo test`。
