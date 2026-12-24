pub mod chain;
pub mod db;
pub mod processing;
pub mod worker;

pub fn shorten_middle(value: &str, max_len: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max_len {
        return value.to_string();
    }
    if max_len <= 2 {
        return ".".repeat(max_len);
    }

    let keep = max_len - 2;
    let left = keep.div_ceil(2);
    let right = keep / 2;
    let prefix: String = chars[..left].iter().collect();
    let suffix: String = chars[chars.len() - right..].iter().collect();
    format!("{prefix}..{suffix}")
}
