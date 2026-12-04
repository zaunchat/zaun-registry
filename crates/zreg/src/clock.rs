//! The one place zreg reads the wall clock. Commands take `now` from here unless a test or
//! the operator passes `--now`.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::fail::Fail;

/// Now, Unix seconds.
#[allow(clippy::disallowed_methods)] // the single clock read; everything else gets `now` passed in
pub fn now() -> Result<u64, Fail> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| {
            Fail::usage("this computer's clock is before 1970; set the clock or pass --now")
        })
}

/// `given` when set, else now.
pub fn or_now(given: Option<u64>) -> Result<u64, Fail> {
    given.map_or_else(now, Ok)
}
