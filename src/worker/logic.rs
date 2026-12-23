use std::collections::BTreeSet;

pub fn pending_window(node_height: i64, min_confirmations: i32) -> (i64, i64) {
    let min_confirmations = i64::from(min_confirmations.max(0));
    let start = (node_height - min_confirmations + 1).max(0);
    (start, node_height)
}

pub fn should_confirm(node_height: i64, number: i64, min_confirmations: i32) -> bool {
    node_height - number >= i64::from(min_confirmations)
}

pub fn next_missing_heights(
    processed_height: i64,
    node_height: i64,
    existing: &BTreeSet<i64>,
    limit: usize,
) -> Vec<i64> {
    ((processed_height + 1)..=node_height)
        .filter(|height| !existing.contains(height))
        .take(limit)
        .collect()
}

pub fn contiguous_height(processed_height: i64, existing: &BTreeSet<i64>) -> i64 {
    let mut height = processed_height;
    while existing.contains(&(height + 1)) {
        height += 1;
    }
    height
}
