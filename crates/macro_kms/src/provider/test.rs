use super::*;
use crate::test_env::{remove_var, EnvGuard};

#[test]
fn unset_defaults_to_aws() {
    let _guard = EnvGuard::new();
    remove_var(PROVIDER_VAR);
    assert_eq!(
        macro_kms_provider_from_env().unwrap(),
        MacroKmsProvider::Aws
    );
}