# hippopay-rust

Unofficial Rust client for the [HippoPay Slip API](https://docs.slip.hippopay.io/#overview): verify Thai bank transfer slips from the QR text, a picture of the slip or a link to one, with typed responses and error codes.

It covers everything in the public docs as of 24 December 2026:

| Endpoint | Rust | Notes |
| --- | --- | --- |
| `POST /api/v1/verify` with `qrcode` | `Client::verify` | 1 credit per newly verified slip; repeats and failures are free |
| `POST /api/v1/verify` with `image` | `Client::verify_image` | JPEG, PNG or WebP, up to 5 MB; the crate does the base64 |
| `POST /api/v1/verify` with `imageUrl` | `Client::verify_image_url` | Public `https://` link, no redirects |
| `POST /api/v1/usage` | `Client::usage` | Free; 30 requests/min; Asia/Bangkok days, max 92-day range |
| Bank code table (18 entries) | `Bank`, `BANKS` | `011` and `074` both map to `Bank::Ttb` |
| Error codes 1020–1023, 1030–1036, 1040–1047, 1050 | `ErrorCode`, `ApiError` | plus the two errors with no code: HTTP 200 (verification network) and HTTP 503 (temporary) |

There are async (`hippopay::Client`) and blocking (`hippopay::blocking::Client`, feature `blocking`) clients.

## Install

```toml
[dependencies]
hippopay = { git = "https://github.com/p2slip/hippopay-rust" }
# or, for the synchronous client:
# hippopay = { git = "https://github.com/p2slip/hippopay-rust", features = ["blocking"] }
```

| Feature | Default | Description |
| --- | --- | --- |
| `rustls` | yes | TLS via rustls |
| `native-tls` | no | TLS via the platform stack (needs OpenSSL headers on Linux) |
| `blocking` | no | `hippopay::blocking::Client` |

## Usage

The base URL is issued together with your API key. `Client::from_env()` reads `HIPPOPAY_BASE_URL` and `HIPPOPAY_API_KEY`.

```rust
use hippopay::{Bank, Client, Error};

#[tokio::main]
async fn main() -> hippopay::Result<()> {
    let client = Client::new("https://api.example.com", "your_api_key")?;

    match client.verify("0041000600000101030040220015278220959BPP134195102TH9104B31B").await {
        Ok(slip) => {
            let d = &slip.data;
            if slip.is_duplicated() {
                println!("this slip was already verified before");
            }
            println!("ref {}", d.transaction_id);
            if d.amount_satang() != Some(10_038) {
                println!("not the expected 100.38 baht");
            }
            println!("{} -> {}", d.sender_name, d.receiver_name);
            if d.receiver_bank() == Some(Bank::Ktb) {
                // ...
            }
        }
        // Bank network down, timeout or malformed QR: HTTP 200, no code, no credit used.
        Err(Error::Api(e)) if e.is_verification_failure() => eprintln!("not verified: {}", e.message),
        Err(Error::Api(e)) if e.is_insufficient_funds() => eprintln!("out of credits"),
        Err(e) => return Err(e),
    }
    Ok(())
}
```

From a picture of the slip:

```rust
let slip = client.verify_image(std::fs::read("slip.jpg")?).await?;
let slip = client.verify_image_url("https://cdn.example.com/slips/abc123.jpg").await?;
println!("QR text read from the picture: {}", slip.qrcode);
```

A picture that cannot be used is an `Error::Api` with a code such as `ErrorCode::QrCodeNotFound` and uses no credit. If you already have base64, use `client.verify_request(&VerifyRequest::image_base64(..))`.

Usage report:

```rust
use hippopay::{chrono::NaiveDate, UsageRequest};

let req = UsageRequest::range(
    NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
    NaiveDate::from_ymd_opt(2026, 11, 24).unwrap(),
)
.daily(); // groupBy: "day"

let usage = client.usage(&req).await?;
println!("credits used: {}", usage.counts.usage);
for day in &usage.daily {
    println!("{} {}", day.date, day.counts.total);
}
```

`UsageRequest::new()` sends `{}`, which the server reads as "first of this month to today".

## Behaviour worth knowing

- **Branch on `status`, not HTTP status.** `/verify` reports failures inside the verification network with HTTP 200 and `{"status":"error","message":...}` (no `code`). The client handles this and returns `Error::Api` with `code == None`.
- **Repeats succeed.** A slip that was verified before comes back as a success with `message: "duplicated"`, the earlier result and no credit used. Check `VerifyResponse::is_duplicated()` before crediting a payment.
- **No automatic retries.** `Error::is_retryable()` tells you when a retry is reasonable (429/1035, 429/1047, 503/1036, 503/1046, 503 without a code, other 5xx, timeouts, connection errors), and `ApiError::retry_after` how long to wait when the API says so.
- **Money.** `SlipData::amount` is an `f64` as the API sends it. Use `SlipData::amount_satang()` for exact integer comparisons; it reads the decimal string in `rawData.amount` when present.
- **Older slips.** For a slip first verified in April 2026 or earlier and sent again, `amount`, `dateTime` or `timestamp` can very rarely be `null`. That is why `amount`, `timestamp` and `amount_satang()` are `Option`s; `date_time` is then empty.
- **PromptPay.** Check `receiver_proxy_type`, not `receiver_promptpay`: the latter is `None` when the bank returns the receiver's account instead.
- **Banks.** Map on the code: `receiverBankCode` can be empty, `000` or unlisted, and `receiverBank` is then missing. `SlipData::sender_bank()` / `receiver_bank()` return `Option<Bank>`.
- **`rawData`** holds the slip details in the bank's own formatting and is kept as `serde_json::Value`. `SlipData::raw()` gives a lenient typed view (`RawData`), including the bill payment references `ref1`–`ref3`, handling `proxy` / `account` arriving as either an object or a string.
- **Timeouts.** The server gives the bank network 10 seconds and a picture link 5 more; the client's default total timeout is 30 seconds (`ClientBuilder::timeout`).
- **Error code 1024** is listed by the docs as an auth error but not defined. It is surfaced as `ErrorCode::Unknown(1024)` and counted by `ApiError::is_auth_error()`.
- The API key is redacted from `Debug` output.

## Upgrading from 0.1

- `VerifyRequest` is now an enum (`Qrcode`, `Image`, `ImageUrl`). `VerifyRequest::new(qr)` still works; `VerifyRequest { qrcode }` becomes `VerifyRequest::qrcode(qr)`.
- `SlipData::amount` is `Option<f64>`, `SlipData::timestamp` is `Option<i64>` and `SlipData::amount_satang()` returns `Option<i64>`.
- `ApiError` has a new field `retry_after`, and `RawData` has new fields that used to be in `extra`: `paid_local_amount`, `paid_local_currency`, `ref1`, `ref2`, `ref3`.
- Codes 1040–1047 and 1050 are named `ErrorCode` variants instead of `ErrorCode::Unknown(..)`.
- A `rawData` proxy or account whose type and value are both empty is `None` instead of `Some`.
- The default timeout is 30 seconds instead of 15.

## Examples

```bash
HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --example verify -- '<qr payload>'
```

The same example also takes a picture file (`slip.jpg`) or an `https://` link.

```bash
HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --example usage -- 2026-11-01 2026-11-24
```

```bash
HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --features blocking --example blocking_verify -- '<qr payload>'
```

## Tests

```bash
cargo test --features blocking
```

The integration tests run against a mock server and replay every request and response of the official Postman collection, a copy of which is in `tests/fixtures/`. To check for API changes, download [the current one](https://docs.slip.hippopay.io/postman_collection.json) over it and run the tests.

## License

MIT
