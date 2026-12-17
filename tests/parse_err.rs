//! Integration tests for parse errors.

use std::time::Duration;
use timekit::format::{DurationFormatter, FormatStyle, Precision};
use timekit::{parse, Error};

#[test]
fn test_empty_input() {
    assert_eq!(parse(""), Err(Error::EmptyInput));
    assert_eq!(parse(" \t\n"), Err(Error::EmptyInput));
}

#[test]
fn test_invalid_character() {
    assert_eq!(
        parse("1.5h"),
        Err(Error::InvalidCharacter {
            character: '.',
            position: 1
        })
    );
    assert!(matches!(parse("-1h"), Err(Error::InvalidCharacter { .. })));
}

#[test]
fn test_invalid_unit_reports_position_in_original_input() {
    assert_eq!(
        parse("   2h 10q"),
        Err(Error::InvalidUnit {
            unit: "q".to_string(),
            position: 8
        })
    );
}

#[test]
fn test_number_overflow() {
    assert!(matches!(
        parse("99999999999999999999999s"),
        Err(Error::InvalidNumber { position: 0, .. })
    ));
}

#[test]
fn test_duration_overflow() {
    assert_eq!(parse("18446744073709551615d"), Err(Error::DurationOverflow));
    assert_eq!(
        parse("18446744073709551615s 1m"),
        Err(Error::DurationOverflow)
    );
}

#[test]
fn test_missing_unit() {
    assert!(matches!(
        parse("30"),
        Err(Error::UnexpectedEndOfInput { .. })
    ));
    assert!(matches!(
        parse("1h 30"),
        Err(Error::UnexpectedEndOfInput { .. })
    ));
}

#[test]
fn test_unexpected_token() {
    assert_eq!(
        parse("min"),
        Err(Error::UnexpectedToken {
            found: "min".to_string(),
            expected: "number".to_string(),
            position: 0
        })
    );
}

#[test]
fn test_duplicate_aliases() {
    assert!(matches!(
        parse("1h 1hour"),
        Err(Error::DuplicateUnit { .. })
    ));
    assert!(matches!(parse("1m 2min"), Err(Error::DuplicateUnit { .. })));
}

#[test]
fn test_malformed_clock() {
    for input in ["1::30", ":1:30", "1:30:", "1:2:3:4", "12", "1:30h"] {
        assert!(parse(input).is_err(), "expected error for {input:?}");
    }
    assert!(matches!(
        parse("1:00:60"),
        Err(Error::ValueOutOfRange { .. })
    ));
    assert!(matches!(
        parse("1:60:00"),
        Err(Error::ValueOutOfRange { .. })
    ));
}

#[test]
fn test_error_messages() {
    assert_eq!(
        parse("min").unwrap_err().to_string(),
        "unexpected 'min' at position 0, expected number"
    );
    assert_eq!(
        parse("01:75").unwrap_err().to_string(),
        "seconds value 75 exceeds maximum of 59"
    );
}

#[test]
fn test_full_precision_roundtrip() {
    let formatter = DurationFormatter::new()
        .style(FormatStyle::Spaced)
        .precision(Precision::Full);
    for d in [
        Duration::new(0, 1),
        Duration::new(93_784, 5_006_007),
        Duration::from_millis(1_500),
        Duration::from_secs(86_400 * 365),
    ] {
        let text = formatter.format(d).unwrap();
        assert_eq!(parse(&text).unwrap(), d, "roundtrip failed for {text}");
    }
}
