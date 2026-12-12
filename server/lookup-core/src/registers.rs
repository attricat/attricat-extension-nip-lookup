//! The two registers: where each is asked about a number, and how its answer
//! is read.
//!
//! - Poland: the Ministry of Finance's VAT taxpayer register ("Wykaz
//!   podatników VAT"), `GET /api/search/nip/{nip}?date=YYYY-MM-DD`.
//! - Other member states: the European Commission's VIES,
//!   `GET /rest-api/ms/{country}/vat/{number}`.

use serde::Deserialize;

use crate::address::{self, Address};
use crate::company::{Company, Lookup};
use crate::number::TaxNumber;

/// The manifest host permission for the Polish VAT taxpayer register.
pub const POLISH_PERMISSION: &str = "polish-vat-register";
/// The manifest host permission for VIES.
pub const VIES_PERMISSION: &str = "vies";

const POLISH_SEARCH_URL: &str = "https://wykazpodatnikowvat.mf.gov.pl/api/search/nip";
const VIES_URL: &str = "https://ec.europa.eu/taxation_customs/vies/rest-api/ms";

/// What VIES writes in place of a name or address a member state withholds.
const VIES_WITHHELD: &str = "---";
/// VIES's `userError` for a number that is registered.
const VIES_VALID: &str = "VALID";
/// VIES's `userError` for a number that is not.
const VIES_INVALID: &str = "INVALID";

/// One request to a register.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub host_permission_id: &'static str,
    pub url: String,
}

/// The request that asks about `number` as of `date` (`YYYY-MM-DD`).
pub fn query(number: &TaxNumber, date: &str) -> Query {
    match number {
        TaxNumber::Polish(nip) => Query {
            host_permission_id: POLISH_PERMISSION,
            url: format!("{POLISH_SEARCH_URL}/{nip}?date={date}"),
        },
        TaxNumber::Eu { country, number } => Query {
            host_permission_id: VIES_PERMISSION,
            url: format!("{VIES_URL}/{country}/vat/{number}"),
        },
    }
}

/// Why a register's answer could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The register refuses more requests for now.
    Limit,
    /// The register failed or answered something unreadable.
    Failed(String),
}

/// HTTP statuses the registers answer with.
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_TOO_MANY_REQUESTS: u16 = 429;

/// Reads a register's HTTP answer about `number`.
pub fn read(number: &TaxNumber, status: u16, body: &str) -> Result<Lookup, Unavailable> {
    match (number, status) {
        (_, STATUS_TOO_MANY_REQUESTS) => Err(Unavailable::Limit),
        (TaxNumber::Polish(_), STATUS_OK) => polish(body),
        // The register refuses a number it considers malformed.
        (TaxNumber::Polish(_), STATUS_BAD_REQUEST) => Ok(Lookup::NotFound),
        (TaxNumber::Eu { .. }, STATUS_OK) => vies(body),
        (_, status) => Err(Unavailable::Failed(format!(
            "the register answered HTTP {status}"
        ))),
    }
}

fn unreadable(error: serde_json::Error) -> Unavailable {
    Unavailable::Failed(format!("the register's answer is unreadable: {error}"))
}

fn filled(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

#[derive(Deserialize)]
struct PolishAnswer {
    result: PolishResult,
}

#[derive(Deserialize)]
struct PolishResult {
    subject: Option<PolishSubject>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PolishSubject {
    name: Option<String>,
    status_vat: Option<String>,
    regon: Option<String>,
    krs: Option<String>,
    /// A company's registered office.
    residence_address: Option<String>,
    /// A sole trader's place of business.
    working_address: Option<String>,
}

fn polish(body: &str) -> Result<Lookup, Unavailable> {
    let answer: PolishAnswer = serde_json::from_str(body).map_err(unreadable)?;
    let Some(subject) = answer.result.subject else {
        return Ok(Lookup::NotFound);
    };
    let Address {
        street,
        post_code,
        city,
    } = filled(subject.residence_address)
        .or(filled(subject.working_address))
        .map(|text| address::polish(&text))
        .unwrap_or_default();
    Ok(Lookup::Found(Company {
        name: filled(subject.name),
        street,
        post_code,
        city,
        regon: filled(subject.regon),
        krs: filled(subject.krs),
        vat_status: filled(subject.status_vat),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViesAnswer {
    is_valid: bool,
    user_error: Option<String>,
    name: Option<String>,
    address: Option<String>,
}

fn vies(body: &str) -> Result<Lookup, Unavailable> {
    let answer: ViesAnswer = serde_json::from_str(body).map_err(unreadable)?;
    // An invalid number and a member state that is down both come back as
    // `isValid: false`; `userError` tells them apart.
    match answer.user_error.as_deref() {
        Some(VIES_VALID) if answer.is_valid => {}
        Some(VIES_INVALID) => return Ok(Lookup::NotFound),
        other => {
            return Err(Unavailable::Failed(format!(
                "VIES answered {}",
                other.unwrap_or("without a result")
            )));
        }
    }
    let published = |text: Option<String>| filled(text).filter(|text| text != VIES_WITHHELD);
    let Address {
        street,
        post_code,
        city,
    } = published(answer.address)
        .map(|text| address::foreign(&text))
        .unwrap_or_default();
    Ok(Lookup::Found(Company {
        name: published(answer.name),
        street,
        post_code,
        city,
        ..Company::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nip() -> TaxNumber {
        TaxNumber::parse("7740001454").unwrap()
    }

    fn irish() -> TaxNumber {
        TaxNumber::parse("IE6388047V").unwrap()
    }

    #[test]
    fn each_number_goes_to_its_register() {
        assert_eq!(
            query(&nip(), "2026-12-12"),
            Query {
                host_permission_id: POLISH_PERMISSION,
                url:
                    "https://wykazpodatnikowvat.mf.gov.pl/api/search/nip/7740001454?date=2026-12-12"
                        .into()
            }
        );
        assert_eq!(
            query(&irish(), "2026-12-12"),
            Query {
                host_permission_id: VIES_PERMISSION,
                url: "https://ec.europa.eu/taxation_customs/vies/rest-api/ms/IE/vat/6388047V"
                    .into()
            }
        );
    }

    #[test]
    fn a_polish_company_is_read_with_its_registered_office() {
        let body = r#"{"result":{"subject":{"name":"PRZYKŁAD SPÓŁKA AKCYJNA","nip":"7740001454",
            "statusVat":"Czynny","regon":"610188201","pesel":null,"krs":"0000028860",
            "residenceAddress":"CHEMIKÓW 7, 09-411 PŁOCK","workingAddress":null,
            "representatives":[],"accountNumbers":["30102010260000140203550589"],
            "hasVirtualAccounts":true},"requestDateTime":"12-12-2026 15:59:51","requestId":"x"}}"#;
        assert_eq!(
            read(&nip(), 200, body),
            Ok(Lookup::Found(Company {
                name: Some("PRZYKŁAD SPÓŁKA AKCYJNA".into()),
                street: Some("CHEMIKÓW 7".into()),
                post_code: Some("09-411".into()),
                city: Some("PŁOCK".into()),
                regon: Some("610188201".into()),
                krs: Some("0000028860".into()),
                vat_status: Some("Czynny".into()),
            }))
        );
    }

    #[test]
    fn a_sole_trader_is_read_with_the_place_of_business() {
        let body = r#"{"result":{"subject":{"name":"JAN PRZYKŁADOWY","statusVat":"Zwolniony",
            "regon":"123456785","krs":null,"residenceAddress":null,
            "workingAddress":"RYNEK 1, 31-042 KRAKÓW"}}}"#;
        let Ok(Lookup::Found(company)) = read(&nip(), 200, body) else {
            panic!("not found");
        };
        assert_eq!(company.city.as_deref(), Some("KRAKÓW"));
        assert_eq!(company.krs, None);
        assert_eq!(company.vat_status.as_deref(), Some("Zwolniony"));
    }

    #[test]
    fn a_number_the_polish_register_does_not_know_is_not_found() {
        let body = r#"{"result":{"subject":null,"requestDateTime":"x","requestId":"y"}}"#;
        assert_eq!(read(&nip(), 200, body), Ok(Lookup::NotFound));
        let refused = r#"{"message":"Nieprawidłowy NIP.","code":"WL-115"}"#;
        assert_eq!(read(&nip(), 400, refused), Ok(Lookup::NotFound));
    }

    #[test]
    fn a_register_that_cannot_answer_is_unavailable() {
        assert_eq!(read(&nip(), 429, ""), Err(Unavailable::Limit));
        assert_eq!(read(&irish(), 429, ""), Err(Unavailable::Limit));
        assert!(matches!(read(&nip(), 503, ""), Err(Unavailable::Failed(_))));
        assert!(matches!(
            read(&nip(), 200, "<html>"),
            Err(Unavailable::Failed(_))
        ));
    }

    #[test]
    fn vies_answers_are_read() {
        let valid = r#"{"isValid":true,"userError":"VALID","name":"EXAMPLE LIMITED",
            "address":"HIGH STREET 5\nD02 X285 DUBLIN","vatNumber":"6388047V"}"#;
        assert_eq!(
            read(&irish(), 200, valid),
            Ok(Lookup::Found(Company {
                name: Some("EXAMPLE LIMITED".into()),
                street: Some("HIGH STREET 5".into()),
                post_code: Some("D02 X285".into()),
                city: Some("DUBLIN".into()),
                ..Company::default()
            }))
        );
        let withheld = r#"{"isValid":true,"userError":"VALID","name":"---","address":"---"}"#;
        assert_eq!(
            read(&irish(), 200, withheld),
            Ok(Lookup::Found(Company::default()))
        );
        let invalid = r#"{"isValid":false,"userError":"INVALID","name":"---","address":"---"}"#;
        assert_eq!(read(&irish(), 200, invalid), Ok(Lookup::NotFound));
        let down = r#"{"isValid":false,"userError":"MS_UNAVAILABLE","name":"---","address":"---"}"#;
        assert_eq!(
            read(&irish(), 200, down),
            Err(Unavailable::Failed("VIES answered MS_UNAVAILABLE".into()))
        );
    }
}
