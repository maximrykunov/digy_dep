pub struct SortCol {
    pub href: String,
    pub mark: &'static str,
}

pub fn normalize_sort(raw: Option<&str>, allowed: &[&str], default: &str) -> String {
    raw.map(str::trim)
        .filter(|value| allowed.contains(value))
        .unwrap_or(default)
        .to_string()
}

pub fn normalize_dir(raw: Option<&str>, default: &str) -> String {
    match raw.map(str::trim) {
        Some("asc") => "asc".to_string(),
        Some("desc") => "desc".to_string(),
        _ => default.to_string(),
    }
}

pub fn next_dir<'a>(
    current_sort: &str,
    current_dir: &str,
    column: &str,
    default_dir: &'a str,
) -> &'a str {
    if current_sort == column {
        if current_dir == "asc" { "desc" } else { "asc" }
    } else {
        default_dir
    }
}

pub fn sort_mark(current_sort: &str, current_dir: &str, column: &str) -> &'static str {
    if current_sort != column {
        ""
    } else if current_dir == "asc" {
        " ↑"
    } else {
        " ↓"
    }
}

pub fn push_param(parts: &mut Vec<String>, key: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        parts.push(format!("{key}={value}"));
    }
}

pub fn finish_href(path: &str, parts: Vec<String>) -> String {
    if parts.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", parts.join("&"))
    }
}
