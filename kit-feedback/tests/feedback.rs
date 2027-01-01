use kit_feedback::{read_reply, Failure, Feedback, Invalid, CONTACT_MAX, CONTENT_MAX};
use serde_json::json;

fn body(content: &str, contact: &str) -> Result<serde_json::Value, Invalid> {
    Feedback {
        product: "dunhuo",
        content,
        contact,
        ..Feedback::default()
    }
    .body()
}

#[test]
fn sends_what_the_server_expects() {
    let feedback = Feedback {
        product: "lubobao",
        content: " 录制\0停了\n",
        contact: " a@b.test ",
        app_version: "1.2.3",
        os_version: "Windows 11",
        license: "a.b",
    };
    assert_eq!(
        feedback.body().unwrap(),
        json!({
            "product": "lubobao", "content": "录制停了", "contact": "a@b.test",
            "appVersion": "1.2.3", "osVersion": "Windows 11", "license": "a.b",
            "platform": std::env::consts::OS,
        })
    );
    assert_eq!(
        body("通知没响", "").unwrap(),
        json!({ "product": "dunhuo", "content": "通知没响", "platform": std::env::consts::OS })
    );
}

#[test]
fn checks_the_length_like_the_server_does() {
    for empty in ["", " \n", "\0"] {
        assert_eq!(body(empty, ""), Err(Invalid::Empty));
    }
    assert!(body(&"字".repeat(CONTENT_MAX), &"字".repeat(CONTACT_MAX)).is_ok());
    assert_eq!(
        body(&"字".repeat(CONTENT_MAX + 1), ""),
        Err(Invalid::ContentTooLong)
    );
    // 一个表情算两个字
    assert!(body(&"😀".repeat(CONTENT_MAX / 2), "").is_ok());
    assert_eq!(
        body(&"😀".repeat(CONTENT_MAX / 2 + 1), ""),
        Err(Invalid::ContentTooLong)
    );
    assert_eq!(
        body("内容", &"字".repeat(CONTACT_MAX + 1)),
        Err(Invalid::ContactTooLong)
    );
}

#[test]
fn reads_replies() {
    assert_eq!(read_reply(201, br#"{"ok":true,"id":"x"}"#), Ok(()));
    let full = r#"{"error":"今天提交的反馈已经到上限了,请明天再试","code":"feedback_daily_limit"}"#;
    assert_eq!(
        read_reply(429, full.as_bytes()),
        Err(Failure::TooMany {
            message: "今天提交的反馈已经到上限了,请明天再试".into()
        })
    );
    assert_eq!(
        read_reply(429, b"Too Many Requests"),
        Err(Failure::TooMany {
            message: String::new()
        })
    );
    for (status, body, code) in [
        (200, "<html>", ""),
        (200, "{}", ""),
        (302, "", ""),
        (400, r#"{"error":"请求参数无效"}"#, ""),
        (404, r#"{"code":"product_not_found"}"#, "product_not_found"),
        (502, r#"{"code":"x"}"#, ""),
    ] {
        assert_eq!(
            read_reply(status, body.as_bytes()),
            Err(Failure::Refused {
                status,
                code: code.into()
            }),
            "{status} {body}"
        );
    }
}
