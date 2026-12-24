//! Integration tests against a mock server, using the example bodies from the
//! API documentation and its Postman collection.

use hippopay::chrono::NaiveDate;
use hippopay::{Bank, Client, Error, ErrorCode, UsageRequest, VerifyRequest};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "test_api_key";
const QR: &str = "0002010102115302TH5416Bank_Slip_QR_Data6204ABCD62070503***631041F4";

/// The API's published Postman collection, a copy of
/// <https://docs.slip.hippopay.io/postman_collection.json>.
fn postman() -> Value {
    serde_json::from_str(include_str!("fixtures/postman_collection.json")).unwrap()
}

/// Every example response of the collection: `(name, http status, body)`.
fn postman_examples() -> Vec<(String, u16, Value)> {
    let collection = postman();
    collection["item"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["response"].as_array())
        .flatten()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_owned(),
                r["code"].as_u64().unwrap() as u16,
                serde_json::from_str(r["body"].as_str().unwrap()).unwrap(),
            )
        })
        .collect()
}

/// The body of the one example whose name contains `name`.
fn example(name: &str) -> Value {
    let mut found = postman_examples();
    found.retain(|(n, _, _)| n.contains(name));
    assert_eq!(found.len(), 1, "{name}");
    found.remove(0).2
}

/// The full-featured example: an older slip, sent again.
fn verify_success() -> Value {
    example("older slip")
}

async fn server_with(route: &str, status: u16, body: Value) -> (MockServer, Client) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), KEY).unwrap();
    (server, client)
}

#[tokio::test]
async fn verify_success_sends_documented_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/verify"))
        .and(header("x-api-key", KEY))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({ "qrcode": QR })))
        .respond_with(ResponseTemplate::new(200).set_body_json(verify_success()))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::new(server.uri(), KEY).unwrap();
    let res = client.verify(QR).await.unwrap();

    assert_eq!(res.message, "duplicated");
    assert!(res.is_duplicated());
    assert_eq!(
        res.qrcode,
        "0041000600000101030040220015278220959BPP134195102TH9104B31B"
    );
    let d = &res.data;
    assert_eq!(d.amount, Some(100.38));
    assert_eq!(d.amount_satang(), Some(10038));
    assert_eq!(d.timestamp, Some(1759676999));
    assert_eq!(d.date_time, "2025-10-05T15:09:59Z");
    assert_eq!(d.date_time().unwrap().timestamp(), 1759676999);
    assert_eq!(d.transaction_id, "015278220959BPP13419");
    assert_eq!(d.sender_name, "นาย สมชาย ใจดี");
    assert_eq!(d.sender_name_en, "MR. Somchai Jaidee");
    assert_eq!(d.sender_bank_account_number, "xxxxx1234x");
    assert_eq!(d.sender_bank(), Some(Bank::Kbank));
    assert_eq!(d.receiver_name_en, "SAMPLE STORE COMPANY LTD");
    assert_eq!(d.receiver_bank(), Some(Bank::Ktb));
    assert_eq!(d.receiver_promptpay.as_deref(), Some("xxxxxxxxx5678"));
    assert_eq!(d.receiver_proxy_type.as_deref(), Some("NATID"));
    let raw = d.raw().unwrap();
    assert_eq!(raw.trans_ref.as_deref(), Some("015278220959BPP13419"));
    assert_eq!(raw.date(), NaiveDate::from_ymd_opt(2025, 10, 5));
    assert_eq!(raw.paid_local_amount.as_deref(), Some("100.38"));
    assert_eq!(raw.paid_local_currency.as_deref(), Some("764"));
    assert!(raw.extra.is_empty(), "{:?}", raw.extra);
    // On this older slip these two are empty strings instead of objects.
    assert_eq!(raw.sender.unwrap().proxy, None);
    assert_eq!(raw.receiver.unwrap().account, None);
}

#[tokio::test]
async fn every_documented_response_is_understood() {
    let examples = postman_examples();
    assert_eq!(examples.len(), 25);
    for (name, http, body) in examples {
        let (_s, client) = server_with("/api/v1/verify", http, body.clone()).await;
        let result = client.verify(QR).await;
        if body["status"] == "success" {
            let res = result.unwrap_or_else(|e| panic!("{name}: {e}"));
            let (d, src) = (&res.data, &body["data"]);
            assert_eq!(d.amount, src["amount"].as_f64(), "{name}");
            let satang = (src["amount"].as_f64().unwrap() * 100.0).round() as i64;
            assert_eq!(d.amount_satang(), Some(satang), "{name}");
            assert_eq!(d.timestamp, src["timestamp"].as_i64(), "{name}");
            assert_eq!(
                Some(d.date_time().unwrap().timestamp()),
                d.timestamp,
                "{name}"
            );
            assert_eq!(res.is_duplicated(), name.contains("Duplicate"), "{name}");
            assert_eq!(
                d.receiver_bank().is_some(),
                src.get("receiverBank").is_some(),
                "{name}"
            );
            assert_eq!(d.raw_data, src["rawData"], "{name}");
            let raw = d.raw().unwrap();
            assert!(raw.extra.is_empty(), "{name}: {:?}", raw.extra);
        } else {
            let err = result.unwrap_err();
            let api = err.as_api().unwrap_or_else(|| panic!("{name}: {err:?}"));
            assert_eq!(api.http_status, http, "{name}");
            assert_eq!(api.message, body["message"], "{name}");
            assert_eq!(
                api.code.map(ErrorCode::as_i64),
                body["code"].as_i64(),
                "{name}"
            );
            assert!(
                !matches!(api.code, Some(ErrorCode::Unknown(_))),
                "{name}: {:?}",
                api.code
            );
            assert_eq!(err.is_retryable(), matches!(http, 429 | 503), "{name}");
            assert_eq!(api.is_verification_failure(), http == 200, "{name}");
        }
    }
}

#[tokio::test]
async fn every_documented_request_can_be_sent() {
    let collection = postman();
    let items = collection["item"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    for item in items {
        let url = item["request"]["url"]["raw"]
            .as_str()
            .or(item["request"]["url"].as_str())
            .unwrap();
        let route = url.strip_prefix("{{baseUrl}}").unwrap();
        let body: Value =
            serde_json::from_str(item["request"]["body"]["raw"].as_str().unwrap()).unwrap();
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(route))
            .and(header("x-api-key", KEY))
            .and(body_json(body.clone()))
            .respond_with(ResponseTemplate::new(500))
            .expect(1)
            .mount(&server)
            .await;
        let client = Client::new(server.uri(), KEY).unwrap();
        // Only the request matters here; the mock checks it when dropped.
        if route.ends_with("/usage") {
            let req: UsageRequest = serde_json::from_value(body).unwrap();
            client.usage(&req).await.unwrap_err();
        } else {
            let req: VerifyRequest = serde_json::from_value(body).unwrap();
            client.verify_request(&req).await.unwrap_err();
        }
    }
}

#[tokio::test]
async fn verify_picture_requests() {
    let server = MockServer::start().await;
    for body in [
        json!({ "image": "/9j/4A==" }),
        json!({ "imageUrl": "https://cdn.example.com/slips/abc123.jpg" }),
    ] {
        Mock::given(method("POST"))
            .and(path("/api/v1/verify"))
            .and(header("x-api-key", KEY))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(200).set_body_json(verify_success()))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = Client::new(server.uri(), KEY).unwrap();
    client.verify_image([0xff, 0xd8, 0xff, 0xe0]).await.unwrap();
    client
        .verify_image_url("https://cdn.example.com/slips/abc123.jpg")
        .await
        .unwrap();
}

#[tokio::test]
async fn retry_after_is_exposed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(503)
                .insert_header("Retry-After", "1")
                .set_body_json(example("(1046)")),
        )
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), KEY).unwrap();
    let err = client.verify_image(b"x").await.unwrap_err();
    assert_eq!(err.code(), Some(ErrorCode::ImageServiceBusy));
    assert_eq!(
        err.as_api().unwrap().retry_after,
        Some(std::time::Duration::from_secs(1))
    );
}

#[tokio::test]
async fn request_body_too_large_is_http_413() {
    let body = json!({ "status": "error", "code": 1041, "message": "request body is too large" });
    let (_s, client) = server_with("/api/v1/verify", 413, body).await;
    let err = client.verify_image(b"x").await.unwrap_err();
    assert_eq!(err.code(), Some(ErrorCode::ImageTooLarge));
    assert!(!err.is_retryable());
}

#[tokio::test]
async fn older_slip_with_null_or_missing_fields() {
    for missing in [false, true] {
        let mut body = verify_success();
        let data = body["data"].as_object_mut().unwrap();
        for key in ["amount", "dateTime", "timestamp", "senderNameEN"] {
            if missing {
                data.remove(key);
            } else {
                data[key] = Value::Null;
            }
        }
        let (_s, client) = server_with("/api/v1/verify", 200, body.clone()).await;
        let d = client.verify(QR).await.unwrap().data;
        assert_eq!(d.amount, None);
        assert_eq!(d.timestamp, None);
        assert_eq!(d.date_time, "");
        assert!(d.date_time().is_err());
        assert_eq!(d.sender_name_en, "");
        // Still known from rawData.
        assert_eq!(d.amount_satang(), Some(10038));

        body["data"]["rawData"]["amount"] = Value::Null;
        let (_s, client) = server_with("/api/v1/verify", 200, body).await;
        let d = client.verify(QR).await.unwrap().data;
        assert_eq!(d.amount_satang(), None);
    }
}

#[tokio::test]
async fn bill_payment_forms() {
    let (_s, client) = server_with("/api/v1/verify", 200, example("(bill payment)")).await;
    let d = client.verify(QR).await.unwrap().data;
    assert_eq!(d.receiver_bank, None);
    assert_eq!(d.receiver_bank_code, "");
    assert_eq!(d.receiver_promptpay.as_deref(), Some("010555500000600"));
    assert_eq!(d.receiver_proxy_type, None);
    let raw = d.raw().unwrap();
    assert_eq!(raw.ref1.as_deref(), Some("6601234567"));
    assert_eq!(raw.ref2.as_deref(), Some("20251007"));
    assert_eq!(raw.ref3, None);
    let receiver = raw.receiver.unwrap();
    assert_eq!(receiver.proxy, None);
    assert_eq!(receiver.account.unwrap().kind(), Some("BILLERID"));

    let (_s, client) =
        server_with("/api/v1/verify", 200, example("(bill payment, other form)")).await;
    let d = client.verify(QR).await.unwrap().data;
    assert_eq!(d.receiver_bank(), Some(Bank::Kkp));
    assert_eq!(d.receiver_promptpay, None);
    assert_eq!(d.receiver_proxy_type.as_deref(), Some("BILLERID"));
    let proxy = d.raw().unwrap().receiver.unwrap().proxy.unwrap();
    assert_eq!(proxy.value(), Some("010555500001401"));
}

#[tokio::test]
async fn verify_receiver_bank_null_and_unknown_code() {
    let mut body = verify_success();
    body["data"]["receiverBank"] = Value::Null;
    body["data"]["receiverBankCode"] = json!("000");
    body["data"]["receiverPromptpay"] = json!("");
    let (_s, client) = server_with("/api/v1/verify", 200, body).await;
    let d = client.verify(QR).await.unwrap().data;
    assert_eq!(d.receiver_bank, None);
    assert_eq!(d.receiver_bank_code, "000");
    assert_eq!(d.receiver_bank(), None);
    assert_eq!(d.receiver_promptpay, None);
}

#[tokio::test]
async fn verify_ttb_legacy_code() {
    let mut body = verify_success();
    body["data"]["senderBank"] = json!("TMB");
    body["data"]["senderBankCode"] = json!("011");
    let (_s, client) = server_with("/api/v1/verify", 200, body).await;
    assert_eq!(
        client.verify(QR).await.unwrap().data.sender_bank(),
        Some(Bank::Ttb)
    );
}

#[tokio::test]
async fn verify_documented_errors() {
    let cases = [
        (401, 1020, "api key is missing", ErrorCode::ApiKeyMissing),
        (401, 1021, "invalid api key", ErrorCode::InvalidApiKey),
        (400, 1022, "user not found", ErrorCode::UserNotFound),
        (400, 1023, "insufficient fund", ErrorCode::InsufficientFund),
    ];
    for (http, code, message, expected) in cases {
        let body = json!({ "status": "error", "code": code, "message": message });
        let (_s, client) = server_with("/api/v1/verify", http, body).await;
        let err = client.verify(QR).await.unwrap_err();
        let api = err.as_api().unwrap_or_else(|| panic!("{code}: {err:?}"));
        assert_eq!(api.code, Some(expected));
        assert_eq!(api.http_status, http);
        assert_eq!(api.message, message);
        assert!(!api.is_verification_failure());
        assert_eq!(api.is_auth_error(), http == 401);
        assert_eq!(api.is_insufficient_funds(), code == 1023);
        assert!(!err.is_retryable());
    }
}

#[tokio::test]
async fn verify_service_error_on_http_200() {
    let body = json!({ "status": "error", "message": "verification service timed out" });
    let (_s, client) = server_with("/api/v1/verify", 200, body).await;
    let err = client.verify(QR).await.unwrap_err();
    match &err {
        Error::Api(e) => {
            assert!(e.is_verification_failure());
            assert_eq!(e.code, None);
            assert_eq!(e.message, "verification service timed out");
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(
        err.to_string(),
        "api error (HTTP 200): verification service timed out"
    );
}

#[tokio::test]
async fn verify_rejects_empty_input_without_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), KEY).unwrap();
    assert!(matches!(client.verify("  ").await, Err(Error::Config(_))));
    assert!(matches!(
        client.verify_image([]).await,
        Err(Error::Config(_))
    ));
    assert!(matches!(
        client.verify_image_url("").await,
        Err(Error::Config(_))
    ));
}

#[tokio::test]
async fn verify_success_with_missing_fields_is_decode_error() {
    let body = json!({ "status": "success", "data": { "amount": 1.0 } });
    let (_s, client) = server_with("/api/v1/verify", 200, body).await;
    assert!(matches!(
        client.verify(QR).await,
        Err(Error::Decode { status: 200, .. })
    ));
}

#[tokio::test]
async fn non_json_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>Bad Gateway</html>"))
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), KEY).unwrap();
    let err = client.verify(QR).await.unwrap_err();
    assert!(
        matches!(&err, Error::UnexpectedResponse { status: 502, body } if body.contains("Bad Gateway"))
    );
    assert!(err.is_retryable());
}

#[tokio::test]
async fn client_timeout_is_http_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(verify_success())
                .set_delay(std::time::Duration::from_millis(500)),
        )
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .api_key(KEY)
        .timeout(std::time::Duration::from_millis(50))
        .build()
        .unwrap();
    let err = client.verify(QR).await.unwrap_err();
    assert!(matches!(&err, Error::Http(e) if e.is_timeout()), "{err:?}");
    assert!(err.is_retryable());
}

#[tokio::test]
async fn base_url_with_prefix_path() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gateway/api/v1/verify"))
        .respond_with(ResponseTemplate::new(200).set_body_json(verify_success()))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::new(format!("{}/gateway/api/v1/", server.uri()), KEY).unwrap();
    client.verify(QR).await.unwrap();
}

#[tokio::test]
async fn usage_with_daily_breakdown() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/usage"))
        .and(header("x-api-key", KEY))
        .and(body_json(json!({ "from": "2026-11-01", "to": "2026-11-24", "groupBy": "day" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
          "status": "success",
          "data": {
            "from": "2026-11-01",
            "to": "2026-11-24",
            "timezone": "Asia/Bangkok",
            "total": 1500,
            "success": 1180,
            "duplicated": 54,
            "failed": 266,
            "usage": 1180,
            "daily": [
              { "date": "2026-11-01", "total": 60, "success": 48, "duplicated": 2, "failed": 10, "usage": 48 }
            ]
          }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::new(server.uri(), KEY).unwrap();
    let d = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
    let usage = client
        .usage(&UsageRequest::range(d(11, 1), d(11, 24)).daily())
        .await
        .unwrap();
    assert_eq!(usage.from, d(11, 1));
    assert_eq!(usage.to, d(11, 24));
    assert_eq!(usage.timezone, "Asia/Bangkok");
    assert_eq!(usage.counts.total, 1500);
    assert_eq!(usage.counts.success, 1180);
    assert_eq!(usage.counts.duplicated, 54);
    assert_eq!(usage.counts.failed, 266);
    assert_eq!(usage.counts.usage, 1180);
    assert_eq!(usage.daily.len(), 1);
    assert_eq!(usage.daily[0].date, d(11, 1));
    assert_eq!(usage.daily[0].counts.success, 48);
}

#[tokio::test]
async fn usage_default_request_sends_empty_object() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/usage"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
          "status": "success",
          "data": { "from": "2026-12-01", "to": "2026-12-09", "timezone": "Asia/Bangkok",
                    "total": 0, "success": 0, "duplicated": 0, "failed": 0, "usage": 0 }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), KEY).unwrap();
    let usage = client.usage(&UsageRequest::new()).await.unwrap();
    assert!(usage.daily.is_empty());
}

#[tokio::test]
async fn usage_documented_errors() {
    let cases = [
        (
            401,
            1020,
            "api key is missing",
            ErrorCode::ApiKeyMissing,
            false,
        ),
        (
            401,
            1021,
            "invalid api key",
            ErrorCode::InvalidApiKey,
            false,
        ),
        (
            401,
            1024,
            "api key disabled",
            ErrorCode::Unknown(1024),
            false,
        ),
        (
            400,
            1030,
            "invalid date format, expected YYYY-MM-DD",
            ErrorCode::InvalidDateFormat,
            false,
        ),
        (400, 1031, "from is after to", ErrorCode::FromAfterTo, false),
        (
            400,
            1032,
            "range exceeds 92 days",
            ErrorCode::RangeTooLarge,
            false,
        ),
        (
            400,
            1033,
            "date is in the future",
            ErrorCode::DateInFuture,
            false,
        ),
        (
            400,
            1034,
            "invalid groupBy, expected \"day\"",
            ErrorCode::InvalidGroupBy,
            false,
        ),
        (429, 1035, "too many requests", ErrorCode::RateLimited, true),
        (
            503,
            1036,
            "usage temporarily unavailable",
            ErrorCode::UsageUnavailable,
            true,
        ),
    ];
    for (http, code, message, expected, retryable) in cases {
        let body = json!({ "status": "error", "code": code, "message": message });
        let (_s, client) = server_with("/api/v1/usage", http, body).await;
        let err = client.usage(&UsageRequest::new()).await.unwrap_err();
        assert_eq!(err.code(), Some(expected), "{code}");
        let api = err.as_api().unwrap();
        assert_eq!(api.http_status, http);
        assert_eq!(api.message, message);
        assert_eq!(err.is_retryable(), retryable, "{code}");
        assert_eq!(api.is_rate_limited(), code == 1035);
        assert_eq!(api.is_auth_error(), http == 401);
    }
}

#[test]
fn builder_requires_base_url_and_key() {
    assert!(matches!(
        Client::builder().api_key(KEY).build(),
        Err(Error::Config(_))
    ));
    assert!(matches!(
        Client::builder().base_url("https://x").build(),
        Err(Error::Config(_))
    ));
}

#[test]
fn client_debug_redacts_key() {
    let client = Client::new("https://api.example.com", "super-secret").unwrap();
    let dbg = format!("{client:?}");
    assert!(!dbg.contains("super-secret"), "{dbg}");
}

#[cfg(feature = "blocking")]
#[tokio::test(flavor = "multi_thread")]
async fn blocking_client_roundtrip() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/verify"))
        .and(header("x-api-key", KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(verify_success()))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/usage"))
        .respond_with(ResponseTemplate::new(429).set_body_json(
            json!({ "status": "error", "code": 1035, "message": "too many requests" }),
        ))
        .mount(&server)
        .await;
    let uri = server.uri();
    tokio::task::spawn_blocking(move || {
        let client = hippopay::blocking::Client::new(uri, KEY).unwrap();
        let slip = client.verify(QR).unwrap();
        assert_eq!(slip.data.amount_satang(), Some(10038));
        client.verify_image(b"x").unwrap();
        client
            .verify_image_url("https://cdn.example.com/a.jpg")
            .unwrap();
        let err = client.usage(&UsageRequest::new()).unwrap_err();
        assert_eq!(err.code(), Some(ErrorCode::RateLimited));
    })
    .await
    .unwrap();
}
