use super::*;

#[test]
fn unset_defaults_to_aws() {
    std::env::remove_var(PROVIDER_VAR);
    assert_eq!(
        macro_kms_provider_from_env().unwrap(),
        MacroKmsProvider::Aws
    );
}