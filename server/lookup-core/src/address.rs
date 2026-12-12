//! Splitting a register's one-line address into street, post code and city.

/// An address in separate fields; a part that could not be told apart is
/// `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    pub street: Option<String>,
    pub post_code: Option<String>,
    pub city: Option<String>,
}

/// The characters of a Polish post code, `00-000`.
const POLISH_POST_CODE_CHARS: usize = 6;
/// Where the hyphen of a Polish post code is.
const POLISH_POST_CODE_HYPHEN: usize = 2;

fn filled(text: &str) -> Option<String> {
    let text = text.trim().trim_matches(',').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Splits a Polish address such as `CHEMIKÓW 7, 09-411 PŁOCK` at its post
/// code. Without a post code the whole address is the street.
pub fn polish(address: &str) -> Address {
    let address = address.replace('\n', ", ");
    let characters: Vec<(usize, char)> = address.char_indices().collect();
    let is_post_code = |start: usize| {
        (0..POLISH_POST_CODE_CHARS).all(|offset| {
            let character = characters[start + offset].1;
            if offset == POLISH_POST_CODE_HYPHEN {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        }) && start
            .checked_sub(1)
            .is_none_or(|before| !characters[before].1.is_ascii_digit())
            && characters
                .get(start + POLISH_POST_CODE_CHARS)
                .is_none_or(|after| !after.1.is_ascii_digit())
    };
    let found = (0..=characters.len().saturating_sub(POLISH_POST_CODE_CHARS))
        .rev()
        .filter(|_| characters.len() >= POLISH_POST_CODE_CHARS)
        .find(|start| is_post_code(*start));
    let Some(start) = found else {
        return Address {
            street: filled(&address),
            ..Address::default()
        };
    };
    let from = characters[start].0;
    let to = characters
        .get(start + POLISH_POST_CODE_CHARS)
        .map_or(address.len(), |(index, _)| *index);
    Address {
        street: filled(&address[..from]),
        post_code: Some(address[from..to].to_owned()),
        city: filled(&address[to..]),
    }
}

/// Splits an address VIES gives for another member state. Formats differ by
/// country, so this is a best effort: with several lines, the last one is
/// read as post code and city, the post code being its leading words that
/// hold a digit; a single line is the street.
pub fn foreign(address: &str) -> Address {
    let lines: Vec<&str> = address
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let Some((last, street)) = lines.split_last().filter(|(_, street)| !street.is_empty()) else {
        return Address {
            street: filled(address),
            ..Address::default()
        };
    };
    let words: Vec<&str> = last.split_whitespace().collect();
    let post_code_words = words
        .iter()
        .take_while(|word| word.chars().any(|character| character.is_ascii_digit()))
        .count();
    Address {
        street: filled(&street.join(", ")),
        post_code: filled(&words[..post_code_words].join(" ")),
        city: filled(&words[post_code_words..].join(" ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(street: Option<&str>, post_code: Option<&str>, city: Option<&str>) -> Address {
        Address {
            street: street.map(str::to_owned),
            post_code: post_code.map(str::to_owned),
            city: city.map(str::to_owned),
        }
    }

    #[test]
    fn polish_addresses_split_at_the_post_code() {
        assert_eq!(
            polish("CHEMIKÓW 7, 09-411 PŁOCK"),
            address(Some("CHEMIKÓW 7"), Some("09-411"), Some("PŁOCK"))
        );
        assert_eq!(
            polish("UL. ŻÓŁTA 12/3\n00-950 ŁÓDŹ"),
            address(Some("UL. ŻÓŁTA 12/3"), Some("00-950"), Some("ŁÓDŹ"))
        );
        // A building number that looks like a post code is not one.
        assert_eq!(
            polish("DŁUGA 12-345, 31-147 KRAKÓW"),
            address(Some("DŁUGA 12-345"), Some("31-147"), Some("KRAKÓW"))
        );
        assert_eq!(
            polish("05-500 PIASECZNO"),
            address(None, Some("05-500"), Some("PIASECZNO"))
        );
    }

    #[test]
    fn a_polish_address_without_a_post_code_is_a_street() {
        assert_eq!(polish("RYNEK 1"), address(Some("RYNEK 1"), None, None));
        assert_eq!(polish("  "), address(None, None, None));
        assert_eq!(
            polish("A 123-4567"),
            address(Some("A 123-4567"), None, None)
        );
    }

    #[test]
    fn foreign_addresses_use_their_last_line() {
        assert_eq!(
            foreign("Musterstr. 1\n12345 Berlin"),
            address(Some("Musterstr. 1"), Some("12345"), Some("Berlin"))
        );
        assert_eq!(
            foreign("BUILDING 2\nHIGH STREET 5\nSW1A 1AA LONDON\n"),
            address(
                Some("BUILDING 2, HIGH STREET 5"),
                Some("SW1A 1AA"),
                Some("LONDON")
            )
        );
        assert_eq!(
            foreign("RUE DE LA LOI 1\nBRUXELLES"),
            address(Some("RUE DE LA LOI 1"), None, Some("BRUXELLES"))
        );
        assert_eq!(
            foreign("3RD FLOOR, GORDON HOUSE, BARROW STREET, DUBLIN 4"),
            address(
                Some("3RD FLOOR, GORDON HOUSE, BARROW STREET, DUBLIN 4"),
                None,
                None
            )
        );
    }
}
