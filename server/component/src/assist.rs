//! The form assists: when the tax number in a record form changes, propose
//! the company's name, address and registry numbers.
//!
//! The manifest declares two assists that share this command, so a blueprint
//! lists the one whose fields it has. The host passes only the listed
//! assist's fields, and only those are proposed.

use attricat_extension::form_assist::{Context, Proposals};
use attricat_nip_lookup_core::company::NUMBER_FIELD;
use attricat_nip_lookup_core::{Field, TaxNumber, texts};
use serde_json::Value;

use crate::lookup::{self, Answer};

/// A field's value as text: a number field may hold the NIP as an integer.
pub fn text(value: Option<&Value>) -> Option<String> {
    let text = match value? {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

pub fn propose(payload: &str) -> Result<String, String> {
    let context = Context::from_payload(payload)?;
    let mut proposals = Proposals::new();
    // A number still being typed, an unknown one and a register that cannot
    // answer all leave the form as it is.
    let Some(number) = text(context.value(NUMBER_FIELD))
        .as_deref()
        .and_then(TaxNumber::parse)
    else {
        return proposals.to_json();
    };
    let Answer::Found(company) = lookup::lookup(&number) else {
        return proposals.to_json();
    };
    for field in Field::ALL {
        let code = field.code();
        if !context.values.contains_key(code) || context.edited(code) {
            continue;
        }
        let Some(value) = company.value(field) else {
            continue;
        };
        if context.text(code) == Some(value) {
            continue;
        }
        if field == Field::Name {
            proposals.propose_with_note(code, value, &texts::source_note(&number, &company))?;
        } else {
            proposals.propose(code, value)?;
        }
    }
    proposals.to_json()
}
