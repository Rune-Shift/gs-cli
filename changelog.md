# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2027-01-01

First release of `gs` — a CLI for CRUD operations on Google Sheets. The previous
release-manager CLI (`add` / `done` / `fetch`, a PR tracker) is replaced entirely.

### Added

- **Commands**: `gs get`, `gs post`, `gs patch`, `gs delete`, each operating on a
  spreadsheet (`--sheet-id`) and tab (`--sheet-name`).
  - `get` reads the whole sheet or a `--range` slice, with `--filter` row selection,
    and prints the data as JSON.
  - `post` appends rows given as JSON arrays (`--data`, repeatable).
  - `patch` updates the single row matched by `--filter` with `--data COL=VALUE`
    writes; a selector matching zero or two-or-more rows is an error, and nothing
    is written.
  - `delete` removes every row matched by `--filter`, bottom-up, in one batch call.
- **Filters** (`--filter COL=VALUE`, repeatable): exact, case-sensitive matching
  against formatted values; the same column repeated is OR, different columns are
  AND; `--filter A=` matches empty cells; filter columns must lie inside `--range`.
- **Dry runs** (`--dry-run` on `patch` and `delete`): preview exactly what would be
  written or deleted — `patch` prints the matched row as `current` and `updated`,
  `delete` prints the rows it would remove — without touching the sheet.
- **Column addressing**: A1-style column letters (bijective base-26 — `Z`, `AA`,
  `ZZ`, `AAA`…), case-insensitive input, validated before any API call.
- **Auth**, two mutually exclusive methods:
  - `--service-account <path>`: a Google service-account JSON key; no browser needed.
  - `--oauth-client <path>`: OAuth2 installed-app flow with your own Google account —
    one browser approval on first run, silent afterwards. The token is cached at
    `~/.config/gs/oauth_token.json` (mode 0600); the client file is passed on every
    run and never stored.
- **Output contract**: `get` prints the API-returned `range` plus `values` keyed by
  absolute row number, keys in sheet order (`Z` before `AA`), every value a string.
  Successful writes print a success message. Data goes to stdout, errors to stderr.
- **Exit codes**: `0` success, `1` error, `2` bad command line — including a missing
  auth flag, both auth flags at once, or a missing `--sheet-id` / `--sheet-name`.
- **Binaries**: prebuilt binaries for six platforms are committed under `binary/` —
  macOS (arm64, x86-64), Linux (arm64, x86-64; static musl), Windows (x86-64, arm64).

### Changed

- `hyper-rustls` bumped 0.23 → 0.25, unifying the TLS stack on rustls 0.22 / ring 0.17
  and dropping the duplicated rustls 0.20 / ring 0.16 tree — required to build the
  Windows arm64 binary.

### Removed

- The old PR-tracker commands (`add`, `done`, `fetch`) and their sheet model.
- The custom `thiserror` error type — replaced by `anyhow`, whose full context chain
  is printed on failure.
- The `colored` and `regex` dependencies.