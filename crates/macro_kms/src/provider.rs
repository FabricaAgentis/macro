use macro_env_var::optional_read_env_var;
use thiserror::Error;

const PROVIDER_VAR: &str = "MACRO_KMS_PROVIDER";

/// Which backing KMS Macro uses for application-level encryption.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MacroKmsProvider {
    Aws,
    OpenBao,
}

impl MacroKmsProvider {
    fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "aws" | "" => Ok(Self::Aws),
            "openbao" => Ok(Self::OpenBao),
            _ => Err(ConfigError::UnsupportedProvider(value.to_owned())),
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error(
        "{0} and {1} must not both be set; supply exactly one OpenBao transit token source"
    )]
    AmbiguousToken(&'static str, &'static str),
    #[error("{0} is required when MACRO_KMS_PROVIDER=openbao")]
    Missing(&'static str),
    #[error("{0} must be a nonblank value")]
    Blank(&'static str),
    #[error("MACRO_KMS_PROVIDER={0} is not supported")]
    UnsupportedProvider(String),
    #[error("{0}")]
    InvalidKeyName(&'static str),
    #[error("{0} contains non-UTF-8 data")]
    InvalidUnicode(&'static str),
}

pub(crate) fn read_optional_env(name: &'static str) -> Result<Option<String>, ConfigError> {
    optional_read_env_var(name).map_err(|_| ConfigError::InvalidUnicode(name))
}

/// Reads [`PROVIDER_VAR`]; unset or `aws` selects AWS KMS.
pub fn macro_kms_provider_from_env() -> Result<MacroKmsProvider, ConfigError> {
    let value = read_optional_env(PROVIDER_VAR)?;
    match value.as_deref() {
        None => Ok(MacroKmsProvider::Aws),
        Some(raw) => MacroKmsProvider::parse(raw),
    }
}

#[cfg(test)]
#[path = "provider/test.rs"]
mod test;