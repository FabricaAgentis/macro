//! Synchronized `std::env` access for unit tests (Rust Edition 2024).

use std::sync::Mutex;
use std::sync::MutexGuard;

pub(crate) static ENV_LOCK: Mutex<()> = Mutex::new(());

pub(crate) struct EnvGuard(#[allow(dead_code)] MutexGuard<'static, ()>);

impl EnvGuard {
    pub(crate) fn new() -> Self {
        Self(ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner()))
    }
}

pub(crate) fn set_var(key: &str, value: &str) {
    // SAFETY: callers hold [`EnvGuard`]; tests do not touch the same keys concurrently.
    unsafe { std::env::set_var(key, value) }
}

pub(crate) fn remove_var(key: &str) {
    unsafe { std::env::remove_var(key) }
}