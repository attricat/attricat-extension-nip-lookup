//! The **Fill from register** record action: look the saved record's tax
//! number up and write the fields that differ from the register.
//!
//! Unlike the form assists it writes, so it replaces what the record holds.
//! A field the register does not publish is left alone.

use attricat_extension::{Batch, Host, Intent, IntentOutcome, IntentStatus, Scalar};
use attricat_nip_lookup_core::company::NUMBER_FIELD;
use attricat_nip_lookup_core::texts::{Language, Outcome};
use attricat_nip_lookup_core::{Field, TaxNumber};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::GeneratedHost;
use crate::assist::text;
use crate::attricat::host::clock;
use crate::lookup::{self, Answer};

/// The context values are read and written in when the page has none.
const DEFAULT_CONTEXT: &str = "default";
/// The value type the filled fields must have.
const STRING_TYPE: &str = "string";
const WRITE_OPERATION: &str = "attricat.command.v1";

/// The action context the host passes.
#[derive(Deserialize)]
struct ActionContext {
    record_ids: Vec<String>,
    context_id: Option<String>,
    locale: Option<String>,
}

fn read(request: Value) -> Result<Value, String> {
    attricat_extension::read(&GeneratedHost, request)
}

pub fn fill(payload: &str) -> Result<String, String> {
    let context: ActionContext = attricat_extension::decode(payload)?;
    let record_id = context
        .record_ids
        .first()
        .ok_or("the action needs a record")?;
    let outcome = fill_record(record_id, context.context_id)?;
    attricat_extension::encode(&json!({
        "notification": {
            "message": outcome.message(Language::of(context.locale.as_deref())),
            "severity": outcome.severity().as_str(),
        },
        "refresh": outcome.changed(),
    }))
}

fn fill_record(record_id: &str, context_id: Option<String>) -> Result<Outcome, String> {
    let context_id = match context_id {
        Some(id) => id,
        None => read(json!({"operation": "context", "code": DEFAULT_CONTEXT}))?["id"]
            .as_str()
            .ok_or("the default context was not found")?
            .to_owned(),
    };
    let record = read(json!({"operation": "record", "record_id": record_id,
        "context_id": context_id}))?;
    let current = |code: &str| text(record["resolved_values"]["values"][code].get("value"));
    let fields: Vec<Field> = Field::ALL
        .into_iter()
        .filter(|field| {
            record["blueprint"]["attributes"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|attribute| {
                    attribute["code"] == field.code() && attribute["value_type"] == STRING_TYPE
                })
        })
        .collect();
    if fields.is_empty() {
        return Ok(Outcome::NoFields);
    }
    let Some(typed) = current(NUMBER_FIELD) else {
        return Ok(Outcome::NoNumber);
    };
    let Some(number) = TaxNumber::parse(&typed) else {
        return Ok(Outcome::InvalidNumber(typed));
    };
    let company = match lookup::lookup(&number) {
        Answer::Found(company) => company,
        Answer::NotFound => return Ok(Outcome::NotFound),
        Answer::Limit => return Ok(Outcome::Limit),
        Answer::Unavailable => return Ok(Outcome::Unavailable),
    };
    let changes: Vec<Scalar> = fields
        .into_iter()
        .filter_map(|field| {
            let value = company.value(field)?;
            (current(field.code()).as_deref() != Some(value))
                .then(|| Scalar::new(field.code(), &context_id, value))
        })
        .collect();
    if changes.is_empty() {
        return Ok(Outcome::UpToDate);
    }
    // Each click is its own write: the key only has to differ between them.
    let now = clock::now();
    let key = format!("fill:{record_id}:{}.{}", now.seconds, now.nanoseconds);
    let batch = Batch::new(&key, vec![Intent::update(&key, record_id, &changes)]);
    let outcomes: Vec<IntentOutcome> =
        attricat_extension::decode(&GeneratedHost.call(WRITE_OPERATION, &batch.to_request())?)?;
    match outcomes.first() {
        Some(outcome)
            if matches!(
                outcome.status,
                IntentStatus::Applied | IntentStatus::AlreadyApplied
            ) =>
        {
            Ok(Outcome::Filled(changes.len()))
        }
        Some(outcome) => Err(outcome
            .error
            .clone()
            .unwrap_or_else(|| "the record could not be updated".into())),
        None => Err("the record could not be updated".into()),
    }
}
