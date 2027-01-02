# desktop-kit

在 [xiaofany.com](https://xiaofany.com) 上发布的 Rust / Tauri 软件共用的小模块。只放逻辑，不放界面和各软件自己的规则；模块之间互不依赖，用哪个引用哪个。

| 模块 | 内容 |
| --- | --- |
| [kit-update](kit-update) | 按顺序查更新地址，下载失败时换备用地址，核对签名 |
| [kit-license](kit-license) | 验证授权文件，算设备标识，拼授权请求，读懂回答 |
| [kit-feedback](kit-feedback) | 检查反馈内容，拼请求，读懂回答 |
| [kit-installer](kit-installer) | Windows 安装程序的脚本：装过的直接覆盖，不用再选卸载和目录 |

## 引用

在软件的 `Cargo.toml` 里写上仓库地址，固定到一个提交：

```toml
kit-update = { git = "https://github.com/seansongx/desktop-kit", rev = "<提交号>" }
```

模块改了不会影响已经引用的软件，换了 `rev` 才会用上新的。

## 约定

- 两款软件真的在用才放进来。
- 仓库是公开的，不放密钥。
- 测试在 GitHub Actions 里跑，本地用 `cargo test`。
