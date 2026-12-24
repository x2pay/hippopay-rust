//! Verify a slip from its QR code, a picture file or a link to a picture.
//!
//! ```bash
//! HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --example verify -- '<qr payload>'
//! HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --example verify -- slip.jpg
//! HIPPOPAY_BASE_URL=https://... HIPPOPAY_API_KEY=... cargo run --example verify -- https://cdn.example.com/slip.jpg
//! ```

use hippopay::{Client, Error};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let slip = std::env::args()
        .nth(1)
        .ok_or("usage: verify <qr payload | picture file | https link>")?;
    let client = Client::from_env()?;

    let result = if slip.starts_with("https://") {
        client.verify_image_url(slip).await
    } else if std::path::Path::new(&slip).is_file() {
        client.verify_image(std::fs::read(&slip)?).await
    } else {
        client.verify(slip).await
    };

    match result {
        Ok(slip) => {
            let d = &slip.data;
            if slip.is_duplicated() {
                println!("already verified before (no credit used)");
            }
            println!("transaction : {}", d.transaction_id);
            match d.amount_satang() {
                Some(a) => println!("amount      : {}.{:02} THB", a / 100, a % 100),
                None => println!("amount      : unknown"),
            }
            println!("date/time   : {}", d.date_time);
            println!(
                "sender      : {} / {} [{}]",
                d.sender_name,
                d.sender_name_en,
                d.sender_bank()
                    .map_or("unknown bank".into(), |b| b.name_en().to_string()),
            );
            println!(
                "receiver    : {} / {} [{}]",
                d.receiver_name,
                d.receiver_name_en,
                d.receiver_bank()
                    .map_or("unknown bank".into(), |b| b.name_en().to_string()),
            );
            if let Some(kind) = &d.receiver_proxy_type {
                println!(
                    "paid to     : {kind} {}",
                    d.receiver_promptpay.as_deref().unwrap_or_default()
                );
            }
        }
        Err(Error::Api(e)) if e.is_verification_failure() => {
            eprintln!("slip not verified (no credit used): {}", e.message);
            std::process::exit(2);
        }
        Err(Error::Api(e)) if e.is_insufficient_funds() => {
            eprintln!("out of credits");
            std::process::exit(3);
        }
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
