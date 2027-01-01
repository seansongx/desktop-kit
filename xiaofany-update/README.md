# xiaofany-update

Tauri 软件的更新模块：官网优先、GitHub 备用，只交出签名核对过的安装包。界面和安装方式由软件自己决定。

## 接入

1. 依赖里写上本模块和 `tauri-plugin-updater`。本模块没有替插件选加密库，软件要自己选，没选就连不上 https：

   ```toml
   # 用默认的 rustls
   tauri-plugin-updater = "2.14.1"
   # 或者用系统自带的
   tauri-plugin-updater = { version = "2.14.1", default-features = false, features = ["native-tls", "system-proxy"] }
   ```

2. 注册 `tauri_plugin_updater::Builder::new().build()`。
3. 在 `tauri.conf.json` 里写：

   ```json
   "plugins": {
     "updater": {
       "pubkey": "<公钥>",
       "requireSignedVersion": true,
       "endpoints": [
         "https://xiaofany.com/api/update/<slug>/tauri/{{target}}/{{arch}}/{{current_version}}",
         "<备用地址>"
       ]
     }
   }
   ```

   备用地址有两种：

   - 软件自己发 GitHub Releases：`https://github.com/<仓库>/releases/latest/download/latest.json`，每次发版要上传 `latest.json`。
   - 官网后台开了 GitHub 同步：`https://github.com/seansongx/releases/releases/download/<slug>-latest/latest.json`，由官网生成。

4. 给安装包签名时要带上版本号：`tauri signer sign --app-version <版本>`。
5. 调用 `check`、`download`。安装包存到电脑上、下次打开再装的，装之前用 `verify` 再核对一次。

## 要知道的

- 第一个给出答复的地址说了算。官网回答「没有更新」时不会再问 GitHub，这样撤回的版本不会从 GitHub 装上。
- 所以**软件在官网登记以后，每个版本都要发到官网**，只发 GitHub 的版本用户收不到。
- 官网上还没登记（404）时会用 GitHub。
