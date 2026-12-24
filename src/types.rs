//! Request and response types for `/api/v1/verify` and `/api/v1/usage`.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::bank::Bank;

/// Deserializes a string that may be `null` or missing as `""`.
fn nullable_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

/// Deserializes an optional string, mapping `""` to `None`.
fn non_empty_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.filter(|s| !s.is_empty()))
}

// ---------------------------------------------------------------------------
// /verify
// ---------------------------------------------------------------------------

/// Body of `POST /api/v1/verify`: the slip, in exactly one of three forms.
///
/// All three return the same response and follow the same credit rules.
///
/// ```
/// use hippopay::VerifyRequest;
///
/// let req = VerifyRequest::image_url("https://cdn.example.com/slips/abc123.jpg");
/// assert_eq!(
///     serde_json::to_string(&req).unwrap(),
///     r#"{"imageUrl":"https://cdn.example.com/slips/abc123.jpg"}"#
/// );
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum VerifyRequest {
    /// The raw QR code payload read from the bank slip, at most 512 characters.
    Qrcode(String),
    /// The slip picture as base64 (JPEG, PNG or WebP, up to 5 MB and
    /// 50 megapixels). A `data:image/...;base64,` prefix is accepted.
    Image(String),
    /// An `https://` link to the slip picture, with the same limits as
    /// [`Image`](Self::Image).
    ///
    /// The link must use the default port and a public domain name (not an IP
    /// address), without a username or password. The server does not follow
    /// redirects, sends no credentials and gives the download 5 seconds.
    ImageUrl(String),
}

impl VerifyRequest {
    /// Creates a request for the given QR payload. Same as [`qrcode`](Self::qrcode).
    pub fn new(qrcode: impl Into<String>) -> Self {
        Self::qrcode(qrcode)
    }

    /// A request for a QR payload that was already read from the slip.
    pub fn qrcode(qrcode: impl Into<String>) -> Self {
        Self::Qrcode(qrcode.into())
    }

    /// A request for the bytes of a slip picture file (JPEG, PNG or WebP).
    /// The bytes are base64-encoded here.
    ///
    /// Send the original picture, not a thumbnail: under about 250 px wide the
    /// QR code may be too small to read.
    pub fn image(bytes: impl AsRef<[u8]>) -> Self {
        Self::Image(BASE64.encode(bytes))
    }

    /// A request for a slip picture that is already base64, with or without a
    /// `data:image/...;base64,` prefix.
    pub fn image_base64(base64: impl Into<String>) -> Self {
        Self::Image(base64.into())
    }

    /// A request for an `https://` link to a slip picture. See
    /// [`ImageUrl`](Self::ImageUrl) for the rules the link must follow.
    pub fn image_url(url: impl Into<String>) -> Self {
        Self::ImageUrl(url.into())
    }
}

/// Shows only the length of a picture, which can be megabytes of base64.
impl fmt::Debug for VerifyRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Qrcode(s) => f.debug_tuple("Qrcode").field(s).finish(),
            Self::Image(s) => write!(f, "Image(<{} base64 bytes>)", s.len()),
            Self::ImageUrl(s) => f.debug_tuple("ImageUrl").field(s).finish(),
        }
    }
}

/// Successful response of `POST /api/v1/verify`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerifyResponse {
    /// The parsed transaction.
    pub data: SlipData,
    /// `"duplicated"` when the slip was verified before (see
    /// [`is_duplicated`](Self::is_duplicated)); otherwise a short note such as
    /// `"OK"` or `"Slip found."`, which should not be matched on.
    #[serde(default, deserialize_with = "nullable_string")]
    pub message: String,
    /// The QR text that was verified. For a picture, the text read from it.
    #[serde(default, deserialize_with = "nullable_string")]
    pub qrcode: String,
}

impl VerifyResponse {
    /// `true` when this slip was already verified before (`message` is
    /// `"duplicated"`). [`data`](Self::data) is then the result of the earlier
    /// verification and no credit was used.
    ///
    /// The API reports a repeat as a success, so check this before crediting a
    /// payment.
    pub fn is_duplicated(&self) -> bool {
        self.message == "duplicated"
    }
}

/// Transaction details of a verified slip.
///
/// Names and account numbers come as the bank network returns them: usually
/// partly masked, sometimes in full.
///
/// What the slip paid into:
///
/// | Slip type | `receiver_proxy_type` | `receiver_promptpay` | `receiver_bank_code` |
/// | --- | --- | --- | --- |
/// | Bank account | `None` | `None` | bank code |
/// | PromptPay, e-wallet | `NATID`, `MSISDN`, `EWALLETID` | the ID, or `None` when the bank account came back | bank code |
/// | Bill payment | `None` | 15-digit biller ID | empty |
/// | Bill payment, other form | `BILLERID` | `None` | bank code or `000` |
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlipData {
    /// Transaction amount in baht, e.g. `100.38`.
    ///
    /// `None` only in rare cases, for a slip first verified in April 2026 or
    /// earlier and sent again. For exact comparisons use
    /// [`SlipData::amount_satang`].
    #[serde(default)]
    pub amount: Option<f64>,
    /// ISO 8601 date and time in UTC, e.g. `"2025-10-06T02:30:12Z"` (Thailand
    /// is 7 hours ahead). Empty in the same rare cases as
    /// [`amount`](Self::amount). See [`SlipData::date_time`].
    #[serde(default, deserialize_with = "nullable_string")]
    pub date_time: String,
    /// The same moment as a Unix timestamp in seconds. `None` in the same rare
    /// cases as [`amount`](Self::amount).
    #[serde(default)]
    pub timestamp: Option<i64>,
    /// Unique transaction identifier (bank transaction reference).
    pub transaction_id: String,

    /// Sender account number, usually masked, e.g. `"xxxxx1234x"`. Can be empty.
    #[serde(default, deserialize_with = "nullable_string")]
    pub sender_bank_account_number: String,
    /// Sender's name, in Thai or English and often shortened. Can be empty.
    #[serde(default, deserialize_with = "nullable_string")]
    pub sender_name: String,
    /// Same text as [`sender_name`](Self::sender_name), except on older slips,
    /// where it is usually the English name or missing (empty).
    #[serde(default, deserialize_with = "nullable_string", rename = "senderNameEN")]
    pub sender_name_en: String,
    /// Sender's bank short name, e.g. `"KBANK"`.
    #[serde(default, deserialize_with = "non_empty_string")]
    pub sender_bank: Option<String>,
    /// Sender's bank code, e.g. `"004"`.
    #[serde(default, deserialize_with = "nullable_string")]
    pub sender_bank_code: String,

    /// Where the money went: an account number, PromptPay number, e-wallet ID or
    /// biller ID, usually masked. Can be empty.
    #[serde(default, deserialize_with = "nullable_string")]
    pub receiver_bank_account_number: String,
    /// Receiver's name, in Thai or English. Often empty, which is not an error.
    #[serde(default, deserialize_with = "nullable_string")]
    pub receiver_name: String,
    /// Same text as [`receiver_name`](Self::receiver_name), except on older
    /// slips, where it is usually the English name or missing (empty).
    #[serde(
        default,
        deserialize_with = "nullable_string",
        rename = "receiverNameEN"
    )]
    pub receiver_name_en: String,
    /// Receiver's bank short name, e.g. `"KTB"`. `None` when the code is empty,
    /// `"000"` or unlisted.
    #[serde(default, deserialize_with = "non_empty_string")]
    pub receiver_bank: Option<String>,
    /// Receiver's bank code, e.g. `"006"`. Can be empty, `"000"` or an unlisted code.
    #[serde(default, deserialize_with = "nullable_string")]
    pub receiver_bank_code: String,
    /// The PromptPay number, e-wallet ID or biller ID the money went to.
    ///
    /// `None` for a bank account transfer, and also for a PromptPay transfer
    /// where the bank account came back instead: to detect PromptPay, check
    /// [`receiver_proxy_type`](Self::receiver_proxy_type).
    #[serde(default, deserialize_with = "non_empty_string")]
    pub receiver_promptpay: Option<String>,
    /// `"NATID"` (national or tax ID), `"MSISDN"` (mobile number),
    /// `"EWALLETID"` (e-wallet) or `"BILLERID"` (biller). `None` for a bank
    /// account transfer and for one of the two bill payment forms.
    #[serde(default, deserialize_with = "non_empty_string")]
    pub receiver_proxy_type: Option<String>,

    /// The slip details before they were mapped to the fields above. See
    /// [`SlipData::raw`] for a typed view.
    #[serde(default)]
    pub raw_data: Value,
}

impl SlipData {
    /// Parses [`date_time`](Self::date_time) as an RFC 3339 timestamp. Fails if
    /// the API sent no date.
    pub fn date_time(&self) -> Result<DateTime<FixedOffset>, chrono::ParseError> {
        DateTime::parse_from_rfc3339(&self.date_time)
    }

    /// The amount in satang (1/100 baht) as an exact integer.
    ///
    /// Uses the decimal string in `rawData.amount` when present, falling back
    /// to rounding [`amount`](Self::amount). `None` if the API sent neither.
    pub fn amount_satang(&self) -> Option<i64> {
        self.raw_data
            .get("amount")
            .and_then(Value::as_str)
            .and_then(parse_satang)
            .or_else(|| self.amount.map(|a| (a * 100.0).round() as i64))
    }

    /// The sender's bank, resolved from the code first and then the name.
    pub fn sender_bank(&self) -> Option<Bank> {
        Bank::resolve(Some(&self.sender_bank_code), self.sender_bank.as_deref())
    }

    /// The receiver's bank, resolved from the code first and then the name.
    ///
    /// `None` when the code is empty, `000` or unknown and the name is missing.
    pub fn receiver_bank(&self) -> Option<Bank> {
        Bank::resolve(
            Some(&self.receiver_bank_code),
            self.receiver_bank.as_deref(),
        )
    }

    /// A typed, lenient view of [`raw_data`](Self::raw_data). Returns `None`
    /// only if `rawData` is not a JSON object.
    pub fn raw(&self) -> Option<RawData> {
        RawData::from_value(&self.raw_data)
    }
}

/// Parses a non-negative decimal string like `"100.38"` or `"1,250.5"` into satang.
fn parse_satang(s: &str) -> Option<i64> {
    let s: String = s.trim().chars().filter(|c| *c != ',').collect();
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s.as_str(), ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    if !whole.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if frac.len() > 2 && frac[2..].bytes().any(|b| b != b'0') {
        return None; // sub-satang precision: let the caller fall back
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut cents = frac
        .bytes()
        .take(2)
        .fold(0i64, |acc, b| acc * 10 + i64::from(b - b'0'));
    if frac.len() == 1 {
        cents *= 10;
    }
    whole.checked_mul(100)?.checked_add(cents)
}

/// Typed view of `rawData`, the slip details in the bank's own formatting.
///
/// Every field is optional because older slips can lack some of them. Fields
/// not listed here are kept in [`extra`](Self::extra).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawData {
    /// Amount as a decimal string, e.g. `"100.38"`.
    pub amount: Option<String>,
    /// Same text as [`amount`](Self::amount).
    pub paid_local_amount: Option<String>,
    /// Numeric currency code, `"764"` (THB).
    pub paid_local_currency: Option<String>,
    /// Transaction date as `YYYYMMDD`, Thailand time.
    pub trans_date: Option<String>,
    /// Transaction time as `HH:mm:ss`, Thailand time.
    pub trans_time: Option<String>,
    /// Transaction reference.
    pub trans_ref: Option<String>,
    /// Country code, e.g. `"TH"`.
    pub country_code: Option<String>,
    /// Sending bank code.
    pub sending_bank: Option<String>,
    /// Receiving bank code. Can be empty (bill payment) or `"000"`.
    pub receiving_bank: Option<String>,
    /// First bill payment reference. `None` when missing or empty.
    pub ref1: Option<String>,
    /// Second bill payment reference. `None` when missing or empty.
    pub ref2: Option<String>,
    /// Third bill payment reference. `None` when missing or empty.
    pub ref3: Option<String>,
    /// Sender details.
    pub sender: Option<RawParty>,
    /// Receiver details.
    pub receiver: Option<RawParty>,
    /// All other fields.
    pub extra: serde_json::Map<String, Value>,
}

impl RawData {
    /// Builds a [`RawData`] from a JSON value. Returns `None` if it is not an object.
    pub fn from_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let mut extra = obj.clone();
        let mut take_str = |k: &str| extra.remove(k).and_then(|v| value_to_string(&v));
        let amount = take_str("amount");
        let paid_local_amount = take_str("paidLocalAmount");
        let paid_local_currency = take_str("paidLocalCurrency");
        let trans_date = take_str("transDate");
        let trans_time = take_str("transTime");
        let trans_ref = take_str("transRef");
        let country_code = take_str("countryCode");
        let sending_bank = take_str("sendingBank");
        let receiving_bank = take_str("receivingBank");
        let ref1 = take_str("ref1").filter(|s| !s.is_empty());
        let ref2 = take_str("ref2").filter(|s| !s.is_empty());
        let ref3 = take_str("ref3").filter(|s| !s.is_empty());
        let sender = extra
            .remove("sender")
            .as_ref()
            .and_then(RawParty::from_value);
        let receiver = extra
            .remove("receiver")
            .as_ref()
            .and_then(RawParty::from_value);
        Some(Self {
            amount,
            paid_local_amount,
            paid_local_currency,
            trans_date,
            trans_time,
            trans_ref,
            country_code,
            sending_bank,
            receiving_bank,
            ref1,
            ref2,
            ref3,
            sender,
            receiver,
            extra,
        })
    }

    /// `transDate` parsed as a date.
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.trans_date.as_deref()?, "%Y%m%d").ok()
    }

    /// `transTime` parsed as a time.
    pub fn time(&self) -> Option<NaiveTime> {
        NaiveTime::parse_from_str(self.trans_time.as_deref()?, "%H:%M:%S").ok()
    }

    /// `amount` parsed into satang.
    pub fn amount_satang(&self) -> Option<i64> {
        parse_satang(self.amount.as_deref()?)
    }
}

/// Sender or receiver inside [`RawData`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawParty {
    /// Display name.
    pub display_name: Option<String>,
    /// Name.
    pub name: Option<String>,
    /// PromptPay proxy, if any.
    pub proxy: Option<RawAccount>,
    /// Bank account, if any.
    pub account: Option<RawAccount>,
    /// All other fields.
    pub extra: serde_json::Map<String, Value>,
}

impl RawParty {
    fn from_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let mut extra = obj.clone();
        let display_name = extra
            .remove("displayName")
            .and_then(|v| value_to_string(&v));
        let name = extra.remove("name").and_then(|v| value_to_string(&v));
        let proxy = extra
            .remove("proxy")
            .and_then(|v| RawAccount::from_value(&v));
        let account = extra
            .remove("account")
            .and_then(|v| RawAccount::from_value(&v));
        Some(Self {
            display_name,
            name,
            proxy,
            account,
            extra,
        })
    }
}

/// An account or proxy reference inside [`RawParty`].
///
/// The API sends `{"type": "...", "value": "..."}`, or a plain string on some
/// older slips. `null`, an empty string and an object whose `type` and `value`
/// are both empty become `None` on the parent.
#[derive(Debug, Clone, PartialEq)]
pub enum RawAccount {
    /// `{"type": ..., "value": ...}`.
    Typed {
        /// `"BANKAC"`, `"NATID"`, `"MSISDN"`, `"EWALLETID"` or `"BILLERID"`.
        kind: String,
        /// Account number or ID, usually masked. Can be empty.
        value: String,
    },
    /// A plain string.
    Text(String),
    /// Any other JSON shape.
    Other(Value),
}

impl RawAccount {
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Null => None,
            Value::String(s) if s.is_empty() => None,
            Value::String(s) => Some(Self::Text(s.clone())),
            Value::Object(o) => {
                let kind = o.get("type").and_then(value_to_string);
                let val = o.get("value").and_then(value_to_string);
                match (kind, val) {
                    (Some(kind), Some(value)) if kind.is_empty() && value.is_empty() => None,
                    (Some(kind), Some(value)) => Some(Self::Typed { kind, value }),
                    _ => Some(Self::Other(value.clone())),
                }
            }
            other => Some(Self::Other(other.clone())),
        }
    }

    /// The account/proxy value, regardless of shape.
    pub fn value(&self) -> Option<&str> {
        match self {
            Self::Typed { value, .. } | Self::Text(value) => Some(value),
            Self::Other(_) => None,
        }
    }

    /// The type, if the reference was typed.
    pub fn kind(&self) -> Option<&str> {
        match self {
            Self::Typed { kind, .. } => Some(kind),
            _ => None,
        }
    }
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// /usage
// ---------------------------------------------------------------------------

/// Maximum date range accepted by `/usage`, in days.
pub const MAX_USAGE_RANGE_DAYS: i64 = 92;

/// Breakdown granularity for `/usage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum GroupBy {
    /// Add a per-day breakdown in [`Usage::daily`].
    Day,
}

/// Body of `POST /api/v1/usage`. All fields are optional.
///
/// Dates are Asia/Bangkok calendar days and both ends are inclusive.
///
/// ```
/// use chrono::NaiveDate;
/// use hippopay::UsageRequest;
///
/// let req = UsageRequest::new()
///     .from_date(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap())
///     .to_date(NaiveDate::from_ymd_opt(2026, 11, 24).unwrap())
///     .daily();
/// assert_eq!(
///     serde_json::to_string(&req).unwrap(),
///     r#"{"from":"2026-11-01","to":"2026-11-24","groupBy":"day"}"#
/// );
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRequest {
    /// First day (inclusive). Default on the server: first day of the current month.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    /// Last day (inclusive). Default on the server: today. Cannot be in the future.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
    /// Set to [`GroupBy::Day`] to get [`Usage::daily`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_by: Option<GroupBy>,
}

impl UsageRequest {
    /// An empty request: current month to date, no breakdown.
    pub fn new() -> Self {
        Self::default()
    }

    /// A request for an inclusive date range.
    pub fn range(from: NaiveDate, to: NaiveDate) -> Self {
        Self {
            from: Some(from),
            to: Some(to),
            group_by: None,
        }
    }

    /// Sets the first day (inclusive).
    pub fn from_date(mut self, date: NaiveDate) -> Self {
        self.from = Some(date);
        self
    }

    /// Sets the last day (inclusive).
    pub fn to_date(mut self, date: NaiveDate) -> Self {
        self.to = Some(date);
        self
    }

    /// Requests a per-day breakdown (`groupBy: "day"`).
    pub fn daily(mut self) -> Self {
        self.group_by = Some(GroupBy::Day);
        self
    }

    /// Checks the constraints the server enforces that can be checked without
    /// knowing today's date in Bangkok: `from <= to` (error 1031) and a range of
    /// at most [`MAX_USAGE_RANGE_DAYS`] days (error 1032).
    ///
    /// The client does not call this automatically; the server is the
    /// authority.
    pub fn validate(&self) -> Result<(), String> {
        if let (Some(from), Some(to)) = (self.from, self.to) {
            if from > to {
                return Err(format!("from ({from}) is after to ({to})"));
            }
            let days = (to - from).num_days() + 1;
            if days > MAX_USAGE_RANGE_DAYS {
                return Err(format!(
                    "range of {days} days exceeds {MAX_USAGE_RANGE_DAYS} days"
                ));
            }
        }
        Ok(())
    }
}

/// Successful response data of `POST /api/v1/usage`.
///
/// Results can be up to 60 seconds old.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// First day of the range.
    pub from: NaiveDate,
    /// Last day of the range.
    pub to: NaiveDate,
    /// Timezone the days are counted in (`"Asia/Bangkok"`).
    #[serde(default, deserialize_with = "nullable_string")]
    pub timezone: String,
    #[serde(flatten)]
    /// Totals for the whole range.
    pub counts: UsageCounts,
    /// One entry per day (including zero days) when [`GroupBy::Day`] was requested;
    /// empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub daily: Vec<DailyUsage>,
}

/// Request counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageCounts {
    /// All verify requests: `success + duplicated + failed`.
    #[serde(default)]
    pub total: u64,
    /// New slips verified successfully. Each used 1 credit.
    #[serde(default)]
    pub success: u64,
    /// Slips verified before, answered from cache. Free.
    #[serde(default)]
    pub duplicated: u64,
    /// Slips that could not be verified. No credit used.
    #[serde(default)]
    pub failed: u64,
    /// Credits used (same as `success`).
    #[serde(default)]
    pub usage: u64,
}

/// One day of a [`Usage`] breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyUsage {
    /// The day (Asia/Bangkok).
    pub date: NaiveDate,
    /// Counters for this day.
    #[serde(flatten)]
    pub counts: UsageCounts,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn satang() {
        assert_eq!(parse_satang("100.38"), Some(10038));
        assert_eq!(parse_satang("100.3"), Some(10030));
        assert_eq!(parse_satang("100"), Some(10000));
        assert_eq!(parse_satang("1,250.50"), Some(125050));
        assert_eq!(parse_satang(".5"), Some(50));
        assert_eq!(parse_satang("100.380"), Some(10038));
        assert_eq!(parse_satang("100.385"), None);
        assert_eq!(parse_satang("-1"), None);
        assert_eq!(parse_satang(""), None);
        assert_eq!(parse_satang("abc"), None);
    }

    #[test]
    fn usage_request_validate() {
        let d = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        assert!(UsageRequest::range(d(11, 1), d(11, 24)).validate().is_ok());
        assert!(UsageRequest::range(d(11, 2), d(11, 1)).validate().is_err());
        // 92 days inclusive is fine, 93 is not.
        assert!(UsageRequest::range(d(1, 1), d(4, 2)).validate().is_ok());
        assert!(UsageRequest::range(d(1, 1), d(4, 3)).validate().is_err());
        assert!(UsageRequest::new().validate().is_ok());
        assert_eq!(serde_json::to_string(&UsageRequest::new()).unwrap(), "{}");
    }

    #[test]
    fn verify_request_json() {
        for (req, json) in [
            (VerifyRequest::new("0041"), r#"{"qrcode":"0041"}"#),
            (
                VerifyRequest::image([0xff, 0xd8, 0xff]),
                r#"{"image":"/9j/"}"#,
            ),
            (
                VerifyRequest::image_base64("data:image/png;base64,iVBO"),
                r#"{"image":"data:image/png;base64,iVBO"}"#,
            ),
            (
                VerifyRequest::image_url("https://x.example/a.jpg"),
                r#"{"imageUrl":"https://x.example/a.jpg"}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&req).unwrap(), json);
            assert_eq!(serde_json::from_str::<VerifyRequest>(json).unwrap(), req);
        }
    }

    #[test]
    fn verify_request_debug_omits_picture() {
        let dbg = format!("{:?}", VerifyRequest::image_base64("A".repeat(4096)));
        assert_eq!(dbg, "Image(<4096 base64 bytes>)");
    }

    #[test]
    fn raw_account_empty_object_is_none() {
        let v = serde_json::json!({ "type": "", "value": "" });
        assert_eq!(RawAccount::from_value(&v), None);
        // A known type with no number is still information.
        let v = serde_json::json!({ "type": "BANKAC", "value": "" });
        assert_eq!(RawAccount::from_value(&v).unwrap().kind(), Some("BANKAC"));
    }

    #[test]
    fn raw_data_mixed_shapes() {
        let v: Value = serde_json::json!({
            "amount": "100.38",
            "transTime": "22:09:59",
            "transDate": "20251005",
            "transRef": "015278220959BPP13419",
            "countryCode": "TH",
            "sendingBank": "004",
            "receivingBank": "006",
            "receiver": {
                "proxy": { "type": "NATID", "value": "xxxxxxxxx5678" },
                "displayName": "บริษัท ร้านค้าตัวอย่าง จำกัด",
                "name": "SAMPLE STORE COMPANY LTD",
                "account": ""
            },
            "sender": {
                "proxy": "",
                "displayName": "นาย สมชาย ใจดี",
                "name": "MR. Somchai Jaidee",
                "account": { "type": "BANKAC", "value": "xxxxx1234x" }
            },
            "ref1": "INV1",
            "ref2": "",
            "somethingNew": 1
        });
        let raw = RawData::from_value(&v).unwrap();
        assert_eq!(raw.amount_satang(), Some(10038));
        assert_eq!(raw.ref1.as_deref(), Some("INV1"));
        assert_eq!(raw.ref2, None);
        assert_eq!(raw.ref3, None);
        assert_eq!(raw.date(), NaiveDate::from_ymd_opt(2025, 10, 5));
        assert_eq!(raw.time(), NaiveTime::from_hms_opt(22, 9, 59));
        let recv = raw.receiver.unwrap();
        assert_eq!(recv.proxy.as_ref().unwrap().kind(), Some("NATID"));
        assert_eq!(recv.account, None);
        let send = raw.sender.unwrap();
        assert_eq!(send.proxy, None);
        assert_eq!(send.account.unwrap().value(), Some("xxxxx1234x"));
        assert_eq!(raw.extra.get("somethingNew"), Some(&Value::from(1)));
    }
}
