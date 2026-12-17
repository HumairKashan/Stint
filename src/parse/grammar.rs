//! Grammar parser for duration expressions.
//!
//! This module implements the parsing logic that converts a token stream
//! into a `std::time::Duration`. It supports two formats:
//!
//! 1. Unit-based: `1h 30m`, `2h30m45s`, `500ms`
//! 2. Clock format: `MM:SS` or `HH:MM:SS`
//!
//! Unit-based grammar (whitespace between tokens is optional):
//!
//! ```text
//! duration  := component+
//! component := number unit
//! ```
//!
//! Clock grammar:
//!
//! ```text
//! clock := number ':' number [ ':' number ]
//! ```

use std::time::Duration;

use crate::error::{Error, Result};
use crate::parse::tokens::{Token, Tokenizer};

/// A canonical time unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Nanos,
    Micros,
    Millis,
    Seconds,
    Minutes,
    Hours,
    Days,
}

impl Unit {
    /// Looks up a unit by name (case-insensitive).
    fn from_name(name: &str) -> Option<Self> {
        let unit = match name.to_ascii_lowercase().as_str() {
            "ns" | "nanosecond" | "nanoseconds" => Unit::Nanos,
            "us" | "microsecond" | "microseconds" => Unit::Micros,
            "ms" | "millisecond" | "milliseconds" => Unit::Millis,
            "s" | "sec" | "secs" | "second" | "seconds" => Unit::Seconds,
            "m" | "min" | "mins" | "minute" | "minutes" => Unit::Minutes,
            "h" | "hr" | "hrs" | "hour" | "hours" => Unit::Hours,
            "d" | "day" | "days" => Unit::Days,
            _ => return None,
        };
        Some(unit)
    }

    /// Converts `value` of this unit into a `Duration`.
    fn to_duration(self, value: u64) -> Result<Duration> {
        let secs = |mult: u64| {
            value
                .checked_mul(mult)
                .map(Duration::from_secs)
                .ok_or(Error::DurationOverflow)
        };
        match self {
            Unit::Nanos => Ok(Duration::from_nanos(value)),
            Unit::Micros => Ok(Duration::from_micros(value)),
            Unit::Millis => Ok(Duration::from_millis(value)),
            Unit::Seconds => Ok(Duration::from_secs(value)),
            Unit::Minutes => secs(60),
            Unit::Hours => secs(3_600),
            Unit::Days => secs(86_400),
        }
    }
}

/// Describes a token for error messages.
fn describe(token: &Token) -> String {
    match token {
        Token::Number(n) => n.to_string(),
        Token::Unit(u) => u.clone(),
        Token::Colon => ":".to_string(),
        Token::Eof => "end of input".to_string(),
    }
}

/// Parser for duration expressions.
#[derive(Debug)]
pub struct Parser {
    input: String,
    tokens: Vec<(Token, usize)>,
    position: usize,
}

impl Parser {
    /// Creates a new parser from an input string.
    ///
    /// # Errors
    ///
    /// Returns [`Error::EmptyInput`] if the input is empty or whitespace only,
    /// or a tokenization error if it contains invalid characters or numbers.
    pub fn new(input: &str) -> Result<Self> {
        if input.trim().is_empty() {
            return Err(Error::EmptyInput);
        }

        // Tokenize the untrimmed input so reported positions match what the
        // caller passed in. The tokenizer skips whitespace on its own.
        let tokens = Tokenizer::new(input).tokenize_spanned()?;
        Ok(Self {
            input: input.trim().to_string(),
            tokens,
            position: 0,
        })
    }

    /// Peeks at the current token and its position without consuming it.
    fn peek(&self) -> (&Token, usize) {
        match self.tokens.get(self.position) {
            Some((token, pos)) => (token, *pos),
            // Unreachable in practice: the token stream always ends with Eof.
            None => (&Token::Eof, self.input.chars().count()),
        }
    }

    /// Moves past the current token (never past `Eof`).
    fn advance(&mut self) {
        if self.position < self.tokens.len() && self.tokens[self.position].0 != Token::Eof {
            self.position += 1;
        }
    }

    /// Builds an `UnexpectedToken` error for the current token.
    fn unexpected(&self, expected: &str) -> Error {
        let (token, position) = self.peek();
        if *token == Token::Eof {
            return Error::UnexpectedEndOfInput {
                expected: expected.to_string(),
            };
        }
        Error::UnexpectedToken {
            found: describe(token),
            expected: expected.to_string(),
            position,
        }
    }

    /// Checks if the input looks like clock format (contains colons).
    fn is_clock_format(&self) -> bool {
        self.tokens.iter().any(|(t, _)| matches!(t, Token::Colon))
    }

    /// Parses a clock format string (MM:SS or HH:MM:SS).
    fn parse_clock_format(&mut self) -> Result<Duration> {
        if self.tokens.iter().any(|(t, _)| matches!(t, Token::Unit(_))) {
            return Err(Error::InvalidClockFormat {
                input: self.input.clone(),
                reason: "clock format cannot be mixed with time units".to_string(),
            });
        }

        let mut parts = Vec::with_capacity(3);

        loop {
            match self.peek() {
                (Token::Number(n), _) => {
                    parts.push(*n);
                    self.advance();
                }
                _ => return Err(self.unexpected("number")),
            }

            match self.peek() {
                (Token::Colon, _) => self.advance(),
                (Token::Eof, _) => break,
                _ => return Err(self.unexpected("':' or end of input")),
            }
        }

        let check = |component: &str, value: u64| {
            if value >= 60 {
                Err(Error::ValueOutOfRange {
                    component: component.to_string(),
                    value,
                    max: 59,
                })
            } else {
                Ok(value)
            }
        };

        let (hours, minutes, seconds) = match parts[..] {
            [m, s] => (0, m, check("seconds", s)?),
            [h, m, s] => (h, check("minutes", m)?, check("seconds", s)?),
            _ => {
                return Err(Error::InvalidClockFormat {
                    input: self.input.clone(),
                    reason: "expected MM:SS or HH:MM:SS format".to_string(),
                })
            }
        };

        hours
            .checked_mul(3_600)
            .and_then(|h| minutes.checked_mul(60).and_then(|m| h.checked_add(m)))
            .and_then(|hm| hm.checked_add(seconds))
            .map(Duration::from_secs)
            .ok_or(Error::DurationOverflow)
    }

    /// Parses a unit-based duration string.
    fn parse_unit_based(&mut self) -> Result<Duration> {
        let mut seen: Vec<Unit> = Vec::with_capacity(7);
        let mut duration = Duration::ZERO;

        loop {
            let value = match self.peek() {
                (Token::Number(value), _) => *value,
                (Token::Eof, _) => break,
                _ => return Err(self.unexpected("number")),
            };
            self.advance();

            let (name, position) = match self.peek() {
                (Token::Unit(name), position) => (name.clone(), position),
                _ => return Err(self.unexpected("time unit")),
            };
            self.advance();

            let unit = Unit::from_name(&name).ok_or_else(|| Error::InvalidUnit {
                unit: name.clone(),
                position,
            })?;

            if seen.contains(&unit) {
                return Err(Error::DuplicateUnit { unit: name });
            }
            seen.push(unit);

            duration = duration
                .checked_add(unit.to_duration(value)?)
                .ok_or(Error::DurationOverflow)?;
        }

        if seen.is_empty() {
            return Err(Error::EmptyInput);
        }

        Ok(duration)
    }

    /// Parses the input and returns a Duration.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] describing the first problem found in the input.
    pub fn parse(mut self) -> Result<Duration> {
        if self.is_clock_format() {
            self.parse_clock_format()
        } else {
            self.parse_unit_based()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_hours() {
        let duration = Parser::new("2h").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_secs(7200));
    }

    #[test]
    fn test_parse_combined() {
        let duration = Parser::new("1h 30m 45s").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_secs(5445));
    }

    #[test]
    fn test_parse_no_spaces() {
        let duration = Parser::new("2h30m").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_secs(9000));
    }

    #[test]
    fn test_parse_milliseconds() {
        let duration = Parser::new("1500ms").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_millis(1500));
    }

    #[test]
    fn test_parse_clock_mm_ss() {
        let duration = Parser::new("01:30").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_secs(90));
    }

    #[test]
    fn test_parse_clock_hh_mm_ss() {
        let duration = Parser::new("02:30:45").unwrap().parse().unwrap();
        assert_eq!(duration, Duration::from_secs(9045));
    }

    #[test]
    fn test_duplicate_unit() {
        let result = Parser::new("1h 2h").unwrap().parse();
        assert!(matches!(result, Err(Error::DuplicateUnit { .. })));
    }

    #[test]
    fn test_empty_input() {
        let result = Parser::new("   ");
        assert!(matches!(result, Err(Error::EmptyInput)));
    }

    #[test]
    fn test_invalid_clock_seconds() {
        let result = Parser::new("01:75").unwrap().parse();
        assert!(matches!(result, Err(Error::ValueOutOfRange { .. })));
    }

    #[test]
    fn test_clock_rejects_stray_colons() {
        for input in ["1::30", ":1:30", "1:30:", "1:"] {
            assert!(Parser::new(input).unwrap().parse().is_err(), "{input}");
        }
    }

    #[test]
    fn test_clock_too_many_parts() {
        let result = Parser::new("1:2:3:4").unwrap().parse();
        assert!(
            matches!(result, Err(Error::InvalidClockFormat { ref input, .. }) if input == "1:2:3:4")
        );
    }

    #[test]
    fn test_clock_mixed_with_units() {
        let result = Parser::new("1h 01:30").unwrap().parse();
        assert!(matches!(result, Err(Error::InvalidClockFormat { .. })));
    }

    #[test]
    fn test_invalid_unit_position() {
        let result = Parser::new("  1h 5x").unwrap().parse();
        assert_eq!(
            result,
            Err(Error::InvalidUnit {
                unit: "x".to_string(),
                position: 6
            })
        );
    }

    #[test]
    fn test_invalid_unit_reported_before_duplicate() {
        let result = Parser::new("1x 2x").unwrap().parse();
        assert!(matches!(
            result,
            Err(Error::InvalidUnit { position: 1, .. })
        ));
    }

    #[test]
    fn test_unit_without_number() {
        let result = Parser::new("h").unwrap().parse();
        assert!(matches!(
            result,
            Err(Error::UnexpectedToken { position: 0, .. })
        ));
    }

    #[test]
    fn test_number_followed_by_number() {
        let result = Parser::new("1 2h").unwrap().parse();
        assert!(matches!(
            result,
            Err(Error::UnexpectedToken { position: 2, .. })
        ));
    }

    #[test]
    fn test_trailing_number() {
        let result = Parser::new("1h30").unwrap().parse();
        assert!(matches!(result, Err(Error::UnexpectedEndOfInput { .. })));
    }

    #[test]
    fn test_duplicate_unit_case_insensitive() {
        let result = Parser::new("1h 1H").unwrap().parse();
        assert!(matches!(result, Err(Error::DuplicateUnit { .. })));
    }

    #[test]
    fn test_clock_hours_overflow() {
        let result = Parser::new("18446744073709551615:00:00").unwrap().parse();
        assert!(matches!(result, Err(Error::DurationOverflow)));
    }
}
