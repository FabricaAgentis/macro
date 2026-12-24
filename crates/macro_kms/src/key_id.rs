use thiserror::Error;

/// Stored in `kms_key_id` columns for OpenBao-backed ciphertexts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredKeyId {
    mount: String,
    key_name: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StoredKeyIdError {
    #[error("stored kms key id is not an OpenBao transit reference")]
    NotOpenBao,
    #[error("stored kms key id has invalid format")]
    Malformed,
    #[error("stored kms key id references a legacy AWS KMS key")]
    LegacyAws,
}

impl StoredKeyId {
    pub const PREFIX: &'static str = "openbao:";

    pub fn new(mount: &str, key_name: &str) -> Self {
        Self {
            mount: mount.to_owned(),
            key_name: key_name.to_owned(),
        }
    }

    pub fn mount(&self) -> &str {
        &self.mount
    }

    pub fn key_name(&self) -> &str {
        &self.key_name
    }

    pub fn matches_config(&self, mount: &str, key_name: &str) -> bool {
        self.mount == mount && self.key_name == key_name
    }
}

impl std::fmt::Display for StoredKeyId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}{}/{}", Self::PREFIX, self.mount, self.key_name)
    }
}

impl StoredKeyId {
    pub fn parse(stored: &str) -> Result<Self, StoredKeyIdError> {
        let stored = stored.trim();
        if stored.starts_with("arn:aws:kms:") {
            return Err(StoredKeyIdError::LegacyAws);
        }
        let rest = stored
            .strip_prefix(Self::PREFIX)
            .ok_or(StoredKeyIdError::NotOpenBao)?;
        let (mount, key_name) = rest
            .split_once('/')
            .filter(|(mount, key)| !mount.is_empty() && !key.is_empty())
            .ok_or(StoredKeyIdError::Malformed)?;
        Ok(Self {
            mount: mount.to_owned(),
            key_name: key_name.to_owned(),
        })
    }
}

pub fn reject_aws_alias_for_openbao(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.starts_with("alias/") || trimmed.starts_with("arn:aws:kms:") {
        Err("AWS KMS key identifiers are not valid when MACRO_KMS_PROVIDER=openbao")
    } else if trimmed.is_empty() {
        Err("key name must be nonblank")
    } else if trimmed.contains('/')
        || trimmed.contains("..")
        || trimmed.contains('\0')
        || trimmed.contains('%')
    {
        Err("transit key name must be a single safe path segment")
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "key_id/test.rs"]
mod test;