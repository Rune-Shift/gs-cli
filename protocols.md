# gs Protocol

The spec for `gs-cli` — a CLI for CRUD operations on Google Sheets.
`README.md` is the user guide. If something is not written here as supported, `gs` does not support it.

Four commands: `get`, `post`, `patch`, `delete`.

---

## 1. Data model

- A sheet is a grid of cells.
- Every value is a string — the formatted value, what you see in the Sheets UI.
- Cells are named by column letter + row number (A1-notation). Columns are never named.

---

## 2. Column addressing

- `--filter` and `patch`'s `--data` use column letters as keys: `A`…`Z`, then `AA`…`ZZ`, then `AAA`…
  (`post --data` is different — it takes whole rows as JSON arrays, no column letters.)
- `--filter` is the only selector flag. `get` and `patch` share it, with the same matching rules.
- Columns count like an odometer with no zero digit: `A=1 … Z=26, AA=27 … ZZ=702, AAA=703`.
- Input is uppercased — in Sheets, `a` and `A` are the same column.
- Bad column letters are an error: `--filter 1A=x` (not letters), `--filter A1=x` (a cell, not a column).
- Columns sort by number, not alphabetically: `Z` comes before `AA`.

---

## 3. Output format

`gs get` prints JSON: the `range` the API returned (with the tab name), and a `values` object — one entry per row, keyed by the row's absolute number in the sheet (1-based, as a string), each entry mapping column letter → that row's value in that column.

```json
{
  "range": "Sheet1!A1:C3",
  "values": {
    "1": {"A": "a1", "B": "b1", "C": "c1"},
    "2": {"A": "a2", "B": "", "C": "c2"},
    "3": {"A": "a3", "B": "b3", "C": "c3"}
  }
}
```

1. One entry per row inside `values`, keyed by its absolute row number; entries in ascending order.
2. Keys are column letters. Every row carries the same key set — no row is missing a key.
3. Empty cell = `""`.
4. Only used columns are printed. A fully empty column between used ones is kept, in place — every row carries that key with `""`.
5. Keys match the range you asked for: `--range I:J` → keys `I`, `J`.
6. Within a row, keys appear in sheet order — numeric, not alphabetical (§2): `Z` before `AA`.
7. Empty sheet or no results → `values` is `{}`.
8. All values are strings.
9. With `--filter`, only the matching rows are printed — each under its original row number.

---

## 4. What the API does with empty cells

When reading, the Google Sheets API:

- drops empty cells at the end of a row;
- keeps empty cells in the middle of a row (that has data) as `""`;
- keeps empty rows between data rows;
- drops empty rows after the last data row.

Two consequences, handled by gs for you:

- Rows come back with different lengths, so gs pads every row — all rows carry the same keys.
- Empty rows after the data never show up in `get`.

---

## 5. Global rules

| Item | Decision |
|---|---|
| Exit codes | `0` = success, `1` = any error, `2` = bad command line (missing or unknown flag) |
| Output streams | Data → stdout; errors and warnings → stderr |
| Successful writes | `post`, `patch` and `delete` all print a success message |
| Connection flags | `--service-account`, `--oauth-client`, `--sheet-id`, `--sheet-name` — flags only |
| Config file / env vars | None. Everything arrives as a flag (§8) |
| Auth method | `--service-account` → service account; `--oauth-client` → OAuth2; both or neither → error |

---

## 6. Command: `gs get`

### Flags

| Flag | What it does |
|---|---|
| `-r, --range <RANGE>` | Which part of the sheet to read: `I:J`, `A1:D10`, `A5:A`. The tab always comes from `--sheet-name`. Also works with `patch`/`delete`; not with `post` |
| `-f, --filter <COL>=<VALUE>` | Filter rows. Repeatable. Exact, case-sensitive match against formatted values. See "Combining multiple `--filter`" below |

### `--range` rules

- Range only (`I:J`, `A1:D10`); the tab always comes from `--sheet-name`.
- Works with `get`, `patch`, `delete`. Not with `post` — new rows always land after the
  last row with data, so a range would mean nothing there.
- If omitted: `A:ZZZ` (the whole sheet).
- With `patch`/`delete`, `--range` limits the search to that part of the sheet.
  The `--filter` columns must be inside it.

### `--filter` rules

- `COL` must be valid column letters (§2). If not: error, exit 1.
- Split on the **first `=`** only: `--filter A=x=y` filters for the value `x=y`.
- `--filter` columns must be inside `--range`: `--filter C=xyz --range A:B` is an error
  ("Filter column(s) [C] are not inside range A:B").
- Matching is exact string comparison, case-sensitive, against formatted values.
  A cell showing `"$30.00"` does not match `--filter B=30`.
- `--filter A=` (empty value) matches empty cells. `""` is just another value — no special
  rules. In `delete` this deletes every row with an empty A; use `--dry-run` first if
  you are not sure.

### Combining multiple `--filter`

- Different columns → AND: `--filter A=x --filter C=y` matches rows where A=x **and** C=y.
- Same column repeated → OR: `--filter A=x --filter A=y` matches rows where A is x **or** y.

```bash
gs get --filter A=x --filter C=y                     # A=x AND C=y
gs get --filter C=x --filter C=y                     # C=x OR C=y
```

### Behavior

- No matches → `values` is `{}`, exit `0`.

### Examples

```bash
gs get                                     # whole sheet
gs get --range A1:B2                       # keys A,B; rows 1–2
gs get --filter A=x                             # exact match
gs get --filter A=x --filter C=y                     # AND
gs get --filter C=x --filter C=y                     # OR
gs get --range A:B --filter A=x                 # ok — A is inside A:B
gs get --range A:B --filter C=x                 # ERROR: C is outside A:B
gs get --filter 1A=x                            # ERROR: '1A' is not a column
```

---

## 7. Commands: `post`, `patch`, `delete`

### `gs post` — add rows

Flags: `--data` (`-d`).

Each `--data` flag adds **one row**: a JSON array of strings, filled left to right starting
at column A (first element = A). Repeat `--data` to add more rows.

```bash
gs post --data '["103","New PR"]'                       # one row: A=103, B="New PR"
gs post --data '["103","New PR"]' --data '["104","Other"]' # two rows
```

- Each `--data` must be a JSON array of strings. Anything else → error.
  There are no column letters in `post` — no `A=` prefix.
- Values are plain JSON strings. A `"` inside a value is written `\"`.
  Always wrap the whole value in single quotes — otherwise the shell eats the brackets.
  gs itself never interprets quotes.
- Rows may have different lengths. Cells past the end of a row are `""`.
- No `--data` → error.
- An all-empty row (`--data '["","",""]'`) is allowed. It just won't show up in `get`
  (the API drops empty rows after the data).
- New rows are appended after the last row with data. Empty space after the data gets
  filled; empty rows in the middle of the sheet are never touched. gs never picks the
  row number — the API does.
- Writes behave like typing in the Sheets UI: Sheets parses numbers and dates.
  Side effect: post `"030"`, read back `"30"` — so a later `--filter A=030` won't match.
- The whole batch is written in one API call.
- On success, post prints a success message to stdout with the number of rows added, e.g. `1 row(s) posted to sheet sdk_core`; exit 0.

### `gs patch` — update one row

Flags: `--filter` (`-f`), `--data` (`-d`), `--range` (`-r`), `--dry-run`.

A patch finds **one** row and changes it.

```bash
gs patch --filter A=a1 --data B=New                 # the row where A=a1 gets B=New
gs patch --filter A=a1 --data B=New --data C=done      # that row gets B=New and C=done
gs patch --dry-run --filter A=a1 --data B=New        # previews the change, writes nothing
```

**Finding the row** — `--filter`, with the same rules as `get`.
It searches the whole sheet, or only the `--range` part if you give one
(`--filter` columns must be inside the range).

**The selector must match exactly one row:**

| Matches | What happens |
|---|---|
| 0 | error ("No match found for filter …"), exit 1 |
| 1 | the update is applied, exit 0 |
| 2 or more | error ("Matched N rows. Nothing written; narrow the selector with --filter or --range"), exit 1 |

Why: rows are identified by their content, not by their row number. Row numbers shift
when rows are inserted or deleted, and a patch aimed at a shifted row would silently
change the wrong row. A content match either finds the row or fails with an error.
If two rows match, run `gs get --filter A=a1` to see both — get is not limited to one row.

**The update** — `--data COL=VALUE`:

- Plain values only (no arrays), one column per flag. Split on the first `=`.
- Column letters are validated (§2).
- Only the columns you name change. Every other cell in that row stays exactly as it is.
- The same column twice (`--data B=x --data B=y`) → error.
- No `--data` → error — a patch with nothing to change does nothing.
- No `--filter` → error — you cannot patch the whole sheet.

Writes use the same mode as post (typed-in-UI parsing, same side effects):
one single-cell write per named column, in one batched API call.
On success, patch prints e.g. `Column(s) [B, C] at row 14 have been updated`; exit 0.

**Preview** — `--dry-run` prints the matched row twice: as it is now (`current`) and
with the `--data` values applied (`updated`), and writes nothing:

```json
{
  "current": {"A": "a1", "B": "old"},
  "updated": {"A": "a1", "B": "New"}
}
```

Same parsing, same errors — a malformed `--data` fails here too; the exactly-one-row
rule still applies. Exit 0, JSON on stdout. The `updated` values are shown exactly as
provided — the typed-in-UI parsing (numbers, dates) is not simulated in the preview.

### `gs delete` — remove rows

Flags: `--filter` (`-f`), `--range` (`-r`), `--dry-run`.

```bash
gs delete --filter B=done                # every row whose B is done
gs delete --filter A=a1 --filter A=a2         # rows where A is a1 or a2
gs delete --dry-run --filter B=done       # shows the rows, deletes nothing
```

- Selector: `--filter`, same rules as get/patch. Whole sheet, or the `--range` part if you
  give one (`--filter` columns must be inside the range).
- Every matching row is deleted. Unlike patch, there is no "exactly one" rule — delete
  is for bulk work. Use `--dry-run` to check the scope first.
- `--dry-run` prints the rows that would be deleted and deletes nothing: a header line
  `N row(s) to delete:` followed by the matched rows as JSON (values only, no range
  wrapper). Same parsing, same errors. Exit 0, output on stdout.
- No `--filter` → error.
- No matches → exit `0`, nothing deleted, prints `Nothing to delete`. Nothing was
  destroyed, so this is safe; scripts can run delete repeatedly without failing.
- Rows are really deleted, not just cleared: rows below shift up. That's fine, because
  rows are identified by content, not position. Scattered rows are removed bottom-up in
  one batch call, so row numbers never shift mid-operation.

---

## 8. Auth

Two methods, two flags. The flag you pass decides the method:

| Flag | Method |
|---|---|
| `--service-account <path>` | Service account — a Google JSON key, no browser needed |
| `--oauth-client <path>` | OAuth2 — your Google account; one browser approval, then silent |
| both, or neither | error, exit 2 |

### OAuth2

- `--oauth-client <path>` = the OAuth client config downloaded from Google Cloud Console
  (`client_secret.json`), used as-is. gs reads `client_id`/`client_secret` from it;
  if they are missing → error ("not an OAuth client file").
- Pass the client file on every run — refreshing a token needs it. The cache stores
  tokens only, never the app identity.
- First run: gs opens the browser to Google's consent page; you approve; gs saves the
  token to `~/.config/gs/oauth_token.json` (permissions `0600`). Every run after that
  is silent.
- Scope: full access to spreadsheets — writes need it. The first run will show Google's
  "unverified app" warning. Normal for a personal tool.

### No config file, no env vars

- gs reads no config file and no environment variables. Every connection value arrives
  as a flag, every run.
- Why: one user works with many sheets — a config file with a default sheet-id would
  lock gs to one sheet. And env-var expansion is the shell's job:
  `gs --sheet-id "$MY_SHEET"` already works; gs receives the final value either way.
- Want per-machine defaults? Use a shell alias or function.

---

## 9. Implementation notes (for whoever writes the code — safe to skip)

- Column-letter conversion is its own small module with unit tests
  (bijective base-26: `Z→26`, `AA→27`, `ZZ→702`, `AAA→703`).
- When reading, take the range origin from the **response's** `range`, not the request
  (fall back to row 1 if the response has none). Output rows are keyed by absolute
  sheet position — origin plus the row's offset within the returned block.
- One `values.get` per read — no pagination needed for real-world sheet sizes.
- API parameters: `valueInputOption=USER_ENTERED` for post/patch writes;
  `insertDataOption=INSERT_ROWS` for the append; one `values.append` call per post;
  one batch call for patch/delete.
- OAuth2 scope: `https://www.googleapis.com/auth/spreadsheets`.
