//! A synchronous client (requires the `blocking` feature).
//!
//! Like `reqwest::blocking`, this client must not be created or used from
//! inside an async runtime; use [`crate::Client`] there instead.

use crate::core::{self, API_KEY_HEADER, ClientBuilder, Config, RawResponse};
use crate::error::Result;
use crate::types::{Usage, UsageRequest, VerifyRequest, VerifyResponse};

/// Blocking client for the HippoPay Slip API. Same API as [`crate::Client`].
///
/// ```no_run
/// # fn main() -> hippopay::Result<()> {
/// let client = hippopay::blocking::Client::new("https://api.example.com", "your_api_key")?;
/// let slip = client.verify("0041000600000101030040220015278220959BPP134195102TH9104B31B")?;
/// println!("{} from {}", slip.data.transaction_id, slip.data.sender_name);
/// # Ok(()) }
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::blocking::Client,
    config: Config,
}

impl Client {
    /// Creates a client with default settings.
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        ClientBuilder::new()
            .base_url(base_url)
            .api_key(api_key)
            .build_blocking()
    }

    /// Creates a client from `HIPPOPAY_BASE_URL` and `HIPPOPAY_API_KEY`.
    pub fn from_env() -> Result<Self> {
        ClientBuilder::new().from_env().build_blocking()
    }

    /// Returns a [`ClientBuilder`]; finish it with
    /// [`build_blocking`](ClientBuilder::build_blocking).
    pub fn builder() -> ClientBuilder {
        ClientBuilder::new()
    }

    pub(crate) fn from_builder(builder: ClientBuilder) -> Result<Self> {
        let config = builder.config()?;
        let mut b = reqwest::blocking::Client::builder()
            .timeout(builder.effective_timeout())
            .user_agent(builder.effective_user_agent());
        if let Some(t) = builder.connect_timeout {
            b = b.connect_timeout(t);
        }
        Ok(Self {
            http: b.build()?,
            config,
        })
    }

    /// Verifies a slip QR code. See [`crate::Client::verify`].
    pub fn verify(&self, qrcode: impl Into<String>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::new(qrcode))
    }

    /// Verifies a slip from the bytes of its picture. See
    /// [`crate::Client::verify_image`].
    pub fn verify_image(&self, bytes: impl AsRef<[u8]>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::image(bytes))
    }

    /// Verifies a slip from an `https://` link to its picture. See
    /// [`crate::Client::verify_image_url`].
    pub fn verify_image_url(&self, url: impl Into<String>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::image_url(url))
    }

    /// Like [`verify`](Self::verify) but takes a prepared [`VerifyRequest`].
    pub fn verify_request(&self, request: &VerifyRequest) -> Result<VerifyResponse> {
        core::validate_verify(request)?;
        let resp = self.post(&self.config.verify_url, request)?;
        core::parse_verify(&resp)
    }

    /// Reports request counts for a date range. See [`crate::Client::usage`].
    pub fn usage(&self, request: &UsageRequest) -> Result<Usage> {
        let resp = self.post(&self.config.usage_url, request)?;
        core::parse_usage(&resp)
    }

    fn post<B: serde::Serialize + ?Sized>(&self, url: &url::Url, body: &B) -> Result<RawResponse> {
        let resp = self
            .http
            .post(url.clone())
            .header(API_KEY_HEADER, &self.config.api_key)
            .json(body)
            .send()?;
        Ok(RawResponse {
            status: resp.status().as_u16(),
            retry_after: core::retry_after(resp.headers()),
            body: resp.bytes()?,
        })
    }
}
