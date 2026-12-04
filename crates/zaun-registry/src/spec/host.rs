//! DNS host names, as links and registry policies use them.

use super::checked::{checked_string, string_schema};

/// Longest DNS name, bytes.
const HOST_MAX: usize = 253;

/// Checks a DNS host name: lowercase ASCII letters, digits and hyphens in dot-separated
/// labels of 1–63 bytes, at least two labels, a last label that starts with a letter (so no
/// IP address in any notation), and not `localhost`. Non-ASCII names are written in their
/// `xn--` form.
pub(crate) fn host_name(host: &str) -> Result<(), String> {
    if host.is_empty() || host.len() > HOST_MAX {
        return Err(format!("use a host name of 1-{HOST_MAX} bytes"));
    }
    let label_ok = |l: &str| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 || !labels.iter().all(|l| label_ok(l)) {
        return Err("use a lowercase DNS name with at least one dot, like example.org".to_owned());
    }
    let tld_ok = labels
        .last()
        .and_then(|l| l.bytes().next())
        .is_some_and(|b| b.is_ascii_lowercase());
    if !tld_ok {
        return Err("use a DNS name, never an IP address".to_owned());
    }
    if host == "localhost" || host.ends_with(".localhost") {
        return Err("localhost is not allowed".to_owned());
    }
    Ok(())
}

checked_string!(
    /// A DNS host name, like `objects.githubusercontent.com`: lowercase, at least one dot,
    /// never an IP address or `localhost`.
    HostName,
    host_name,
    string_schema(
        "DNS host name (lowercase, at least one dot, no IP address).",
        Some(r"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]([a-z0-9-]{0,61}[a-z0-9])?$"),
        3,
        HOST_MAX
    )
);
