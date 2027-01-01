use kit_license::{clean_code, read_done, read_issued, App, Code, Failure, Issued};
use serde_json::json;

const DEVICE: &str = "cVNTbITCrg-YbmT369q0p3WgsNxhM8FUut8YcLmcFoo";

fn app() -> App {
    App {
        product: "lubobao".into(),
        version: "1.2.3".into(),
        os_version: "Windows 11 25H2 (26300)".into(),
        device_name: " 书房 ".into(),
    }
}

#[test]
fn sends_what_the_server_expects() {
    let os = std::env::consts::OS;
    let activate = app().activate(DEVICE, " ABCDE-12345 ").unwrap();
    assert_eq!(activate.path, "/api/v1/licenses/activate");
    assert_eq!(
        activate.body,
        json!({
            "product": "lubobao", "code": "ABCDE-12345", "deviceId": DEVICE, "platform": os,
            "appVersion": "1.2.3", "osVersion": "Windows 11 25H2 (26300)", "deviceName": "书房",
        })
    );

    let trial = app().trial(DEVICE);
    assert_eq!(trial.path, "/api/v1/licenses/trial");
    assert_eq!(trial.body["deviceId"], DEVICE);
    assert!(trial.body.get("code").is_none());

    // 设备标识在授权文件里，续期和解绑不用再带
    let refresh = app().refresh("a.b");
    assert_eq!(refresh.path, "/api/v1/licenses/refresh");
    assert_eq!(refresh.body["license"], "a.b");
    assert_eq!(refresh.body["appVersion"], "1.2.3");
    assert!(refresh.body.get("deviceId").is_none());

    let deactivate = app().deactivate("a.b");
    assert_eq!(deactivate.path, "/api/v1/licenses/deactivate");
    assert_eq!(
        deactivate.body,
        json!({ "product": "lubobao", "license": "a.b" })
    );
}

#[test]
fn leaves_out_what_is_unknown() {
    let app = App {
        product: "dadanbao".into(),
        ..App::default()
    };
    assert_eq!(
        app.trial(DEVICE).body,
        json!({ "product": "dadanbao", "platform": std::env::consts::OS, "deviceId": DEVICE })
    );
}

#[test]
fn cleans_up_pasted_codes() {
    for pasted in [
        "ABCDE-12345",
        "激活码：ABCDE-12345\r\n",
        " ABCDE - 12345 ",
        "ＡＢＣＤＥ－１２３４５",
    ] {
        assert_eq!(clean_code(pasted), "ABCDE-12345", "{pasted}");
    }
    assert_eq!(app().activate(DEVICE, " 激活码： "), None);
}

#[test]
fn secrets_stay_out_of_debug_output() {
    let request = app().activate(DEVICE, "ABCDE-12345").unwrap();
    assert!(!format!("{request:?}").contains("ABCDE"));
    let issued = read_issued(200, br#"{"license":"SECRET.x"}"#).unwrap();
    assert!(!format!("{issued:?}").contains("SECRET"));
    let failure = read_done(
        404,
        r#"{"code":"invalid_code","error":"ABCDE 不对"}"#.as_bytes(),
    );
    assert!(!failure.unwrap_err().to_string().contains("ABCDE"));
}

#[test]
fn reads_issued_licenses() {
    // 接口参考里的例子
    let body = r#"{"license":"a.b","kind":"license","expiresAt":"2027-01-25T22:14:18.000Z",
        "updatesUntil":null,"refreshAfter":86400,"codeTail":"S4EY5","maxDevices":3,"devices":1}"#;
    assert_eq!(
        read_issued(200, body.as_bytes()),
        Ok(Issued {
            license: "a.b".into(),
            refresh_after: Some(86400),
            devices: Some(1)
        })
    );
    let trial = read_issued(200, br#"{"license":"a.b","trialDays":7}"#).unwrap();
    assert_eq!((trial.refresh_after, trial.devices), (None, None));
}

#[test]
fn only_four_answers_end_a_license() {
    for (status, code, expected, ends) in [
        (403, "license_revoked", Code::LicenseRevoked, true),
        (403, "device_unbound", Code::DeviceUnbound, true),
        (401, "invalid_license", Code::InvalidLicense, true),
        (404, "invalid_code", Code::InvalidCode, false),
        (409, "wrong_product", Code::WrongProduct, false),
        (409, "device_limit", Code::DeviceLimit, false),
        (403, "trial_unavailable", Code::TrialUnavailable, false),
        (403, "trial_expired", Code::TrialExpired, true),
        (404, "product_not_found", Code::ProductNotFound, false),
        (
            403,
            "something_new",
            Code::Other("something_new".into()),
            false,
        ),
    ] {
        let body = json!({ "code": code, "error": "说明" }).to_string();
        let failure = read_issued(status, body.as_bytes()).unwrap_err();
        assert_eq!(failure.ends_license(), ends, "{code}");
        assert_eq!(expected.as_str(), code);
        assert_eq!(
            failure,
            Failure::Rejected {
                code: expected,
                message: "说明".into()
            }
        );
    }
}

#[test]
fn trouble_on_the_way_never_ends_a_license() {
    let revoked = r#"{"error":"x","code":"license_revoked"}"#;
    for (status, body) in [
        (200, "<!DOCTYPE html>"),
        (200, "{}"),
        (200, r#"{"license":""}"#),
        (200, revoked),
        (302, ""),
        (400, r#"{"error":"请求参数无效","issues":[]}"#),
        (403, "<html>"),
        (403, r#"{"code":"Not A Code"}"#),
        (404, "[]"),
        (500, "{}"),
        (500, revoked),
        (503, r#"{"error":"x","code":"licensing_unavailable"}"#),
    ] {
        for failure in [
            read_issued(status, body.as_bytes()).unwrap_err(),
            read_done(status, body.as_bytes()).unwrap_err(),
        ] {
            assert_eq!(failure, Failure::Unavailable { status }, "{status} {body}");
            assert!(!failure.ends_license());
        }
    }
    for body in [revoked, "Too Many Requests"] {
        let failure = read_issued(429, body.as_bytes()).unwrap_err();
        assert_eq!(failure, Failure::TooMany);
        assert!(!failure.ends_license());
    }
}

#[test]
fn deactivation_needs_a_real_ok() {
    assert_eq!(read_done(200, br#"{"ok":true}"#), Ok(()));
    assert!(read_done(200, br#"{"ok":false}"#).is_err());
}
