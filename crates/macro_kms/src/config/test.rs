use super::*;

#[test]
fn debug_never_prints_token() {
    std::env::set_var(ADDRESS_VAR, "http://127.0.0.1:8200");
    std::env::set_var(TOKEN_VAR, "sensitive-token-value");
    std::env::remove_var(TOKEN_FILE_VAR);
    let config = OpenBaoTransitConfig::from_env().unwrap();
    let printed = format!("{config:?}");
    assert!(!printed.contains("sensitive-token-value"));
    std::env::remove_var(ADDRESS_VAR);
    std::env::remove_var(TOKEN_VAR);
}

#[test]
fn ambiguous_token_sources_fail() {
    std::env::set_var(ADDRESS_VAR, "http://127.0.0.1:8200");
    std::env::set_var(TOKEN_VAR, "a");
    std::env::set_var(TOKEN_FILE_VAR, "/tmp/token");
    assert_eq!(
        OpenBaoTransitConfig::from_env(),
        Err(ConfigError::AmbiguousToken(TOKEN_VAR, TOKEN_FILE_VAR))
    );
    std::env::remove_var(ADDRESS_VAR);
    std::env::remove_var(TOKEN_VAR);
    std::env::remove_var(TOKEN_FILE_VAR);
}