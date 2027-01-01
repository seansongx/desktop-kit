# kit-feedback

意见反馈：检查内容、拼请求、读懂回答。不联网，由软件自己发。

```rust
let feedback = kit_feedback::Feedback {
    product: "myapp",
    content: "用户写的内容",
    app_version: "1.0.0",
    ..Default::default()
};
let body = feedback.body()?; // 空的、太长的在这里拦下
// 软件自己用 POST 发到 https://xiaofany.com + kit_feedback::PATH
kit_feedback::read_reply(status, &bytes)?;
```

没收下时，把用户写的内容留着。重发一样的，官网不会存成两条。
