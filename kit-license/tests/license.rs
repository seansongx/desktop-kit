//! 两份样本都由官网的签发代码（`src/lib/license-token.ts`）生成，密钥只用于测试：
//! `lubobao.json` 是录播宝一直在用的那份，`site.json` 是打单宝的情况和以后可能出现的新格式。

use kit_license::{device_id, is_device_id, machine_id, verify, Invalid, Kind, License, PublicKey};
use serde_json::Value;

struct Samples(Value);

impl Samples {
    fn lubobao() -> Self {
        Self(serde_json::from_str(include_str!("fixtures/lubobao.json")).unwrap())
    }

    fn site() -> Self {
        Self(serde_json::from_str(include_str!("fixtures/site.json")).unwrap())
    }

    fn get(&self, name: &str) -> &str {
        self.0[name].as_str().unwrap()
    }

    fn keys(&self) -> Vec<PublicKey> {
        vec![PublicKey::parse(self.get("publicKey")).unwrap()]
    }

    fn check(&self, product: &str, token: &str) -> Result<License, Invalid> {
        let device = self.get("device");
        verify(token, &self.keys(), product, |id| id == device)
    }
}

#[test]
fn key_ids_match_the_server() {
    for samples in [Samples::lubobao(), Samples::site()] {
        assert_eq!(samples.keys()[0].kid(), samples.get("kid"));
    }
    // 官网现在用的公钥，本来就是公开的
    let live = PublicKey::parse(" HLbXZkkIN5hXfVoH3soSI1cSsIZcyurWqUd4eE2cowU=\n").unwrap();
    assert_eq!(live.kid(), "cbda821e");
    for bad in ["", "c2hvcnQ=", "不是 base64"] {
        assert!(PublicKey::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn device_ids_never_change() {
    // 激活过的用户靠它认出来。这里的值变了，就是算法改坏了
    let (lubobao, site) = (Samples::lubobao(), Samples::site());
    assert_eq!(
        device_id("lubobao", lubobao.get("machine")),
        lubobao.get("device")
    );
    assert_eq!(
        device_id("dadanbao", site.get("machine")),
        site.get("device")
    );
    // 录播宝取不到机器码时，用存下来的随机值算
    assert_eq!(
        device_id("lubobao", site.get("seed")),
        site.get("seedDevice")
    );
    assert_eq!(
        device_id("lubobao", &format!(" {}\r\n", lubobao.get("machine"))),
        lubobao.get("device")
    );
    assert_ne!(
        device_id("other", lubobao.get("machine")),
        lubobao.get("device")
    );
    assert!(is_device_id(lubobao.get("device")));
}

#[test]
fn device_ids_are_checked_like_the_server_does() {
    assert!(is_device_id(&"a".repeat(16)));
    assert!(is_device_id(&"-_Z9".repeat(32)));
    for bad in [
        "".to_owned(),
        "a".repeat(15),
        "a".repeat(129),
        "有中文的设备标识也不行".to_owned(),
        "0123456789abcdef ".to_owned(),
    ] {
        assert!(!is_device_id(&bad), "{bad}");
    }
}

#[test]
fn this_computer_has_a_machine_id() {
    let id = machine_id().unwrap();
    assert!(!id.is_empty());
    assert_eq!(id, id.trim());
    assert_eq!(machine_id().unwrap(), id);
    assert!(!device_id("lubobao", &id).contains(&id));
}

#[test]
fn reads_what_lubobao_reads() {
    let samples = Samples::lubobao();
    let check = |name| samples.check("lubobao", samples.get(name));

    let license = check("license").unwrap();
    assert_eq!(license.kind, Kind::License);
    assert_eq!(license.device, samples.get("device"));
    assert_eq!(license.issued_at, 1_800_000_000);
    assert_eq!(license.expires_at, 1_802_592_000);
    assert_eq!(license.id.as_deref(), Some("0198-test"));
    assert_eq!(license.code_tail.as_deref(), Some("3VDR0"));
    assert_eq!(license.max_devices, Some(3));
    assert_eq!(license.updates_until, None);
    assert!(license.extra.is_empty());

    let trial = check("trial").unwrap();
    assert_eq!(trial.kind, Kind::Trial);
    assert_eq!(trial.code_tail, None);

    let entitled = check("entitled").unwrap();
    assert_eq!(entitled.updates_until, Some(1_830_000_000));
    assert_eq!(entitled.extra["maxRooms"], 10);

    assert_eq!(check("otherProduct"), Err(Invalid::OtherProduct));
    assert_eq!(check("otherDevice"), Err(Invalid::OtherDevice));
    assert_eq!(check("otherKey"), Err(Invalid::UnknownKey));
}

#[test]
fn reads_what_dadanbao_reads() {
    let samples = Samples::site();
    let check = |name| samples.check("dadanbao", samples.get(name));
    assert_eq!(check("license").unwrap().updates_until, None);
    assert_eq!(check("updates").unwrap().updates_until, Some(1_830_000_000));
    assert_eq!(check("trial").unwrap().kind, Kind::Trial);
    assert_eq!(check("randomDevice"), Err(Invalid::OtherDevice));
}

#[test]
fn the_app_decides_which_device_ids_are_its_own() {
    let samples = Samples::site();
    let verify = |name, accepts: &dyn Fn(&str) -> bool| {
        verify(samples.get(name), &samples.keys(), "dadanbao", accepts).is_ok()
    };
    // 打单宝用过随机值以后，随机的和算出来的都认
    let random = "a-random-device-id_0123456789";
    let derived = samples.get("device");
    let both = |id: &str| id == random || id == derived;
    assert!(verify("randomDevice", &both));
    assert!(verify("license", &both));
    // 机器码一时取不到，没法核对，都认
    assert!(verify("license", &|_| true));
    assert!(!verify("license", &|_| false));
}

#[test]
fn newer_formats_are_not_mistaken_for_damage() {
    let samples = Samples::site();
    let check = |name| samples.check("dadanbao", samples.get(name));
    assert_eq!(check("extra").unwrap().extra["maxPrinters"], 2);
    assert_eq!(check("newVersion"), Err(Invalid::Newer));
    assert_eq!(check("newKind"), Err(Invalid::Newer));
}

#[test]
fn rejects_altered_tokens() {
    let samples = Samples::lubobao();
    let token = samples.get("license");
    let (body, signature) = token.split_once('.').unwrap();
    let (other_body, other_signature) = samples.get("entitled").split_once('.').unwrap();
    for (bad, reason) in [
        (String::new(), Invalid::Malformed),
        (body.to_owned(), Invalid::Malformed),
        (format!("{body}."), Invalid::Malformed),
        (format!("{body}.{signature}.x"), Invalid::Malformed),
        (format!("e30.{signature}"), Invalid::Malformed),
        (format!("{token}\n"), Invalid::Malformed),
        (format!("{body}.{other_signature}"), Invalid::Signature),
        (format!("{other_body}.{signature}"), Invalid::Signature),
    ] {
        assert_eq!(samples.check("lubobao", &bad), Err(reason), "{bad}");
    }
}

#[test]
fn old_keys_keep_working_after_a_key_change() {
    let (old, new) = (Samples::lubobao(), Samples::site());
    let device = old.get("device");
    let keys = [new.keys(), old.keys()].concat();
    assert!(verify(old.get("license"), &keys, "lubobao", |id| id == device).is_ok());
    let error = verify(old.get("license"), &new.keys(), "lubobao", |_| true);
    assert_eq!(error, Err(Invalid::UnknownKey));
}
