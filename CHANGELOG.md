# Changelog

## 0.2.0

### Breaking
- `Error` is now `#[non_exhaustive]` and has a new `UnexpectedToken` variant.
  Matches on `Error` need a wildcard arm.
- Malformed clock strings that 0.1.0 silently accepted (`1::30`, `:1:30`,
  `1:30:`) are now rejected.
- Errors for some invalid inputs changed variant: a unit without a number
  (`"h"`) or a number followed by a number (`"1 2h"`) now return
  `UnexpectedToken` instead of `InvalidClockFormat` / `UnexpectedEndOfInput`.

### Fixed
- `InvalidUnit` always reported `position: 0`; it now reports the unit's
  real position.
- Positions were offset by leading whitespace; they now index into the
  original input.
- An unknown unit used twice (`1x 2x`) reported `DuplicateUnit` instead of
  `InvalidUnit`.
- `InvalidClockFormat` now includes the actual input instead of placeholder
  text such as `"4 parts"`.
- Removed `unreachable!()` panics from the formatter.

### Added
- Unit aliases `secs`, `mins`, `hrs`.
- `Tokenizer::tokenize_spanned`, returning tokens with their positions.
- Integration tests for parse errors and full-precision round trips.
- CI workflow (build, test, clippy, rustfmt, docs, MSRV 1.70).

### Housekeeping
- Removed committed `target/` and `.idea/` directories and restored `.gitignore`.
- Fixed placeholder `authors`/`repository` in `Cargo.toml`; added
  `rust-version` and `readme`.
- Code formatted with `rustfmt`; clippy clean with `-D warnings`.
- README completed (it previously ended mid-code-block).
