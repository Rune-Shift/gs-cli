const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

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

pub fn column_range_to_index(range: &str) -> Option<(u32, u32)> {
    return match get_min_max_from_range(range) {
        Some((min, max)) => Some((column_to_index(min), column_to_index(max))),
        None => None,
    };
}

pub fn column_to_index(name: String) -> u32 {
    let mut index = 0;
    for char in name.chars() {
        index = (index * 26) + letter_to_index(&char.to_string())
    }

    index
}

fn letter_to_index(letter: &str) -> u32 {
    (letter.to_ascii_uppercase().as_bytes()[0] - b'A' + 1) as u32
}

fn get_min_max_from_range(range: &str) -> Option<(String, String)> {
    let splits = range.split_once("!");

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
