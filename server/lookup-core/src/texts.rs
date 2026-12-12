//! What the record action tells the person, in English and Polish, and the
//! note a form proposal carries.

use crate::company::Company;
use crate::number::TaxNumber;

/// The languages the extension speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Polish,
}

impl Language {
    /// The language for a viewer's locale such as `pl` or `pl-PL`; English
    /// for any other.
    pub fn of(locale: Option<&str>) -> Self {
        match locale.and_then(|locale| locale.split(['-', '_']).next()) {
            Some(code) if code.eq_ignore_ascii_case("pl") => Self::Polish,
            _ => Self::English,
        }
    }
}

/// How the record action ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// This many fields were written.
    Filled(usize),
    /// Every field already held the register's value.
    UpToDate,
    /// The record's number field is empty.
    NoNumber,
    /// The record's number is not one a register can be asked about.
    InvalidNumber(String),
    /// The register has no company with the number.
    NotFound,
    /// The record has none of the fields the lookup fills.
    NoFields,
    /// The register refuses more requests for now.
    Limit,
    /// The register failed.
    Unavailable,
}

/// A host notification's severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Success,
    Info,
    Warning,
    Error,
}

impl Severity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

impl Outcome {
    pub fn severity(&self) -> Severity {
        match self {
            Self::Filled(_) => Severity::Success,
            Self::UpToDate => Severity::Info,
            Self::NoNumber | Self::InvalidNumber(_) | Self::NotFound | Self::NoFields => {
                Severity::Warning
            }
            Self::Limit | Self::Unavailable => Severity::Error,
        }
    }

    /// Whether the host should reload the record.
    pub fn changed(&self) -> bool {
        matches!(self, Self::Filled(_))
    }

    pub fn message(&self, language: Language) -> String {
        use Language::{English, Polish};
        match (self, language) {
            (Self::Filled(count), English) => format!("Fields filled from the register: {count}."),
            (Self::Filled(count), Polish) => format!("Pola uzupełnione z rejestru: {count}."),
            (Self::UpToDate, English) => "The record already matches the register.".into(),
            (Self::UpToDate, Polish) => "Rekord jest zgodny z rejestrem.".into(),
            (Self::NoNumber, English) => "Enter a tax number in the NIP field first.".into(),
            (Self::NoNumber, Polish) => "Najpierw wpisz numer w polu NIP.".into(),
            (Self::InvalidNumber(number), English) => {
                format!("“{number}” is not a valid NIP or EU VAT number.")
            }
            (Self::InvalidNumber(number), Polish) => {
                format!("„{number}” nie jest poprawnym numerem NIP ani numerem VAT UE.")
            }
            (Self::NotFound, English) => "The register has no company with this number.".into(),
            (Self::NotFound, Polish) => "W rejestrze nie ma firmy o tym numerze.".into(),
            (Self::NoFields, English) => {
                "This record has none of the fields the lookup fills.".into()
            }
            (Self::NoFields, Polish) => {
                "Ten rekord nie ma żadnego z pól, które uzupełnia wyszukiwanie.".into()
            }
            (Self::Limit, English) => {
                "The register's request limit is used up. Try again later.".into()
            }
            (Self::Limit, Polish) => {
                "Limit zapytań do rejestru został wyczerpany. Spróbuj ponownie później.".into()
            }
            (Self::Unavailable, English) => {
                "The register did not answer. Try again in a moment.".into()
            }
            (Self::Unavailable, Polish) => {
                "Rejestr nie odpowiedział. Spróbuj ponownie za chwilę.".into()
            }
        }
    }
}

/// The note under a proposed company name: where it comes from. The form
/// assist is not told the viewer's language, so the note is in English.
pub fn source_note(number: &TaxNumber, company: &Company) -> String {
    match (number, &company.vat_status) {
        (TaxNumber::Polish(_), Some(status)) => format!("Polish VAT register, status: {status}"),
        (TaxNumber::Polish(_), None) => "Polish VAT register".into(),
        (TaxNumber::Eu { .. }, _) => "VIES, the EU's VAT number register".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_follows_the_locale() {
        assert_eq!(Language::of(Some("pl")), Language::Polish);
        assert_eq!(Language::of(Some("pl-PL")), Language::Polish);
        assert_eq!(Language::of(Some("en-GB")), Language::English);
        assert_eq!(Language::of(Some("de")), Language::English);
        assert_eq!(Language::of(None), Language::English);
    }

    #[test]
    fn outcomes_read_in_both_languages() {
        assert_eq!(
            Outcome::Filled(3).message(Language::Polish),
            "Pola uzupełnione z rejestru: 3."
        );
        assert_eq!(
            Outcome::InvalidNumber("12".into()).message(Language::English),
            "“12” is not a valid NIP or EU VAT number."
        );
        assert!(Outcome::Filled(1).changed());
        assert!(!Outcome::UpToDate.changed());
        assert_eq!(Outcome::Limit.severity().as_str(), "error");
    }

    #[test]
    fn the_note_names_the_register() {
        let polish = TaxNumber::parse("7740001454").unwrap();
        let company = Company {
            vat_status: Some("Czynny".into()),
            ..Company::default()
        };
        assert_eq!(
            source_note(&polish, &company),
            "Polish VAT register, status: Czynny"
        );
        let irish = TaxNumber::parse("IE6388047V").unwrap();
        assert_eq!(
            source_note(&irish, &Company::default()),
            "VIES, the EU's VAT number register"
        );
    }
}
