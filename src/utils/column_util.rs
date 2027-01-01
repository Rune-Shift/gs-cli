const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Converts a 1-based column index to its name: 1 → "A", 26 → "Z", 27 → "AA".
///
/// Uses bijective base-26 (there is no zero column), so it panics if `index`
/// is 0.
pub fn index_to_column_name(index: u32) -> String {
    assert!(index > 0, "Column index should be greater than 0");
    let mut i = index;
    let mut labels: Vec<String> = Vec::new();

    while i > 0 {
        let mut group = i / 26;
        let remainder = i % 26;

        if remainder == 0 {
            labels.push((ALPHABET[25] as char).to_string());
            group -= 1;
        } else {
            labels.push((ALPHABET[(remainder - 1) as usize] as char).to_string());
        }

        i = group;
    }
    labels.reverse();
    labels.join("")
}

/// Resolves the column bounds of an A1 range to 1-based indices,
/// e.g. "Sheet1!A5:C10" → (1, 3).
///
/// Expects a sheet-prefixed range ("Sheet!A:B"); row numbers are discarded.
/// Returns `None` if the range lacks a `!` or a `:` (a single-column cell
/// reference like "Sheet1!A5" fails).
pub fn column_range_to_index(range: &str) -> Option<(u32, u32)> {
    return match get_min_max_from_range(range) {
        Some((min, max)) => Some((column_to_index(min), column_to_index(max))),
        None => None,
    };
}

/// Converts a column name to its 1-based index: "A" → 1, "Z" → 26, "AA" → 27.
///
/// Names are uppercased internally. Non-alphabetic characters (and the empty
/// string) do not error — they produce a garbage index via byte arithmetic,
/// so callers must validate first.
pub fn column_to_index(name: String) -> u32 {
    let mut index = 0;
    for char in name.chars() {
        index = (index * 26) + letter_to_index(&char.to_string())
    }

    index
}

/// Extracts the starting row number from a sheet-prefixed A1 notation range:
/// "Sheet1!A5:C10" → 5, "Sheet1!B10:E15" → 10, "Sheet1!5:10" → 5.
///
/// Returns `None` when there is no row number to extract: a range without the
/// sheet prefix ("B10:E15"), a column-only range ("Sheet1!A:ZZZ"), or other
/// malformed input. Quoted sheet names as the API echoes them
/// ("'Sheet 1'!A5:C10") are fine — only what follows the last `!` matters.
pub fn get_start_padding(range: &str) -> Option<u32> {
    let split = range.rsplit_once("!");

    return match split {
        Some((_, range)) => {
            return match range.split_once(":") {
                Some((min, _)) => {
                    let digit: String = min.chars().skip_while(|c| !c.is_ascii_digit()).collect();
                    return digit.parse().ok();
                }
                None => None,
            };
        }
        None => None,
    };
}

/// Maps a single letter to its 1-based position, case-insensitively
/// ('a' and 'A' → 1). Assumes the input is a single A-Z letter.
fn letter_to_index(letter: &str) -> u32 {
    (letter.to_ascii_uppercase().as_bytes()[0] - b'A' + 1) as u32
}

/// Splits a sheet-prefixed A1 range into its `(min, max)` column names,
/// discarding the sheet name and any row numbers: "Sheet1!A5:C10"
/// → ("A", "C").
///
/// Returns `None` if the range has no `!` or no `:`.
fn get_min_max_from_range(range: &str) -> Option<(String, String)> {
    let splits = range.rsplit_once("!");

    return match splits {
        Some(value) => {
            let range_split = value.1.split_once(":");

            return match range_split {
                Some(min_max_value) => {
                    let min_range_name: String = min_max_value
                        .0
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();

                    let max_range_name: String = min_max_value
                        .1
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();

                    Some((min_range_name, max_range_name))
                }
                None => None,
            };
        }
        None => None,
    };
}
