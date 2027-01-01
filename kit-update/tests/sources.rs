//! 用模拟的 Tauri 和本机假服务器，跑插件真实的检查、下载和验签。

use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use kit_update::{check, download, is_site, verify, Error, ErrorKind, Options, Package, Progress};
use tauri::{test::MockRuntime, Url};

/// 只用于测试的公钥，私钥没有保存。
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEIxRTc3NkU1OEE3NEJEQzAKUldUQXZYU0s1WGJuc1N3MFduRHhOZjY5NU5nM1V0UVpJZnc1cHoxeFZ3aDZFSHNTUWI4WEFtNjYK";
const PACKAGE: &[u8] = b"lubobao test update package 99.0.0\n";
/// `tauri signer sign --app-version 99.0.0` 对 [`PACKAGE`] 的签名。
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUQXZYU0s1WGJuc1M0aW45alhxWDV0U2VIeUZMREVuNjlQL3R6emd5SFh3MGsvUEVuQnFJdE96czRvMlk5d09HMU1Cc0FhdlRtLzMvU3BFRkFNQzllZHgyOEhrNTl3aWdjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1NDYzMTI0CWZpbGU6cGtnLmJpbgl2ZXJzaW9uOjk5LjAuMApqTEtKYXUxWjhueCtoRTN4VzhES1U5YXZ1MFdXNHpiSWYvMmlZaHZQeC9abG9mS3BrdjRkUWtNcitxZ1E5MEV0WkUveUludEFBYVlmdDBTT0V6bHpCZz09Cg==";

/// 每次都回同样内容的本机服务器；`None` 是连上以后不回话。
struct Server {
    url: Url,
    /// 收到的请求头，小写。
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(response: Option<Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/update", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(size) => request.extend_from_slice(&chunk[..size]),
                    }
                }
                let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
                seen.lock().unwrap().push(request);
                match &response {
                    Some(response) => {
                        let _ = stream.write_all(response);
                    }
                    None => std::thread::sleep(Duration::from_secs(10)),
                }
            }
        });
        Self {
            url: Url::parse(&url).unwrap(),
            requests,
        }
    }

    fn reply(status: &str, body: &[u8]) -> Self {
        Self::start(Some(http(status, body)))
    }

    /// 宣布 `version`，安装包从 `package` 下载。
    fn release(version: &str, package: &Server) -> Self {
        let entry = serde_json::json!({
            "signature": SIGNATURE,
            "url": format!("{}/app_{version}_x64-setup.exe", package.url),
        });
        let body = serde_json::json!({
            "version": version,
            "notes": "- 修复",
            "pub_date": "2027-01-01T08:00:00Z",
            "mandatory": true,
            "platforms": {
                "windows-x86_64": entry,
                "darwin-aarch64": entry,
                "darwin-x86_64": entry,
                "linux-x86_64": entry,
            },
        });
        Self::reply("200 OK", body.to_string().as_bytes())
    }

    fn requests(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    /// 有没有收到过这段请求头。
    fn saw(&self, text: &str) -> bool {
        let requests = self.requests.lock().unwrap();
        requests.iter().any(|request| request.contains(text))
    }
}

fn http(status: &str, body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    response
}

fn app(require_signed_version: bool) -> tauri::App<MockRuntime> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({
            "pubkey": PUBKEY,
            "requireSignedVersion": require_signed_version,
            // 本机测试服务器是 http；正式构建的插件只认 https 的更新地址。
            "dangerousInsecureTransportProtocol": true,
        }),
    );
    tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap()
}

fn options(servers: &[&Server]) -> Options {
    let endpoints = servers.iter().map(|server| server.url.clone()).collect();
    Options {
        check_timeout: Duration::from_secs(2),
        allow_http: true,
        ..Options::new(endpoints)
    }
}

/// 查到的版本；出错时是错误类型。
fn check_version(servers: &[&Server]) -> Result<Option<String>, ErrorKind> {
    let app = app(true);
    tauri::async_runtime::block_on(check(app.handle(), &options(servers)))
        .map(|found| found.map(|found| found.version().to_owned()))
        .map_err(|error| error.kind)
}

fn fetch(options: &Options) -> (Result<Package, Error>, Vec<Progress>) {
    let app = app(true);
    tauri::async_runtime::block_on(async {
        let found = check(app.handle(), options).await.unwrap().unwrap();
        let mut progress = Vec::new();
        let result = download(app.handle(), options, &found, |p| progress.push(p)).await;
        (result, progress)
    })
}

#[test]
fn the_first_answer_wins() {
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &package);
    let github = Server::release("99.0.1", &package);
    let app = app(true);
    let found = tauri::async_runtime::block_on(check(app.handle(), &options(&[&site, &github])))
        .unwrap()
        .unwrap();
    assert_eq!(found.version(), "99.0.0");
    assert_eq!(found.notes(), "- 修复");
    assert_eq!(found.published_at(), "2027-01-01T08:00:00Z");
    assert_eq!(found.published_unix(), Some(1_798_790_400));
    assert_eq!(found.signature(), SIGNATURE);
    assert!(found.mandatory());
    assert_eq!(found.file_name(), "app_99.0.0_x64-setup.exe");
    assert_eq!(github.requests(), 0);
}

#[test]
fn no_update_is_an_answer() {
    let site = Server::reply("204 No Content", b"");
    let github = Server::release("99.0.0", &site);
    assert_eq!(check_version(&[&site, &github]), Ok(None));
    assert_eq!(github.requests(), 0);
}

#[test]
fn broken_sources_are_skipped() {
    let package = Server::reply("200 OK", PACKAGE);
    let github = Server::release("99.0.0", &package);
    let unlisted = Server::reply("404 Not Found", b"");
    let garbage = Server::reply("200 OK", b"<html>");
    let silent = Server::start(None);
    let started = Instant::now();
    for broken in [&unlisted, &garbage, &silent] {
        assert_eq!(
            check_version(&[broken, &github]),
            Ok(Some("99.0.0".to_owned()))
        );
        assert_eq!(broken.requests(), 1);
    }
    assert!(started.elapsed() < Duration::from_secs(9));
}

#[test]
fn fails_when_every_source_is_down() {
    let first = Server::reply("500 Internal Server Error", b"");
    let second = Server::reply("404 Not Found", b"");
    assert_eq!(check_version(&[&first, &second]), Err(ErrorKind::Network));
    assert_eq!(second.requests(), 1);
    assert_eq!(check_version(&[]), Err(ErrorKind::NotConfigured));
}

#[test]
fn refuses_to_run_without_signed_versions() {
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &package);
    let app = app(false);
    let result = tauri::async_runtime::block_on(check(app.handle(), &options(&[&site])));
    assert_eq!(result.err().unwrap().kind, ErrorKind::NotConfigured);
    assert_eq!(site.requests(), 0);
}

#[test]
fn downloads_the_same_version_from_the_next_source() {
    let mut cut = http("200 OK", PACKAGE);
    cut.truncate(cut.len() - 10);
    for broken in [http("500 Internal Server Error", b""), cut] {
        let cdn = Server::start(Some(broken));
        let mirror = Server::reply("200 OK", PACKAGE);
        let site = Server::release("99.0.0", &cdn);
        let github = Server::release("99.0.0", &mirror);
        let (result, progress) = fetch(&options(&[&site, &github]));
        let package = result.unwrap();
        assert_eq!(package.bytes, PACKAGE);
        assert_eq!(package.version, "99.0.0");
        verify(PUBKEY, &package.version, &package.bytes, &package.signature).unwrap();
        let switched = progress.iter().position(|p| p.fallback).unwrap();
        assert_eq!(progress[switched].downloaded, 0);
        assert_eq!(progress.last().unwrap().downloaded, PACKAGE.len() as u64);
    }
}

#[test]
fn never_switches_to_another_version() {
    let cdn = Server::reply("500 Internal Server Error", b"");
    let mirror = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &cdn);
    let github = Server::release("99.0.1", &mirror);
    let (result, _) = fetch(&options(&[&site, &github]));
    assert_eq!(result.unwrap_err().kind, ErrorKind::Network);
    assert_eq!(github.requests(), 1);
    assert_eq!(mirror.requests(), 0);
}

#[test]
fn a_bad_signature_stops_the_update() {
    let tampered = Server::reply("200 OK", b"tampered");
    let good = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &tampered);
    let github = Server::release("99.0.0", &good);
    let (result, _) = fetch(&options(&[&site, &github]));
    assert_eq!(result.unwrap_err().kind, ErrorKind::Signature);
    assert_eq!(good.requests(), 0);
}

#[test]
fn an_old_package_cannot_pose_as_a_new_version() {
    // 安装包和签名都是真的 99.0.0，清单却说是 99.0.5。
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.5", &package);
    let (result, _) = fetch(&options(&[&site]));
    assert_eq!(result.unwrap_err().kind, ErrorKind::Signature);
}

#[test]
fn plain_http_downloads_are_refused() {
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &package);
    let mut options = options(&[&site]);
    options.allow_http = false;
    let (result, _) = fetch(&options);
    assert!(result.is_err());
    assert_eq!(package.requests(), 0);
}

#[test]
fn saved_packages_are_checked_again() {
    verify(PUBKEY, "99.0.0", PACKAGE, SIGNATURE).unwrap();
    for (version, bytes, signature) in [
        ("99.0.1", PACKAGE, SIGNATURE),
        ("99.0.0", b"tampered".as_slice(), SIGNATURE),
        ("99.0.0", PACKAGE, "not-a-signature"),
    ] {
        let error = verify(PUBKEY, version, bytes, signature).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Signature);
    }
}

#[test]
fn a_package_changed_after_download_is_refused() {
    let server = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &server);
    let (app, options) = (app(true), options(&[&site]));
    let found = tauri::async_runtime::block_on(check(app.handle(), &options));
    let found = found.unwrap().unwrap();
    let package = download(app.handle(), &options, &found, |_| {});
    let mut package = tauri::async_runtime::block_on(package).unwrap();
    found.verify(&package).unwrap();
    package.bytes.push(0);
    for result in [found.verify(&package), found.install(&package)] {
        assert_eq!(result.unwrap_err().kind, ErrorKind::Signature);
    }
}

#[test]
fn the_client_id_stays_with_the_update_endpoint() {
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &package);
    let mut options = options(&[&site]);
    options.client_id = Some("0123456789abcdef".into());
    fetch(&options).0.unwrap();
    assert!(site.saw("x-client-id: 0123456789abcdef"));
    assert_eq!(package.requests(), 1);
    assert!(!package.saw("x-client-id"));

    // 正式使用时只有官网收得到，本机地址和别的网站一样收不到
    let elsewhere = Server::release("99.0.0", &package);
    options.endpoints = vec![elsewhere.url.clone()];
    options.allow_http = false;
    let app = app(true);
    tauri::async_runtime::block_on(check(app.handle(), &options)).unwrap();
    assert_eq!(elsewhere.requests(), 1);
    assert!(!elsewhere.saw("x-client-id"));
}

#[test]
fn lookalike_hosts_are_not_the_site() {
    for (url, expected) in [
        ("https://xiaofany.com/api/update", true),
        ("https://api.XIAOFANY.com./x", true),
        ("https://notxiaofany.com/x", false),
        ("https://xiaofany.com.evil.example/x", false),
        ("https://github.com/xiaofany.com", false),
        ("http://127.0.0.1/x", false),
    ] {
        assert_eq!(is_site(&Url::parse(url).unwrap()), expected, "{url}");
    }
}

#[test]
fn apps_can_add_their_own_settings() {
    let package = Server::reply("200 OK", PACKAGE);
    let site = Server::release("99.0.0", &package);
    let mut options = options(&[&site]);
    options.customize = Some(Arc::new(|builder| builder.pubkey("not-a-key")));
    assert_eq!(fetch(&options).0.unwrap_err().kind, ErrorKind::Signature);
}
