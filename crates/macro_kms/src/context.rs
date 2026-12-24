//! Canonical derived-key context for OpenBao Transit (`derived=true` keys).

use std::collections::HashMap;

use base64::{engine::general_purpose::STANDARD, Engine};

/// Sorts map entries by key, length-prefixes each key and value, then base64-encodes.
pub fn canonical_encryption_context(context: &HashMap<String, String>) -> String {
    let mut keys: Vec<&String> = context.keys().collect();
    keys.sort();
    let mut buffer = Vec::new();
    for key in keys {
        let value = &context[key];
        append_length_prefixed(&mut buffer, key.as_bytes());
        append_length_prefixed(&mut buffer, value.as_bytes());
    }
    STANDARD.encode(buffer)
}

fn append_length_prefixed(output: &mut Vec<u8>, value: &[u8]) {
    output.extend_from_slice(&(value.len() as u64).to_be_bytes());
    output.extend_from_slice(value);
}

#[cfg(test)]
#[path = "context/test.rs"]
mod test;