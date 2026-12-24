use std::fs;
use std::path::PathBuf;

use macro_env_var::optional_read_env_var;
use zeroize::Zeroizing;

use crate::key_id::reject_aws_alias_for_openbao;
use crate::provider::ConfigError;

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
        let address = optional_read_env_var(ADDRESS_VAR)?
            .filter(|value| !value.trim().is_empty())
            .ok_or(ConfigError::Missing(ADDRESS_VAR))?;
        let mount = optional_read_env_var(MOUNT_VAR)?
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_MOUNT.to_owned());
        let inline = optional_read_env_var(TOKEN_VAR)?;
        let file = optional_read_env_var(TOKEN_FILE_VAR)?;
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
    let value = optional_read_env_var(env_var)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_owned());
    reject_aws_alias_for_openbao(&value).map_err(ConfigError::InvalidKeyName)?;
    Ok(TransitKeyName(value))
}

#[cfg(test)]
#[path = "config/test.rs"]
mod test;