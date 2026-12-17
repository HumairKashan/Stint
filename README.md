# timekit

[![CI](https://github.com/HumairKashan/Stint/actions/workflows/ci.yml/badge.svg)](https://github.com/HumairKashan/Stint/actions/workflows/ci.yml)
![MSRV 1.70](https://img.shields.io/badge/MSRV-1.70-blue)
![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)

**timekit** is a lightweight, pure Rust library for parsing and formatting
human-readable time durations with a predictable grammar and explicit error
handling.

It converts strings that humans naturally write, such as `1h 30m`, `2h30m`,
`45s` or `00:12:05`, into `std::time::Duration`, and formats durations back
into readable forms.

This crate is intentionally small:
- No dependencies
- No `unsafe`
- No panics on any input
- Minimum supported Rust version: 1.70

---

## Installation

The crate isn't on crates.io yet, so depend on it via git:

```toml
[dependencies]
timekit = { git = "https://github.com/HumairKashan/Stint" }
```

To pin a release instead of tracking `main`, add a tag, e.g.
`tag = "v0.1.0"`. The current version is **0.2.0**; see
[CHANGELOG.md](CHANGELOG.md) for what changed.

## Quick start

```rust
use std::time::Duration;
use timekit::{parse, format_duration};

let d = parse("1h 30m").unwrap();
assert_eq!(d, Duration::from_secs(5400));
assert_eq!(format_duration(d), "1h 30m");
```

---

## Supported input formats

### Unit-based

```text
1h 30m
2h30m
45s
1500ms
2d4h
1 hour 30 minutes
```

| Unit         | Accepted spellings (case-insensitive)        |
|--------------|----------------------------------------------|
| nanoseconds  | `ns`, `nanosecond`, `nanoseconds`            |
| microseconds | `us`, `microsecond`, `microseconds`          |
| milliseconds | `ms`, `millisecond`, `milliseconds`          |
| seconds      | `s`, `sec`, `secs`, `second`, `seconds`      |
| minutes      | `m`, `min`, `mins`, `minute`, `minutes`      |
| hours        | `h`, `hr`, `hrs`, `hour`, `hours`            |
| days         | `d`, `day`, `days`                           |

Rules:
- Values are non-negative integers (`1.5h` is rejected).
- Each unit may appear once, in any order (`1h 2h` is an error).
- Whitespace between numbers and units is optional.

### Clock

```text
MM:SS       01:30     -> 90 seconds
HH:MM:SS    02:30:45  -> 2h 30m 45s
```

Seconds (and minutes in `HH:MM:SS`) must be below 60. The leading field is
unbounded, so `90:00` is 90 minutes. Clock and unit syntax can't be mixed.

---

## Formatting

```rust
use std::time::Duration;
use timekit::format::{format, format_compact, format_long, format_clock};

let d = Duration::from_secs(3665);
assert_eq!(format(d), "1h 1m 5s");
assert_eq!(format_compact(d), "1h1m5s");
assert_eq!(format_long(d), "1 hour 1 minute 5 seconds");
assert_eq!(format_clock(d), "01:01:05");
```

For more control, use the builder:

```rust
use std::time::Duration;
use timekit::format::{DurationFormatter, FormatStyle, Precision};

let s = DurationFormatter::new()
    .style(FormatStyle::Long)
    .precision(Precision::Minutes)
    .format(Duration::from_secs(3665))
    .unwrap();
assert_eq!(s, "1 hour 1 minute");
```

`Precision::Full` includes sub-second parts (`ms`, `us`, `ns`), and its
output parses back to the exact same `Duration`.

---

## Errors

`parse` returns `timekit::Error`, which implements `std::error::Error` and
`Display`. Errors carry the offending text and its character position:

```rust
let err = timekit::parse("1h 5x").unwrap_err();
assert_eq!(err.to_string(), "invalid time unit 'x' at position 4");
```

`Error` is `#[non_exhaustive]`, so include a wildcard arm when matching it:

```rust
use timekit::{parse, Error};

let message = match parse("1h 1h") {
    Ok(_) => "ok".to_string(),
    Err(Error::DuplicateUnit { unit }) => format!("'{unit}' given twice"),
    Err(other) => other.to_string(),
};
assert_eq!(message, "'h' given twice");
```

---

## Upgrading from 0.1

- Add a wildcard arm (`_ =>` or `Err(other) =>`) wherever you match on `Error`.
- Inputs with stray colons (`1::30`, `:1:30`, `1:30:`) now return an error
  instead of parsing.
- A unit with no number (`"h"`) or two numbers in a row (`"1 2h"`) now returns
  the new `Error::UnexpectedToken`.

Full details in [CHANGELOG.md](CHANGELOG.md).

---

## Development

CI runs these on every push and pull request; run them locally before
opening a PR:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test          # unit, integration and doc tests (README examples included)
cargo doc --no-deps
```

The README's Rust examples are compiled and run as doctests, so keep them
correct when editing this file.

---

## License

Licensed under either of MIT or Apache-2.0, at your option.
