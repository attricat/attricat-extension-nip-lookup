//! What a register knows about a company, and the record fields it fills.

use serde::{Deserialize, Serialize};

/// A record field the lookup can fill. A blueprint uses these attribute
/// codes; the manifest's form assists declare the same ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Street,
    PostCode,
    City,
    Regon,
    Krs,
}

impl Field {
    pub const ALL: [Self; 6] = [
        Self::Name,
        Self::Street,
        Self::PostCode,
        Self::City,
        Self::Regon,
        Self::Krs,
    ];

    /// The attribute code of the field.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Street => "street",
            Self::PostCode => "post_code",
            Self::City => "city",
            Self::Regon => "regon",
            Self::Krs => "krs",
        }
    }
}

/// The attribute code of the field holding the tax number.
pub const NUMBER_FIELD: &str = "nip";

/// A company as a register describes it. A field the register does not
/// publish is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    pub name: Option<String>,
    pub street: Option<String>,
    pub post_code: Option<String>,
    pub city: Option<String>,
    pub regon: Option<String>,
    pub krs: Option<String>,
    /// The Polish VAT register's status of the taxpayer, in its own words.
    pub vat_status: Option<String>,
}

impl Company {
    pub fn value(&self, field: Field) -> Option<&str> {
        match field {
            Field::Name => &self.name,
            Field::Street => &self.street,
            Field::PostCode => &self.post_code,
            Field::City => &self.city,
            Field::Regon => &self.regon,
            Field::Krs => &self.krs,
        }
        .as_deref()
    }
}

/// A register's answer about one number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", content = "company", rename_all = "snake_case")]
pub enum Lookup {
    Found(Company),
    /// The register has no company with this number.
    NotFound,
}
