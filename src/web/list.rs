pub const PAGE_SIZE: i64 = 50;

pub fn nonempty(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

pub fn last_page(total: i64) -> i64 {
    if total <= 0 {
        1
    } else {
        (total + PAGE_SIZE - 1) / PAGE_SIZE
    }
}

pub fn normalize_page(raw: Option<&str>, total: i64) -> i64 {
    let last = last_page(total);
    let parsed = raw.and_then(|value| value.parse::<i64>().ok()).unwrap_or(1);
    parsed.clamp(1, last)
}

pub fn page_offset(page: i64) -> i64 {
    (page - 1) * PAGE_SIZE
}
