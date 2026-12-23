use std::collections::BTreeSet;

use digy_dep::worker::logic::{
    contiguous_height, next_missing_heights, pending_window, should_confirm,
};

#[test]
fn pending_window_covers_last_min_confirmations() {
    assert_eq!(pending_window(1000, 12), (989, 1000));
}

#[test]
fn block_confirms_when_depth_reaches_min_confirmations() {
    assert!(should_confirm(1000, 988, 12));
    assert!(!should_confirm(1000, 989, 12));
}

#[test]
fn next_missing_heights_fills_holes_first() {
    let existing = BTreeSet::from([10, 11, 13]);
    assert_eq!(next_missing_heights(11, 20, &existing, 3), vec![12, 14, 15]);
}

#[test]
fn contiguous_height_stops_before_hole() {
    let existing = BTreeSet::from([10, 11, 13]);
    assert_eq!(contiguous_height(11, &existing), 11);
    let filled = BTreeSet::from([10, 11, 12, 13]);
    assert_eq!(contiguous_height(11, &filled), 13);
}
