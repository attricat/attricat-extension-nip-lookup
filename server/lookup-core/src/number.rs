//! Tax numbers: a Polish NIP, or the VAT number of another EU member state
//! written with its country prefix.

/// How many digits a NIP has.
const NIP_DIGITS: usize = 10;
/// The weight of each of a NIP's first nine digits in its check digit.
const NIP_WEIGHTS: [u32; 9] = [6, 5, 7, 2, 3, 4, 5, 6, 7];
/// The NIP check digit is the weighted sum modulo this; a remainder of 10
/// never is one.
const NIP_MODULUS: u32 = 11;
/// The prefix of Polish VAT numbers.
const POLAND: &str = "PL";
/// The prefixes VIES answers for, other than Poland: the member states
/// (Greece as `EL`) and Northern Ireland (`XI`).
const VIES_COUNTRIES: [&str; 27] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "EL", "ES", "FI", "FR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PT", "RO", "SE", "SI", "SK", "XI",
];
/// The shortest and longest VAT number VIES accepts, without the prefix.
const VIES_NUMBER_CHARS: std::ops::RangeInclusive<usize> = 2..=12;

/// A tax number a register can be asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaxNumber {
    /// A NIP: ten digits with a valid check digit.
    Polish(String),
    /// A VAT number of another member state, without its prefix.
    Eu { country: String, number: String },
}

impl TaxNumber {
    /// Reads what a person typed: spaces, hyphens and dots are ignored and
    /// letters may be in either case. A number without a country prefix is a
    /// NIP. `None` when it is not a number a register can be asked about,
    /// which includes a NIP still being typed.
    pub fn parse(input: &str) -> Option<Self> {
        let compact: String = input
            .chars()
            .filter(|character| !matches!(character, ' ' | '-' | '.' | '\u{a0}'))
            .map(|character| character.to_ascii_uppercase())
            .collect();
        if !compact
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
        {
            return None;
        }
        let prefix_len = compact
            .chars()
            .take(2)
            .take_while(char::is_ascii_alphabetic)
            .count();
        let (country, number) = match prefix_len {
            2 => compact.split_at(2),
            0 => (POLAND, compact.as_str()),
            _ => return None,
        };
        if country == POLAND {
            return is_nip(number).then(|| Self::Polish(number.to_owned()));
        }
        (VIES_COUNTRIES.contains(&country) && VIES_NUMBER_CHARS.contains(&number.len())).then(
            || Self::Eu {
                country: country.to_owned(),
                number: number.to_owned(),
            },
        )
    }

    /// The ISO 3166 code of the number's country.
    pub fn country_code(&self) -> &str {
        match self {
            Self::Polish(_) => POLAND,
            // VIES names Greece and Northern Ireland by its own prefixes.
            Self::Eu { country, .. } => match country.as_str() {
                "EL" => "GR",
                "XI" => "GB",
                other => other,
            },
        }
    }

    /// A stable name for the number, used as its cache key.
    pub fn key(&self) -> String {
        match self {
            Self::Polish(number) => format!("{POLAND}/{number}"),
            Self::Eu { country, number } => format!("{country}/{number}"),
        }
    }
}

fn is_nip(number: &str) -> bool {
    let digits: Vec<u32> = number
        .chars()
        .filter_map(|digit| digit.to_digit(10))
        .collect();
    if digits.len() != NIP_DIGITS || number.len() != NIP_DIGITS {
        return false;
    }
    let sum: u32 = NIP_WEIGHTS
        .iter()
        .zip(&digits)
        .map(|(weight, digit)| weight * digit)
        .sum();
    sum % NIP_MODULUS == digits[NIP_DIGITS - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nip_is_read_however_it_is_written() {
        let nip = Some(TaxNumber::Polish("7740001454".into()));
        assert_eq!(TaxNumber::parse("7740001454"), nip);
        assert_eq!(TaxNumber::parse(" 774-000-14-54 "), nip);
        assert_eq!(TaxNumber::parse("pl 774 000 14 54"), nip);
    }

    #[test]
    fn an_unfinished_or_mistyped_nip_is_not_looked_up() {
        assert_eq!(TaxNumber::parse(""), None);
        assert_eq!(TaxNumber::parse("77400014"), None);
        assert_eq!(TaxNumber::parse("7740001455"), None);
        // The weighted sum leaves 10, which no check digit equals.
        assert_eq!(TaxNumber::parse("1234567890"), None);
        assert_eq!(TaxNumber::parse("77400O1454"), None);
        assert_eq!(TaxNumber::parse("7740001454/1"), None);
    }

    #[test]
    fn other_member_states_need_their_prefix() {
        assert_eq!(
            TaxNumber::parse("ie 6388047V"),
            Some(TaxNumber::Eu {
                country: "IE".into(),
                number: "6388047V".into()
            })
        );
        assert_eq!(TaxNumber::parse("US123456789"), None);
        assert_eq!(TaxNumber::parse("DE1"), None);
        assert_eq!(TaxNumber::parse("D123456789"), None);
    }

    #[test]
    fn countries_and_keys() {
        let greek = TaxNumber::parse("EL123456789").unwrap();
        assert_eq!(greek.country_code(), "GR");
        assert_eq!(greek.key(), "EL/123456789");
        let polish = TaxNumber::parse("7740001454").unwrap();
        assert_eq!(polish.country_code(), "PL");
        assert_eq!(polish.key(), "PL/7740001454");
    }
}
