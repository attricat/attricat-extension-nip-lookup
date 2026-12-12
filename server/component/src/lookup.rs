//! Asking a register about a number, through the host's network broker, and
//! remembering the answer for the rest of the day.
//!
//! The Polish register allows 100 requests a day, so an answer is kept in
//! extension storage and reused until the UTC date changes; the register's
//! data is per day as well.

use std::collections::BTreeMap;

use attricat_extension::{Request, Response};
use attricat_nip_lookup_core::registers::{self, Unavailable};
use attricat_nip_lookup_core::{Company, Lookup, TaxNumber, date};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};

use crate::attricat::host::clock;
use crate::{log, network, storage};

/// The storage key prefix of remembered answers; the version changes when
/// [`Remembered`] does.
const CACHE_PREFIX: &str = "lookup/v1";
const METHOD: &str = "GET";
const LOG_WARN: &str = "warn";

/// What a lookup came to.
pub enum Answer {
    Found(Company),
    NotFound,
    /// The register refuses more requests for now.
    Limit,
    /// The register could not be reached or failed.
    Unavailable,
}

/// A register's answer and the day it was given.
#[derive(Serialize, Deserialize)]
struct Remembered {
    day: u64,
    lookup: Lookup,
}

impl From<Lookup> for Answer {
    fn from(lookup: Lookup) -> Self {
        match lookup {
            Lookup::Found(company) => Self::Found(company),
            Lookup::NotFound => Self::NotFound,
        }
    }
}

pub fn lookup(number: &TaxNumber) -> Answer {
    let day = date::day_number(clock::now().seconds);
    let key = format!("{CACHE_PREFIX}/{}", number.key());
    // The cache only saves requests: a storage failure is not the person's
    // problem.
    if let Ok(Some(entry)) = storage().get::<Remembered>(&key)
        && entry.value.day == day
    {
        return entry.value.lookup.into();
    }
    let query = registers::query(number, &date::iso_date(day));
    let request = Request {
        host_permission_id: query.host_permission_id.to_owned(),
        method: METHOD.to_owned(),
        url: query.url,
        headers: BTreeMap::from([("accept".to_owned(), "application/json".to_owned())]),
        ..Request::default()
    };
    let read = match network().send(&request) {
        Ok(Response::Response {
            status,
            body_base64,
            ..
        }) => {
            let body = BASE64.decode(body_base64).unwrap_or_default();
            registers::read(number, status, &String::from_utf8_lossy(&body))
        }
        Ok(Response::RateLimited { .. }) => Err(Unavailable::Limit),
        Ok(_) => Err(Unavailable::Failed(
            "the register could not be reached".into(),
        )),
        Err(error) => Err(Unavailable::Failed(error)),
    };
    match read {
        Ok(lookup) => {
            let remembered = Remembered { day, lookup };
            if let Err(error) = storage().set(&key, &remembered, None) {
                log(LOG_WARN, &format!("could not remember a lookup: {error}"));
            }
            remembered.lookup.into()
        }
        Err(Unavailable::Limit) => Answer::Limit,
        Err(Unavailable::Failed(reason)) => {
            // The number is not logged: a sole trader's NIP is personal data.
            log(LOG_WARN, &format!("lookup failed: {reason}"));
            Answer::Unavailable
        }
    }
}
