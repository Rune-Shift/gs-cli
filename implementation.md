# gs Implementation

How `protocols.md` gets built in this codebase. The spec says *what*; this says *how*.
Where the two disagree, the spec wins.

---

## Starting point

The old CLI (`add` / `done` / `fetch`, a PR tracker) is replaced entirely.

- **Keep**: `error.rs` (as-is), `sheet.rs` (API plumbing — extended, not rewritten).
- **Delete**: `gs_args.rs`, `gs_sheet.rs`, `sheet_model.rs`, `print.rs` — all
  PR-tracker leftovers.
- **Rewrite**: `main.rs`.
- **Dependencies**: no new crates.
  - Remove `regex` (unused) and `colored` (errors go to plain stderr).
  - Add the `preserve_order` feature to `serde_json` — output keys must come out in
    sheet order (`Z` before `AA`); the default map sorts alphabetically, which is wrong.
  - Everything OAuth2 needs is already in the tree: `google-sheets4` re-exports
    `yup-oauth2` (v9.0.0) as `google_sheets4::oauth2` — installed-app flow, localhost
    listener, token persistence, refresh, and a pluggable flow delegate. Verified
    against the vendored source.

Bugs in the old code that the new design removes by construction: `exit(0)` on error,
the `info[0]` panic, ragged-row indexing, `HashMap` key ordering.

---

## Modules

| File | Role |
|---|---|
| `main.rs` | entry: parse, connection gates, dispatch, exit codes |
| `args.rs` | clap definitions: global flags + four commands |
| `auth.rs` | flags → connected `Sheets` hub; token cache; browser open |
| `sheet.rs` | thin Sheets API wrappers (kept, extended) |
| `column.rs` | column letters ↔ numbers, validation (§2) |
| `range.rs` | parse `--range` into a column span |
| `filter.rs` | parse `--f` / `--d`, match rows |
| `render.rs` | rows → output JSON (§3) |
| `commands.rs` | the four commands' orchestration |
| `error.rs` | kept as-is |

---

## CLI shape (`args.rs`)

Globals: `--service-account`, `--oauth-client`, `--sheet-id`, `--sheet-name` (plain
strings; presence and the auth pair are checked in `main.rs`, not clap — clap can't
express "exactly one of two").

| Command | Flags |
|---|---|
| `get` | `--range`, `--f` (repeatable) |
| `post` | `--d` (repeatable, at least one) |
| `patch` | `--f` (at least one), `--range`, `--d` (repeatable, at least one), `--dry-run` |
| `delete` | `--f` (at least one), `--range`, `--dry-run` |

Parse with `parse()`: clap's own usage errors (missing/unknown flags) exit 2,
matching the spec (§5: `2` = bad command line).

---

## Flow (`main.rs`)

1. Parse args.
2. Gates, in order: exactly one of `--service-account` / `--oauth-client`; `--sheet-id`
   and `--sheet-name` present. Any failure → stderr, exit 2.
3. Build the hub (`auth.rs`).
4. Dispatch to `commands.rs`.
5. Every error → stderr, exit 1. Success: `post`, `patch` and `delete` print a success
   message; `get` and `--dry-run` print JSON to stdout.

No config file, no env vars — every value arrives as a flag (spec §8).

---

## Auth (`auth.rs`)

Both methods produce the same hub type — `Sheets<HttpsConnector<HttpConnector>>` —
so command code never knows which auth was used.

- **Service account** (`--service-account`): the existing path in `sheet.rs`
  (`read_service_account_key` → `ServiceAccountAuthenticator` → hub). Unchanged.
- **OAuth2** (`--oauth-client`):
  - `read_application_secret(path)`; if `client_id` / `client_secret` are missing or
    empty → error "not an OAuth client file".
  - `InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)`
    `.persist_tokens_to_disk(~/.config/gs/oauth_token.json)` → authenticator.
  - Browser: the default delegate only *prints* the consent URL. A small custom
    `InstalledFlowDelegate` spawns the system opener (`open` on macOS, `xdg-open`
    on Linux) with the URL — that's how "gs opens the browser" becomes true. The
    localhost listener is the library's (`HTTPRedirect`).
  - Token cache: create `~/.config/gs/` and the file up front with mode `0600`
    (`std::os::unix::fs::PermissionsExt`); the library's writes then keep those
    permissions. Cache holds tokens only — the client file is passed every run and
    needed for refresh (spec §8).
  - Scope: one constant, `https://www.googleapis.com/auth/spreadsheets`.
- **Scope on every call**: generated calls fall back to the *Drive* scope when none
  is set. So every call builder gets `.add_scope(SCOPE)` explicitly — for both auth
  methods. One constant, applied in `sheet.rs`.

---

## API calls (`sheet.rs`)

| Wrapper | Call | Parameters |
|---|---|---|
| `fetch` | `values.get` | range `{sheet}!{R}`, `R` = `--range` or default `A:ZZZ`; `value_render_option = FORMATTED_VALUE` (explicit — §1 says formatted values) |
| `append` | `values.append` | range `{sheet}!A1`; all rows in one request; `value_input_option = USER_ENTERED`; `insert_data_option = INSERT_ROWS`; one call per `post` |
| `update` | `values.batchUpdate` | kept from old code (already `USER_ENTERED`); used by `patch`: one `ValueRange` per named column, range `{sheet}!{COL}{row}` |
| `delete_rows` | `spreadsheets.batchUpdate` | one `deleteDimension` request per matched row (`ROWS`, 0-based start/end), sorted bottom-up; one call |
| `sheet_id` | `spreadsheets.get` | resolves tab name → numeric sheet id (`deleteDimension` takes numbers, not names). Delete path only |

`post` validation lives in `commands.rs`, not here: each `--d` parses as a JSON
array of strings (anything else → error), at least one `--d`. An empty array `[]`
is an all-empty row (allowed); if the API rejects it, the error surfaces as-is.

---

## Row numbers

Taken from the **response's** `range`, per spec §9: parse the start row/column from
strings like `Sheet!A5:D20`; a column-only response (`Sheet!A:ZZZ`) means row 1.
Match index + origin = the sheet row, used for `patch` writes and `delete`
dimensions. Row numbers are internal — never printed.

---

## Pure logic (no network, unit-tested)

- **`column.rs`** — parse letters → number (bijective base-26: `Z=26`, `AA=27`,
  `ZZ=702`, `AAA=703`), input uppercased; number → letters for output keys.
  Non-letters → error. Tests: the four anchors above, `a` → `A`, `1A` and `A1`
  rejected.
- **`range.rs`** — parse `I:J`, `A1:D10`, `A5:A` into a column span (and row
  bounds when given). Unparseable input is passed through to the API untouched —
  the API's error surfaces; gs doesn't invent a second parser's opinion.
- **`filter.rs`** —
  - parse `COL=VALUE`: split on the **first `=`**; validate `COL` via `column.rs`;
    `--f` column outside the range span → error "column C is outside range A:B".
  - matching: same column repeated → OR, different columns → AND; exact,
    case-sensitive; `A=` matches empty cells (`""`, no special case).
  - tests: AND, OR, `x=y` values, empty value, outside-range error, case
    sensitivity.
- **`render.rs`** —
  - pad ragged rows to the widest output row (§4); every value a string (non-string
    cells coerced — shouldn't happen under `FORMATTED_VALUE`).
  - keys: columns from the range origin across the padded width; columns beyond the
    widest row are not printed (§3 "only used columns"), empty columns in between
    stay in place.
  - keys inserted in numeric column order into a `preserve_order` map — `Z` before
    `AA`.
  - no rows, or nothing to print → `{}`.
  - **one edge the spec doesn't cover, ruling here**: when `--f` is present, the
    filter's columns are always among the keys, even if every matched value is
    empty. Otherwise `delete --dry-run --f A=` on empty rows would print `{}` while
    the real delete would remove rows — the preview must show what it acts on.
  - tests: padding, `Z`/`AA` order, `{}` cases, empty column kept in place, filter
    columns always present.

---

## Commands (`commands.rs`)

- **`get`** — fetch → filter → render → stdout.
- **`post`** — validate `--d`s → `append` → silent.
- **`patch`** — fetch → filter → gate (0 matches → "no match"; 2+ → "matched N
  rows — nothing written"; both exit 1) → build one `ValueRange` per `--d`
  (validate columns, reject duplicate columns) → `update` → silent.
  `--dry-run`: stop after the gate, render the matched row, exit 0.
- **`delete`** — fetch → filter → 0 matches: silent exit 0 → resolve sheet id →
  `delete_rows` → silent. `--dry-run`: render the matched rows, exit 0.
- `patch` and `delete` share one fetch → filter → gate path; only the write step
  (and the dry-run stop) differs.

---

## Build order

Each step: `cargo build` + `cargo test` green before the next.

1. `column.rs` + tests — pure, no network.
2. `args.rs` + `main.rs` skeleton — gates and exit codes; commands stubbed.
3. `auth.rs` — both methods compile; OAuth smoke is manual (needs a browser).
4. `sheet.rs` wrappers — scope constant applied everywhere.
5. `range.rs`, `filter.rs`, `render.rs` + tests — pure.
6. `get` end-to-end — first live run.
7. `post`.
8. `patch` + `--dry-run`.
9. `delete` + `--dry-run`.
10. Cleanup — old modules and `regex`/`colored` gone; full test pass.

---

## Live checklist (manual — no automated probing)

- `get` whole sheet, with `--range`, with `--f` (AND, OR, empty value).
- `post` → `get` round trip; `"030"` reads back `"30"` (documented consequence).
- `post` with padding (data starting at column D) lands after the last data row —
  confirms the `A1` append range behaves when column A is empty.
- `patch`: single match writes; 0 and 2+ matches error and write nothing; only
  named columns change.
- `delete`: scattered rows all removed bottom-up; 0 matches silent, exit 0.
- `--dry-run` output identical to `get` for the same selector.
- Exit codes 0/1 everywhere; data on stdout, errors on stderr.
- OAuth: first run opens the browser, second run silent; token file mode `0600`.
- Both auth flags, or neither → error, exit 1.