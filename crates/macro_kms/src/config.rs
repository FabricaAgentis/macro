use std::fs;
use std::path::PathBuf;

use zeroize::Zeroizing;

use crate::key_id::reject_aws_alias_for_openbao;
use crate::provider::{read_optional_env, ConfigError};

pub const ADDRESS_VAR: &str = "OPENBAO_ADDRESS";
pub const MOUNT_VAR: &str = "OPENBAO_TRANSIT_MOUNT";
pub const TOKEN_VAR: &str = "OPENBAO_TRANSIT_TOKEN";
pub const TOKEN_FILE_VAR: &str = "OPENBAO_TRANSIT_TOKEN_FILE";

const DEFAULT_MOUNT: &str = "transit";

/// A Transit key name configured for one encryption domain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitKeyName(pub String);

impl std::fmt::Display for TransitKeyName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Root-scoped OpenBao Transit client configuration.
#[derive(Clone)]
pub struct OpenBaoTransitConfig {
    pub address: String,
    pub mount: String,
    token_source: TokenSource,
}

#[derive(Clone)]
enum TokenSource {
    Inline(Zeroizing<String>),
    File(PathBuf),
}

impl std::fmt::Debug for OpenBaoTransitConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenBaoTransitConfig")
            .field("address", &self.address)
            .field("mount", &self.mount)
            .field("token", &"<redacted>")
            .finish()
    }
}

impl OpenBaoTransitConfig {
    /// Load from the environment. Fails when OpenBao is selected but required
    /// settings are missing or ambiguous.
    pub fn from_env() -> Result<Self, ConfigError> {
        let address = read_optional_env(ADDRESS_VAR)?
            .filter(|value| !value.trim().is_empty())
            .ok_or(ConfigError::Missing(ADDRESS_VAR))?;
        let mount = read_optional_env(MOUNT_VAR)?
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_MOUNT.to_owned());
        let inline = read_optional_env(TOKEN_VAR)?;
        let file = read_optional_env(TOKEN_FILE_VAR)?;
        let token_source = match (inline, file) {
            (Some(_), Some(_)) => {
                return Err(ConfigError::AmbiguousToken(TOKEN_VAR, TOKEN_FILE_VAR));
            }
            (Some(token), None) => {
                let token = token.trim().to_owned();
                if token.is_empty() {
                    return Err(ConfigError::Blank(TOKEN_VAR));
                }
                TokenSource::Inline(Zeroizing::new(token))
            }
            (None, Some(path)) => {
                let path = path.trim().to_owned();
                if path.is_empty() {
                    return Err(ConfigError::Blank(TOKEN_FILE_VAR));
                }
                TokenSource::File(PathBuf::from(path))
            }
            (None, None) => return Err(ConfigError::Missing(TOKEN_VAR)),
        };
        Ok(Self {
            address,
            mount,
            token_source,
        })
    }

    /// In-process configuration for wire-level unit tests (no environment reads).
    #[cfg(test)]
    pub(crate) fn for_test(
        address: impl Into<String>,
        mount: impl Into<String>,
        token: impl Into<String>,
    ) -> Self {
        Self {
            address: address.into(),
            mount: mount.into(),
            token_source: TokenSource::Inline(Zeroizing::new(token.into())),
        }
    }

    pub fn read_token(&self) -> Result<Zeroizing<String>, ConfigError> {
        match &self.token_source {
            TokenSource::Inline(token) => Ok(Zeroizing::new(token.to_string())),
            TokenSource::File(path) => {
                let raw = fs::read_to_string(path).map_err(|_| ConfigError::Blank(TOKEN_FILE_VAR))?;
                let token = raw.trim().to_owned();
                if token.is_empty() {
                    return Err(ConfigError::Blank(TOKEN_FILE_VAR));
                }
                Ok(Zeroizing::new(token))
            }
        }
    }
}

/// Reads `env_var` or uses `default` when unset; rejects AWS alias/ARN shapes.
pub fn resolve_transit_key_name(
    env_var: &'static str,
    default: &'static str,
) -> Result<TransitKeyName, ConfigError> {
    let value = read_optional_env(env_var)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_owned());
    reject_aws_alias_for_openbao(&value).map_err(ConfigError::InvalidKeyName)?;
    Ok(TransitKeyName(value))
}

#[cfg(test)]
#[path = "config/test.rs"]
mod test;