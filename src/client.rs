//! The async client.

use crate::core::{self, API_KEY_HEADER, ClientBuilder, Config, RawResponse};
use crate::error::Result;
use crate::types::{Usage, UsageRequest, VerifyRequest, VerifyResponse};

/// Async client for the HippoPay Slip API.
///
/// Cheap to clone: clones share the underlying connection pool.
///
/// ```no_run
/// # async fn run() -> hippopay::Result<()> {
/// let client = hippopay::Client::new("https://api.example.com", "your_api_key")?;
/// let slip = client.verify("0041000600000101030040220015278220959BPP134195102TH9104B31B").await?;
/// println!("{} from {}", slip.data.transaction_id, slip.data.sender_name);
/// # Ok(()) }
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    config: Config,
}

impl Client {
    /// Creates a client with default settings.
    ///
    /// `base_url` is the base URL issued with your API key (for example
    /// `https://api.example.com`); a trailing `/api/v1` is accepted.
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        ClientBuilder::new()
            .base_url(base_url)
            .api_key(api_key)
            .build()
    }

    /// Creates a client from `HIPPOPAY_BASE_URL` and `HIPPOPAY_API_KEY`.
    pub fn from_env() -> Result<Self> {
        ClientBuilder::new().from_env().build()
    }

    /// Returns a [`ClientBuilder`] for further configuration.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::new()
    }

    pub(crate) fn from_builder(builder: ClientBuilder) -> Result<Self> {
        let config = builder.config()?;
        let http = match builder.http.clone() {
            Some(http) => http,
            None => {
                let mut b = reqwest::Client::builder()
                    .timeout(builder.effective_timeout())
                    .user_agent(builder.effective_user_agent());
                if let Some(t) = builder.connect_timeout {
                    b = b.connect_timeout(t);
                }
                b.build()?
            }
        };
        Ok(Self { http, config })
    }

    /// Verifies a slip QR code (`POST /api/v1/verify`).
    ///
    /// The first successful verification of a slip consumes one credit. Sending
    /// the same slip again is free and returns the earlier result; see
    /// [`VerifyResponse::is_duplicated`]. This method never retries on its own.
    ///
    /// Errors:
    /// - [`ApiError`](crate::ApiError) with a code for auth/balance problems
    ///   (1020–1023) and a QR text the API rejects (1050),
    /// - [`ApiError`](crate::ApiError) with no code and
    ///   [`is_verification_failure`](crate::ApiError::is_verification_failure)
    ///   for failures in the bank verification network (service down,
    ///   timeout, malformed QR), which the API returns with HTTP 200.
    pub async fn verify(&self, qrcode: impl Into<String>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::new(qrcode)).await
    }

    /// Verifies a slip from the bytes of its picture (JPEG, PNG or WebP, up to
    /// 5 MB). The API reads the QR code out of the picture; the text it read is
    /// in [`VerifyResponse::qrcode`].
    ///
    /// Same response and credit rules as [`verify`](Self::verify). A picture
    /// that cannot be used is an [`ApiError`](crate::ApiError) with a code in
    /// 1040–1047 and uses no credit.
    ///
    /// ```no_run
    /// # async fn run(client: hippopay::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// let slip = client.verify_image(std::fs::read("slip.jpg")?).await?;
    /// # Ok(()) }
    /// ```
    ///
    /// For a picture that is already base64, use
    /// [`VerifyRequest::image_base64`] with
    /// [`verify_request`](Self::verify_request).
    pub async fn verify_image(&self, bytes: impl AsRef<[u8]>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::image(bytes)).await
    }

    /// Verifies a slip from an `https://` link to its picture, which the API
    /// downloads. See [`VerifyRequest::ImageUrl`] for the rules the link must
    /// follow, and [`verify_image`](Self::verify_image) for the errors.
    pub async fn verify_image_url(&self, url: impl Into<String>) -> Result<VerifyResponse> {
        self.verify_request(&VerifyRequest::image_url(url)).await
    }

    /// Like [`verify`](Self::verify) but takes a prepared [`VerifyRequest`].
    pub async fn verify_request(&self, request: &VerifyRequest) -> Result<VerifyResponse> {
        core::validate_verify(request)?;
        let resp = self.post(&self.config.verify_url, request).await?;
        core::parse_verify(&resp)
    }

    /// Reports request counts for a date range (`POST /api/v1/usage`).
    ///
    /// Free (no credit used). Limited to 30 requests per minute per key;
    /// results may be up to 60 seconds old.
    pub async fn usage(&self, request: &UsageRequest) -> Result<Usage> {
        let resp = self.post(&self.config.usage_url, request).await?;
        core::parse_usage(&resp)
    }

    async fn post<B: serde::Serialize + ?Sized>(
        &self,
        url: &url::Url,
        body: &B,
    ) -> Result<RawResponse> {
        let resp = self
            .http
            .post(url.clone())
            .header(API_KEY_HEADER, &self.config.api_key)
            .json(body)
            .send()
            .await?;
        Ok(RawResponse {
            status: resp.status().as_u16(),
            retry_after: core::retry_after(resp.headers()),
            body: resp.bytes().await?,
        })
    }
}
