# gs-cli

A CLI for CRUD operations on Google Sheets: `get`, `post`, `patch`, `delete`.

Every command needs `--sheet-id <ID>` (the spreadsheet ID) and `--sheet-name <TAB>`
(the tab name), plus one auth flag (see [Auth](#auth)).

## Download

Prebuilt binaries live in the [`binary/`](binary) directory of this repository —
download the file for your platform and put it on your `PATH`:

| Platform | File |
|---|---|
| macOS, Apple Silicon | [`binary/mac/arm/gs`](binary/mac/arm/gs) |
| macOS, Intel | [`binary/mac/x86/gs`](binary/mac/x86/gs) |
| Linux, x86-64 (static) | [`binary/linux/x86/gs`](binary/linux/x86/gs) |
| Linux, arm64 (static) | [`binary/linux/arm/gs`](binary/linux/arm/gs) |
| Windows, x86-64 | [`binary/windows/x86/gs.exe`](binary/windows/x86/gs.exe) |
| Windows, arm64 | [`binary/windows/arm/gs.exe`](binary/windows/arm/gs.exe) |

No installer, no dependencies. The macOS builds are unsigned — if Gatekeeper blocks
the first run, allow it under **System Settings → Privacy & Security**.

## Commands

### `gs get` — read

```bash
gs get                                   # whole sheet
gs get --range A1:C100                   # part of the sheet
gs get --filter A=x                      # rows where A is exactly x
gs get --filter A=x --filter C=y         # A=x AND C=y
gs get --filter C=x --filter C=y         # C=x OR C=y
```

The output is JSON: the `range` the API returned, plus `values` — one entry per row,
keyed by the row's absolute number in the sheet, each mapping column letter → value.
Every value is a string. A header row is just data like any other.

```json
{
  "range": "Sheet1!A1:B2",
  "values": {
    "1": {"A": "a1", "B": "b1"},
    "2": {"A": "a2", "B": "b2"}
  }
}
```

No matches → `values` is `{}`, exit 0.

### `gs post` — add rows

Each `--data` adds **one row**: a JSON array of strings, filled left to right starting at
column A. Repeat `--data` to add more rows.

```bash
gs post --data '["103","New PR"]'
gs post --data '["103","New PR"]' --data '["104","Other"]'
```

- Always use single quotes — without them the shell eats the brackets.
- New rows land after the last row with data.
- To start data at a column other than A, pad with `""`:
  `--data '["","","x","y"]'` puts x in C and y in D.
- On success, prints e.g. `1 row(s) posted to sheet <tab>`; exit 0.

### `gs patch` — update one row

Find a row with `--filter`, change it with `--data`. The selector must match **exactly one**
row — zero matches, or two or more, is an error and nothing is written.

```bash
gs patch --filter A=a1 --data B=New
```

Only the columns you name change. Everything else in that row stays as it is.
On success, prints e.g. `Column(s) [B] at row 14 have been updated`; exit 0.

### `gs delete` — remove rows

Every matching row is deleted.

```bash
gs delete --filter B=done
```

On success, prints e.g. `2 row(s) [3, 4] deleted` (rows below shift up); exit 0.
No matches: prints `Nothing to delete`, exit 0 — nothing destroyed.

### `--dry-run` — preview (patch and delete)

Writes nothing. What it prints differs per command:

- `gs patch --dry-run ...` prints the matched row twice — as it is now (`current`) and
  with the `--data` values applied (`updated`):

  ```json
  {"current": {"A": "a1", "B": "old"}, "updated": {"A": "a1", "B": "New"}}
  ```

- `gs delete --dry-run ...` prints a header line, then the rows that would go
  (same per-row format as `get`'s `values`, no range wrapper):

  ```
  2 row(s) to delete:
  {"3": {"A": "a3", "B": "done"}, "7": {"A": "a7", "B": "done"}}
  ```

## Flags

| Flag | Used with | What it does |
|---|---|---|
| `--service-account <PATH>` | auth | path to a service-account JSON key |
| `--oauth-client <PATH>` | auth | path to an OAuth client config (Google's download, as-is) |
| `--sheet-id <ID>` | all | spreadsheet ID |
| `--sheet-name <TAB>` | all | tab (sheet) name |
| `-r, --range <RANGE>` | get, patch, delete | part of the sheet: `I:J`, `A1:D10`, `A5:A` |
| `-f, --filter <COL>=<VALUE>` | get, patch, delete | select rows; repeatable (same column = OR, different columns = AND) |
| `-d, --data <...>` | post, patch | post: one row as a JSON array · patch: `COL=VALUE` |
| `--dry-run` | patch, delete | preview the affected rows, write nothing |

## Auth

Two methods. The flag you pass decides which one:

- `--service-account` → service account
- `--oauth-client` → OAuth2 (your Google account)

Passing both, or neither, is an error (exit 2).

### Service account — `--service-account`

A service account is a Google account for apps. No browser needed.

1. Create a service account and download its JSON key — follow
   [Google's guide](https://developers.google.com/workspace/guides/create-credentials#service-account-credentials).
2. Share your spreadsheet with the service account's email address
   (**Editor** if you want to use post/patch/delete).
3. Pass the key file: `gs --service-account /path/to/key.json ...`

### OAuth2 — `--oauth-client`

Your own Google account. The first run opens a browser once; after that, silent.

1. Create an OAuth client of type **Desktop app** — follow
   [Google's guide](https://developers.google.com/workspace/guides/create-credentials#desktop-app).
2. Download the client config (`client_secret.json`) and pass it as-is:
   `gs --oauth-client /path/to/client_secret.json ...`
3. First run: gs opens the browser, you approve, and the token is saved to
   `~/.config/gs/oauth_token.json`.

Pass the client file on **every** run — refreshing the token needs it. The cache only
stores tokens, never the client config.

## Rules that apply everywhere

- Exit code `0` = success, `1` = error, `2` = bad command line (missing or unknown
  flag — including a missing auth flag, `--sheet-id` or `--sheet-name`).
- Data goes to stdout; errors go to stderr.
- Matching is exact and case-sensitive. `--filter A=` matches empty cells.