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
