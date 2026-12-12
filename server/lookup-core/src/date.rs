//! Calendar dates from the host clock, which counts seconds since the Unix
//! epoch.

const SECONDS_PER_DAY: u64 = 86_400;

/// Whole days since 1970-01-01, in UTC.
pub fn day_number(epoch_seconds: u64) -> u64 {
    epoch_seconds / SECONDS_PER_DAY
}

/// The UTC date of a day number as `YYYY-MM-DD` (the proleptic Gregorian
/// calendar, by Howard Hinnant's `civil_from_days`).
pub fn iso_date(day_number: u64) -> String {
    let shifted = day_number + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_follow_the_calendar() {
        assert_eq!(iso_date(day_number(0)), "1970-01-01");
        assert_eq!(iso_date(day_number(951_782_400)), "2000-02-29");
        assert_eq!(iso_date(day_number(1_797_087_559)), "2026-12-12");
        assert_eq!(iso_date(day_number(1_798_761_599)), "2026-12-31");
        assert_eq!(iso_date(day_number(1_798_761_600)), "2027-01-01");
    }
}
