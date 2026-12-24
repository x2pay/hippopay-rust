//! Thai bank codes as used by the HippoPay Slip API.
//!
//! The API reports banks in two fields per party: a three-digit code
//! (`senderBankCode` / `receiverBankCode`) and a short name (`senderBank` /
//! `receiverBank`). The docs say to map on the code and to expect unknown
//! values: `receiverBankCode` can be empty, `000`, or a code not listed here,
//! and `receiverBank` is then missing.
//!
//! Note that **`011` and `074` both mean ttb** in this API (`074` here differs
//! from the Bank of Thailand's code 074), so both map to [`Bank::Ttb`].

use std::fmt;
use std::str::FromStr;

/// A Thai bank known to the HippoPay Slip API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Bank {
    /// `002` Bangkok Bank.
    Bbl,
    /// `004` Kasikornbank.
    Kbank,
    /// `006` Krung Thai Bank.
    Ktb,
    /// `011` (`TMB`) or `074` (`TTB`): TMBThanachart Bank.
    Ttb,
    /// `014` Siam Commercial Bank.
    Scb,
    /// `022` CIMB Thai Bank.
    Cimb,
    /// `024` United Overseas Bank (Thai).
    Uob,
    /// `025` Bank of Ayudhya (Krungsri).
    Bay,
    /// `030` Government Savings Bank.
    Gsb,
    /// `033` Government Housing Bank.
    Ghb,
    /// `034` Bank for Agriculture and Agricultural Cooperatives.
    Baac,
    /// `067` TISCO Bank.
    Tisco,
    /// `069` Kiatnakin Phatra Bank.
    Kkp,
    /// `070` ICBC (Thai).
    Icbc,
    /// `071` Thai Credit Bank.
    Tcrb,
    /// `073` Land and Houses Bank.
    LhBank,
    /// `088` CLICX Bank.
    Clicx,
}

/// One row of the bank code table from the API documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankInfo {
    /// Three-digit code, e.g. `"004"`.
    pub code: &'static str,
    /// Short bank value as sent by the API, e.g. `"KBANK"`.
    pub name: &'static str,
    /// Thai name.
    pub name_th: &'static str,
    /// English name.
    pub name_en: &'static str,
    /// The bank this row refers to.
    pub bank: Bank,
}

/// The full bank code table, in the order given by the documentation.
///
/// ttb appears twice (codes `011` / `TMB` and `074` / `TTB`).
pub const BANKS: &[BankInfo] = &[
    BankInfo {
        code: "002",
        name: "BBL",
        name_th: "ธนาคารกรุงเทพ จำกัด (มหาชน)",
        name_en: "BANGKOK BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Bbl,
    },
    BankInfo {
        code: "004",
        name: "KBANK",
        name_th: "ธนาคารกสิกรไทย จำกัด (มหาชน)",
        name_en: "KASIKORNBANK PUBLIC COMPANY LIMITED",
        bank: Bank::Kbank,
    },
    BankInfo {
        code: "006",
        name: "KTB",
        name_th: "ธนาคารกรุงไทย จำกัด (มหาชน)",
        name_en: "KRUNG THAI BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Ktb,
    },
    BankInfo {
        code: "011",
        name: "TMB",
        name_th: "ธนาคารทหารไทยธนชาต จำกัด (มหาชน)",
        name_en: "TMBTHANACHART BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Ttb,
    },
    BankInfo {
        code: "014",
        name: "SCB",
        name_th: "ธนาคารไทยพาณิชย์",
        name_en: "SIAM COMMERCIAL BANK",
        bank: Bank::Scb,
    },
    BankInfo {
        code: "022",
        name: "CIMB",
        name_th: "ธนาคาร ซีไอเอ็มบี ไทย จำกัด (มหาชน)",
        name_en: "CIMB THAI BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Cimb,
    },
    BankInfo {
        code: "024",
        name: "UOB",
        name_th: "ธนาคารยูโอบี จำกัด (มหาชน)",
        name_en: "UNITED OVERSEAS BANK (THAI)",
        bank: Bank::Uob,
    },
    BankInfo {
        code: "025",
        name: "BAY",
        name_th: "ธนาคารกรุงศรีอยุธยา จำกัด (มหาชน)",
        name_en: "BANK OF AYUDHYA PUBLIC COMPANY LIMITED",
        bank: Bank::Bay,
    },
    BankInfo {
        code: "030",
        name: "GSB",
        name_th: "ธนาคารออมสิน",
        name_en: "GOVERNMENT SAVINGS BANK",
        bank: Bank::Gsb,
    },
    BankInfo {
        code: "033",
        name: "GHB",
        name_th: "ธนาคารอาคารสงเคราะห์",
        name_en: "THE GOVERNMENT HOUSING BANK",
        bank: Bank::Ghb,
    },
    BankInfo {
        code: "034",
        name: "BAAC",
        name_th: "ธนาคารเพื่อการเกษตรและสหกรณ์การเกษตร",
        name_en: "BANK FOR AGRICULTURE AND AGRICULTURAL COOPERATIVES",
        bank: Bank::Baac,
    },
    BankInfo {
        code: "067",
        name: "TISCO",
        name_th: "ธนาคารทิสโก้ จำกัด (มหาชน)",
        name_en: "TISCO BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Tisco,
    },
    BankInfo {
        code: "069",
        name: "KKP",
        name_th: "ธนาคารเกียรตินาคินภัทร จำกัด (มหาชน)",
        name_en: "KIATNAKIN PHATRA BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Kkp,
    },
    BankInfo {
        code: "070",
        name: "ICBC",
        name_th: "ธนาคารไอซีบีซี (ไทย) จำกัด (มหาชน)",
        name_en: "INDUSTRIAL AND COMMERCIAL BANK OF CHINA (THAI) PUBLIC COMPANY LIMITED",
        bank: Bank::Icbc,
    },
    BankInfo {
        code: "071",
        name: "TCRB",
        name_th: "ธนาคารไทยเครดิต จำกัด (มหาชน)",
        name_en: "THAI CREDIT BANK",
        bank: Bank::Tcrb,
    },
    BankInfo {
        code: "073",
        name: "LHBANK",
        name_th: "ธนาคารแลนด์ แอนด์ เฮ้าส์ จำกัด (มหาชน)",
        name_en: "LAND AND HOUSES BANK PUBLIC COMPANY LIMITED",
        bank: Bank::LhBank,
    },
    BankInfo {
        code: "074",
        name: "TTB",
        name_th: "ธนาคารทหารไทยธนชาต จำกัด (มหาชน)",
        name_en: "TMBTHANACHART BANK PUBLIC COMPANY LIMITED",
        bank: Bank::Ttb,
    },
    BankInfo {
        code: "088",
        name: "CLICX",
        name_th: "ธนาคารคลิกซ์ จำกัด (มหาชน)",
        name_en: "CLICX BANK",
        bank: Bank::Clicx,
    },
];

impl Bank {
    /// Every bank variant.
    pub const ALL: &'static [Bank] = &[
        Bank::Bbl,
        Bank::Kbank,
        Bank::Ktb,
        Bank::Ttb,
        Bank::Scb,
        Bank::Cimb,
        Bank::Uob,
        Bank::Bay,
        Bank::Gsb,
        Bank::Ghb,
        Bank::Baac,
        Bank::Tisco,
        Bank::Kkp,
        Bank::Icbc,
        Bank::Tcrb,
        Bank::LhBank,
        Bank::Clicx,
    ];

    /// Looks up a bank by its three-digit API code (`"004"`, `"011"`, `"074"`, ...).
    ///
    /// Returns `None` for empty strings, `"000"` and codes not in the table.
    pub fn from_code(code: &str) -> Option<Bank> {
        let code = code.trim();
        BANKS.iter().find(|b| b.code == code).map(|b| b.bank)
    }

    /// Looks up a bank by its short API value (`"KBANK"`, `"TMB"`, `"TTB"`, ...),
    /// ignoring ASCII case.
    pub fn from_name(name: &str) -> Option<Bank> {
        let name = name.trim();
        BANKS
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(name))
            .map(|b| b.bank)
    }

    /// The table row for this bank. For [`Bank::Ttb`] this is the `074` / `TTB` row.
    pub fn info(self) -> &'static BankInfo {
        BANKS
            .iter()
            .rev() // so Ttb resolves to the current "074 / TTB" row
            .find(|b| b.bank == self)
            .expect("every Bank variant has a BANKS row")
    }

    /// The primary three-digit code (`"074"` for ttb).
    pub fn code(self) -> &'static str {
        self.info().code
    }

    /// Every code the API may use for this bank (`["011", "074"]` for ttb).
    pub fn codes(self) -> impl Iterator<Item = &'static str> {
        BANKS.iter().filter(move |b| b.bank == self).map(|b| b.code)
    }

    /// The short bank value, e.g. `"KBANK"` (`"TTB"` for ttb).
    pub fn short_name(self) -> &'static str {
        self.info().name
    }

    /// The Thai bank name.
    pub fn name_th(self) -> &'static str {
        self.info().name_th
    }

    /// The English bank name.
    pub fn name_en(self) -> &'static str {
        self.info().name_en
    }

    /// Resolves a bank from an API `(code, name)` pair: the code is tried first,
    /// as the docs advise, then the short name.
    pub fn resolve(code: Option<&str>, name: Option<&str>) -> Option<Bank> {
        code.and_then(Bank::from_code)
            .or_else(|| name.and_then(Bank::from_name))
    }
}

impl fmt::Display for Bank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.short_name())
    }
}

/// Error returned when parsing a [`Bank`] from a string fails.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown bank: {0:?}")]
pub struct UnknownBank(pub String);

impl FromStr for Bank {
    type Err = UnknownBank;

    /// Accepts either a three-digit code or a short name.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Bank::from_code(s)
            .or_else(|| Bank::from_name(s))
            .ok_or_else(|| UnknownBank(s.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttb_has_two_codes() {
        assert_eq!(Bank::from_code("011"), Some(Bank::Ttb));
        assert_eq!(Bank::from_code("074"), Some(Bank::Ttb));
        assert_eq!(Bank::from_name("TMB"), Some(Bank::Ttb));
        assert_eq!(Bank::from_name("ttb"), Some(Bank::Ttb));
        assert_eq!(Bank::Ttb.code(), "074");
        assert_eq!(Bank::Ttb.codes().collect::<Vec<_>>(), ["011", "074"]);
    }

    #[test]
    fn unknown_codes() {
        assert_eq!(Bank::from_code(""), None);
        assert_eq!(Bank::from_code("000"), None);
        assert_eq!(Bank::from_code("999"), None);
        assert!("nope".parse::<Bank>().is_err());
    }

    #[test]
    fn every_variant_has_a_row() {
        for bank in Bank::ALL {
            assert_eq!(Bank::from_code(bank.code()), Some(*bank));
            assert_eq!(bank.short_name().parse::<Bank>(), Ok(*bank));
        }
        assert_eq!(BANKS.len(), 18);
    }

    #[test]
    fn resolve_prefers_code() {
        assert_eq!(Bank::resolve(Some("004"), Some("KTB")), Some(Bank::Kbank));
        assert_eq!(Bank::resolve(Some("000"), Some("KTB")), Some(Bank::Ktb));
        assert_eq!(Bank::resolve(Some(""), None), None);
    }
}
