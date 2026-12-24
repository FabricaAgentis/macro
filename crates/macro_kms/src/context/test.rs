use std::collections::HashMap;

use super::canonical_encryption_context;

#[test]
fn context_is_stable_under_key_order() {
    let a = HashMap::from([("a".into(), "1".into()), ("b".into(), "2".into())]);
    let b = HashMap::from([("b".into(), "2".into()), ("a".into(), "1".into())]);
    assert_eq!(
        canonical_encryption_context(&a),
        canonical_encryption_context(&b)
    );
}

#[test]
fn length_prefixes_separate_adjacent_parts() {
    let one = HashMap::from([("ab".into(), "c".into())]);
    let two = HashMap::from([("a".into(), "bc".into())]);
    assert_ne!(
        canonical_encryption_context(&one),
        canonical_encryption_context(&two)
    );
}