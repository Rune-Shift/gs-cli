# gs Implementation

How `protocols.md` gets built in this codebase. The spec says *what*; this says *how*.
Where the two disagree, the spec wins.

---

## Layout

The original design planned one module per concern (`args.rs`, `auth.rs`, `column.rs`,
`range.rs`, `filter.rs`, `render.rs`, `commands.rs`, `error.rs`). The shipped code
collapsed that: everything sheet-related lives in `sheet/sheet.rs`, the column math is
`utils/column_util.rs`, the output shape is `models/sheet_model.rs`, and `error.rs` was
replaced by `anyhow` end to end. `print.rs` survived from the old CLI.

| File | Role |
|---|---|
| `main.rs` | entry: parse, gates (exit 2), build `Sheet`, dispatch, print the result and exit |
| `cli_args/gs_args.rs` | clap definitions: four global flags + the four subcommands and their args |
| `delegates/browser_delegate.rs` | `InstalledFlowDelegate` that opens the system browser for OAuth consent |
| `models/sheet_model.rs` | `SheetModel { range, values }` — the `get` output shape (§3) |
| `print.rs` | `fprint`: message → stdout (exit 0) or stderr (any other code), then `process::exit` |
| `sheet/sheet.rs` | `Sheet`: both auth constructors, the four commands, every API call, and all parsing/filter helpers |
| `utils/column_util.rs` | column letters ↔ 1-based indices, A1-range column bounds, start-row extraction |

Dependencies: `google-sheets4` (re-exports `yup-oauth2` 9.0 — installed-app flow, token
persistence, refresh), `clap` (derive), `tokio`, `hyper` + `hyper-rustls`, `serde_json`
with `preserve_order` and `indexmap` — output keys and rows must come out in sheet
order (`Z` before `AA`); the default map sorts alphabetically, which is wrong.
`anyhow` for errors. (`regex` is still in Cargo.toml but unused.)

The old CLI's bugs are gone by construction: `exit(0)` on error, the `info[0]` panic,
ragged-row indexing, `HashMap` key ordering in the output.

---

## CLI (`cli_args/gs_args.rs`)

Globals are long-only: `--service-account`, `--oauth-client`, `--sheet-id`,
`--sheet-name`. The auth pair and the sheet presence are checked in `main.rs`, not clap
— clap can't express "exactly one of two". `--sheet-id`/`--sheet-name` are plain
`String`s: a missing flag yields the empty string, which the gate catches.

| Command | Flags |
|---|---|
| `get` | `-r/--range`, `-f/--filter` (repeatable) |
| `post` | `-d/--data` (required, repeatable) |
| `patch` | `-d/--data` (required, repeatable), `-f/--filter` (required, repeatable), `-r/--range`, `--dry-run` |
| `delete` | `-f/--filter` (required, repeatable), `-r/--range`, `--dry-run` |

`post`, `patch` and `delete` carry `arg_required_else_help`: a bare invocation prints
the subcommand's help. Parse with `parse()`: clap's own usage errors exit 2, matching
the spec (§5: `2` = bad command line).

---

## Flow (`main.rs`)

1. `GSArgs::parse()`.
2. Gates, in order, each exit 2: neither auth flag passed; both passed; `--sheet-id`
   empty; `--sheet-name` empty.
3. Build the `Sheet` — `with_oauth_client` or `with_service_account`, depending on which
   auth flag was passed.
4. Dispatch to `Sheet::get` / `post` / `patch` / `delete`.
5. Errors → `fprint(&format!("{error:#}"), 1)` — `{:#}` prints anyhow's full context
   chain (`Not an OAuth client file: Unknown application secret format`), not just the
   outermost wrapper. Success → `fprint(&msg, 0)`: the command's message on stdout.
   `fprint` exits the process, so there is no path that returns a wrong exit code.

No config file, no env vars — every value arrives as a flag (spec §8).

---

## Auth (`sheet.rs`)

Both constructors produce the same `Sheet` wrapping `Sheets<HttpsConnector<HttpConnector>>`
— command code never knows which auth was used.

- **Service account** (`--service-account`): `read_service_account_key(path)` →
  `ServiceAccountAuthenticator` → `Sheets::new`.
- **OAuth2** (`--oauth-client`):
  - `read_application_secret(path)`; a wrong or malformed file fails here — one
    `with_context` ("Not an OAuth client file") covers the case, and `{:#}` shows the
    underlying cause.
  - `InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)`
    with `.flow_delegate(Box::new(BrowserDelegate))` and
    `.persist_tokens_to_disk(~/.config/gs/oauth_token.json)`.
  - `create_dir_all(~/.config/gs)` is load-bearing: yup-oauth2 creates the token *file*
    (mode 0600) but not parent directories.
  - `BrowserDelegate` (`delegates/browser_delegate.rs`) spawns the system opener
    (`open` on macOS, `xdg-open` on Linux) with the consent URL; if that fails it prints
    the URL to stderr. That's how "gs opens the browser" becomes true. The localhost
    listener is the library's (`HTTPRedirect`).
  - The cache holds tokens only — the client file is passed every run and needed for
    refresh (spec §8).
- **Scope on every call**: generated calls fall back to the *Drive* scope when none is
  set. So every call builder gets
  `.add_scope("https://www.googleapis.com/auth/spreadsheets")` explicitly — for both
  auth methods.

---

## Commands (`sheet.rs`)

Shared helpers: `resolve_range` (`--range` or the default `A:ZZZ`);
`process_filter_data` (each `--filter` split on the first `=`, column validated —
non-empty ASCII letters, uppercased — collected into a `HashMap<column, Vec<value>>`, so
a repeated column becomes an OR); `guard_filters` (filter columns must be inside the
resolved range); `fetch_data` (one `values.get` on `{sheet}!{range}`); `filter_data`
(keep rows that carry *every* filter column and match *any* of that column's values —
AND across columns, OR within one; exact, case-sensitive; `A=` matches `""`).

Row numbering comes from the **response's** `range`, never the request (§9):
`get_start_padding` extracts the start row (fallback: row 1) and `column_range_to_index`
the range's first column; rows are padded to the widest, so every row carries the same
keys, and keys run in sheet order.

- **`get`** — fetch → filter → serialize the `SheetModel` (§3's shape) → stdout.
- **`post`** — each `--data` must parse as a JSON array of strings; one `values.append`
  (`USER_ENTERED`, `INSERT_ROWS`); success: `N row(s) posted to sheet <tab>`.
- **`patch`** — fetch → filter → gate: 0 matches → "No match found for filter …";
  2+ → "Matched N rows. Nothing written; narrow the selector with --filter or --range";
  exactly 1 → either `--dry-run` (prints `{"current": …, "updated": …}`) or one
  `ValueRange` per `--data` column (`{sheet}!{COL}{row}`) in a single
  `values.batchUpdate` (`USER_ENTERED`). A duplicate column in `--data` is an error.
  Success: `Column(s) […] at row N have been updated`.
- **`delete`** — fetch → filter → empty result → `Nothing to delete` (exit 0);
  `--dry-run` → header `N row(s) to delete:` + the matched rows as JSON; otherwise
  resolve the tab name → numeric sheet id via `spreadsheets.get`, then one
  `deleteDimension` request per matched row, bottom-up, in a single
  `spreadsheets.batchUpdate`. Success: `N row(s) [rows] deleted` (the row list is
  re-sorted ascending for the message; the requests themselves go bottom-up so row
  numbers never shift mid-operation).

Known warts (none are spec violations):

- `process_filter_data` uses a `HashMap`, so the "Filter column(s) [...] are not inside
  range" error lists columns in nondeterministic order across runs.
- Messages read "Filter column(s) … are" / "Column(s) … have" even for a single column.
- The global flags carry no `help` text, so they don't show in `--help`.

---

## column_util.rs

- `index_to_column_name` / `column_to_index`: bijective base-26 (`Z=26`, `AA=27`,
  `ZZ=702`, `AAA=703`); index 0 panics; non-alphabetic input produces a garbage index
  via byte arithmetic rather than an error — callers must validate first (`valid_column`
  in `sheet.rs` does).
- `column_range_to_index`: sheet-prefixed A1 range → 1-based column bounds; needs both
  a `!` and a `:`.
- `get_start_padding`: the start row of a sheet-prefixed range; `None` when there is no
  row number (column-only ranges, missing `!`). Quoted sheet names are fine — only what
  follows the last `!` matters.
- Unit tests: deliberately deferred — §9's testing promise is still open.

---

## Live checklist (manual — no automated probing)

- `get` whole sheet, with `--range`, with `--filter` (AND, OR, empty value).
- `post` → `get` round trip; `"030"` reads back `"30"` (documented consequence).
- `post` with padding (data starting at column D) lands after the last data row —
  confirms the `A1` append range behaves when column A is empty.
- `patch`: single match writes; 0 and 2+ matches error and write nothing; only
  named columns change.
- `delete`: scattered rows all removed bottom-up; 0 matches prints `Nothing to delete`,
  exit 0.
- Exit codes 0/1/2; data on stdout, errors on stderr.
- OAuth: first run opens the browser, second run silent; token file mode `0600`.
- Both auth flags, or neither → error, exit 2.