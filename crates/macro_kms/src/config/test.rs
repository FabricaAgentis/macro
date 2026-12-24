use super::*;
use crate::test_env::{remove_var, set_var, EnvGuard};

#[test]
fn debug_never_prints_token() {
    let _guard = EnvGuard::new();
    set_var(ADDRESS_VAR, "http://127.0.0.1:8200");
    set_var(TOKEN_VAR, "sensitive-token-value");
    remove_var(TOKEN_FILE_VAR);
    let config = OpenBaoTransitConfig::from_env().unwrap();
    let printed = format!("{config:?}");
    assert!(!printed.contains("sensitive-token-value"));
    remove_var(ADDRESS_VAR);
    remove_var(TOKEN_VAR);
}

#[test]
fn ambiguous_token_sources_fail() {
    let _guard = EnvGuard::new();
    set_var(ADDRESS_VAR, "http://127.0.0.1:8200");
    set_var(TOKEN_VAR, "a");
    set_var(TOKEN_FILE_VAR, "/tmp/token");
    assert!(matches!(
        OpenBaoTransitConfig::from_env(),
        Err(ConfigError::AmbiguousToken(TOKEN_VAR, TOKEN_FILE_VAR))
    ));
    remove_var(ADDRESS_VAR);
    remove_var(TOKEN_VAR);
    remove_var(TOKEN_FILE_VAR);
}