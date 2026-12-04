//! Which resolved addresses a fetch may connect to: public unicast only. The same table as
//! the host's bot fetcher (`zaun-bot-runtime`'s `http::addr`), which this crate cannot
//! depend on because it pulls in the WebAssembly runtime.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether `ip` is a public unicast address. Loopback, private, link-local, unique-local,
/// shared (CGNAT), documentation, benchmarking, multicast, reserved, and IPv6 forms that
/// embed an IPv4 address (mapped, compatible, NAT64, 6to4) of a non-public one, are not.
#[must_use]
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_public(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4_public(v4),
            None => v6_public(v6),
        },
    }
}

fn v4_public(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (b & 0xC0) == 64)
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b & 0xFE) == 18)
        || a >= 240;
    !special
}

fn v6_public(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let special = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (s[0] & 0xFE00) == 0xFC00
        || (s[0] & 0xFFC0) == 0xFE80
        || (s[0] & 0xFFC0) == 0xFEC0
        || (s[0] == 0x2001 && s[1] == 0x0DB8)
        || (s[0] == 0x2001 && s[1] < 0x0200)
        || (s[0] == 0x0064 && s[1] == 0xFF9B)
        || s[0] == 0x2002
        || (s[0] == 0x0100 && s[1..4] == [0, 0, 0])
        || ip.to_ipv4().is_some();
    !special
}

#[cfg(test)]
mod tests {
    use super::is_public;

    #[test]
    fn classification() {
        let cases = [
            ("140.82.112.3", true),
            ("0.0.0.0", false),
            ("127.0.0.1", false),
            ("10.1.2.3", false),
            ("172.16.0.1", false),
            ("192.168.1.1", false),
            ("169.254.169.254", false),
            ("100.64.0.1", false),
            ("198.18.0.1", false),
            ("203.0.113.9", false),
            ("240.0.0.1", false),
            ("2606:4700:4700::1111", true),
            ("::1", false),
            ("fd12:3456::1", false),
            ("fe80::1", false),
            ("64:ff9b::a00:1", false),
            ("2002:a00:1::", false),
            ("::ffff:127.0.0.1", false),
            ("::ffff:1.1.1.1", true),
            ("::10.0.0.1", false),
        ];
        for (text, want) in cases {
            let ip = text.parse().unwrap();
            assert_eq!(is_public(ip), want, "{text}");
        }
    }
}
