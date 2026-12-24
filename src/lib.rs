//! Unofficial Rust client for the [HippoPay Slip API](https://docs.slip.hippopay.io/):
//! verify Thai bank transfer slips by their QR code or a picture of the slip.
//!
//! The API has two endpoints, both covered here:
//!
//! | Endpoint | Method | Cost |
//! | --- | --- | --- |
//! | `POST /api/v1/verify` | [`Client::verify`], [`Client::verify_image`], [`Client::verify_image_url`] | 1 credit per newly verified slip |
//! | `POST /api/v1/usage` | [`Client::usage`] | free, 30 requests/min |
//!
//! # Example
//!
//! ```no_run
//! use hippopay::{Bank, Client, Error, UsageRequest};
//!
//! # async fn run() -> hippopay::Result<()> {
//! let client = Client::new("https://api.example.com", "your_api_key")?;
//!
//! match client.verify("0041000600000101030040220015278220959BPP134195102TH9104B31B").await {
//!     Ok(slip) => {
//!         let d = &slip.data;
//!         println!("{} from {}", d.transaction_id, d.sender_name);
//!         if d.amount_satang() == Some(10_038) { /* 100.38 baht, as expected */ }
//!         if slip.is_duplicated() { /* this slip was already used */ }
//!         if d.receiver_bank() == Some(Bank::Ktb) { /* ... */ }
//!     }
//!     Err(Error::Api(e)) if e.is_verification_failure() => {
//!         eprintln!("slip could not be verified: {}", e.message);
//!     }
//!     Err(e) => return Err(e),
//! }
//!
//! let usage = client.usage(&UsageRequest::new().daily()).await?;
//! println!("credits used this month: {}", usage.counts.usage);
//! # Ok(()) }
//! ```
//!
//! # Error handling
//!
//! The API always answers with a JSON envelope whose `status` is `"success"`
//! or `"error"`. `/verify` reports failures inside the bank verification
//! network with **HTTP 200** and no `code`, so this crate branches on the
//! `status` field, never on the HTTP status alone. See [`ApiError`] and
//! [`ErrorCode`].
//!
//! # Features
//!
//! - `rustls` (default): TLS via rustls.
//! - `native-tls`: TLS via the platform's native stack.
//! - `blocking`: the synchronous [`blocking::Client`].

#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod bank;
#[cfg(feature = "blocking")]
pub mod blocking;
mod client;
mod core;
pub mod error;
pub mod types;

pub use crate::bank::{BANKS, Bank, BankInfo, UnknownBank};
pub use crate::client::Client;
pub use crate::core::{API_KEY_HEADER, ClientBuilder, DEFAULT_TIMEOUT, ENV_API_KEY, ENV_BASE_URL};
pub use crate::error::{ApiError, Error, ErrorCode, Result};
pub use crate::types::{
    DailyUsage, GroupBy, MAX_USAGE_RANGE_DAYS, RawAccount, RawData, RawParty, SlipData, Usage,
    UsageCounts, UsageRequest, VerifyRequest, VerifyResponse,
};

/// Re-export of `chrono`, used for dates in [`UsageRequest`] and [`Usage`].
pub use chrono;
