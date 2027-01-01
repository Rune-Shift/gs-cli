# gs-cli

A CLI for CRUD operations on Google Sheets: `get`, `post`, `patch`, `delete`.

## Commands

Every command needs `--sheet-id <ID>` (the spreadsheet ID) and `--sheet-name <TAB>`
(the tab name).

### `gs get` — read

```bash
gs get                                  # whole sheet
gs get --range A1:C100                  # part of the sheet
gs get --f A=x                          # rows where A is exactly x
gs get --f A=x --f C=y                  # A=x AND C=y
gs get --f C=x --f C=y                  # C=x OR C=y
```

The output is JSON: column letter → list of values. A header row is just data like any
other. Every value is a string.

```json
{ "A": ["x", "y"], "B": ["1", "2"] }
```

No matches → `{}`, exit 0.

### `gs post` — add rows

Each `--d` adds **one row**: a JSON array of strings, filled left to right starting at
column A. Repeat `--d` to add more rows.

```bash
gs post --d '["103","New PR"]'
gs post --d '["103","New PR"]' --d '["104","Other"]'
```

- Always use single quotes — without them the shell eats the brackets.
- New rows land after the last row with data.
- To start data at a column other than A, pad with `""`:
  `--d '["","","x","y"]'` puts x in C and y in D.
- On success: no output, exit 0.

### `gs patch` — update one row

Find a row with `--f`, change it with `--d`. The selector must match **exactly one**
row — zero matches, or two or more, is an error and nothing is written.

```bash
gs patch --f A=a1 --d B=New
```

Only the columns you name change. Everything else in that row stays as it is.

### `gs delete` — remove rows

Every matching row is deleted.

```bash
gs delete --f B=done
```

On success: no output, exit 0. No matches: exit 0, nothing deleted.

### `--dry-run` — preview (patch and delete)

Prints exactly what the real command would act on (same format as `get`), and writes
nothing.

```bash
gs delete --dry-run --f B=done
```

## Flags

| Flag | Used with | What it does |
|---|---|---|
| `--service-account <PATH>` | auth | path to a service-account JSON key |
| `--oauth-client <PATH>` | auth | path to an OAuth client config (Google's download, as-is) |
| `--sheet-id <ID>` | all | spreadsheet ID |
| `--sheet-name <TAB>` | all | tab (sheet) name |
| `--range <RANGE>` | get, patch, delete | part of the sheet: `I:J`, `A1:D10`, `A5:A` |
| `--f <COL>=<VALUE>` | get, patch, delete | select rows; repeatable (same column = OR, different columns = AND) |
| `--d <...>` | post, patch | post: one row as a JSON array · patch: `COL=VALUE` |
| `--dry-run` | patch, delete | preview the affected rows, write nothing |

## Auth

Two methods. The flag you pass decides which one:

- `--service-account` → service account
- `--oauth-client` → OAuth2 (your Google account)

Passing both, or neither, is an error.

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

- Exit code `0` = success, `1` = error, `2` = bad command line.
- Data goes to stdout; errors go to stderr.
- Matching is exact and case-sensitive. `--f A=` matches empty cells.
