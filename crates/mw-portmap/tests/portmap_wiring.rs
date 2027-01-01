use mw_portmap::{is_public, Error, Mapping, LEASE_SECONDS};
use std::fmt::Debug;
use std::net::Ipv4Addr;

fn assert_send_sync_static<T: Send + Sync + 'static>() {}
fn assert_debug<T: Debug>() {}

fn external_ip_is_public(mapping: &Mapping) -> Option<bool> {
    mapping.external_ip.map(is_public)
}

fn ip_u32(a: u8, b: u8, c: u8, d: u8) -> u32 {
    u32::from(Ipv4Addr::new(a, b, c, d))
}

fn expected_public(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let carrier_grade = a == 100 && (64..128).contains(&b);
    !(carrier_grade
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast())
}

#[test]
fn lease_seconds_contract_and_renewal_window() {
    assert_eq!(LEASE_SECONDS, 3600);
    let half = LEASE_SECONDS / 2;
    assert_eq!(half, 1800);
    assert!(LEASE_SECONDS.is_multiple_of(2));
    assert_eq!(half + half, LEASE_SECONDS);
}

#[test]
fn error_variants_equality_clone_and_debug() {
    let no_router = Error::NoRouter;
    assert_eq!(no_router, no_router.clone());

    let refused_a = Error::Refused("port occupied".to_owned());
    let refused_b = refused_a.clone();
    let refused_other = Error::Refused("permission denied".to_owned());
    let refused_empty = Error::Refused(String::new());

    assert_eq!(refused_a, refused_b);
    assert_ne!(refused_a, no_router);
    assert_ne!(refused_a, refused_other);
    assert_ne!(refused_a, refused_empty);

    let dbg_no_router = format!("{no_router:?}");
    let dbg_refused = format!("{refused_a:?}");
    assert!(dbg_no_router.contains("NoRouter"), "{dbg_no_router}");
    assert!(dbg_refused.contains("Refused"), "{dbg_refused}");
    assert!(dbg_refused.contains("port occupied"), "{dbg_refused}");
}

#[test]
fn public_api_signatures_and_thread_bounds() {
    assert_send_sync_static::<Error>();
    assert_send_sync_static::<Mapping>();
    assert_debug::<Error>();
    assert_debug::<Mapping>();

    let open_fn: fn(u16, Ipv4Addr) -> Result<Mapping, Error> = mw_portmap::open;
    let renew_fn: fn(&Mapping) -> Result<(), Error> = Mapping::renew;
    let close_fn: fn(Mapping) -> Result<(), Error> = Mapping::close;
    let public_fn: fn(Ipv4Addr) -> bool = is_public;
    let ext_check_fn: fn(&Mapping) -> Option<bool> = external_ip_is_public;

    let _ = (open_fn, renew_fn, close_fn, public_fn, ext_check_fn);
}

#[test]
fn is_public_rejects_carrier_grade_nat_range_boundaries() {
    assert!(is_public(Ipv4Addr::new(100, 63, 255, 255)));
    assert!(!is_public(Ipv4Addr::new(100, 64, 0, 0)));
    assert!(!is_public(Ipv4Addr::new(100, 64, 0, 1)));
    assert!(!is_public(Ipv4Addr::new(100, 96, 12, 34)));
    assert!(!is_public(Ipv4Addr::new(100, 127, 255, 254)));
    assert!(!is_public(Ipv4Addr::new(100, 127, 255, 255)));
    assert!(is_public(Ipv4Addr::new(100, 128, 0, 0)));

    for second in 0..=255u8 {
        let ip = Ipv4Addr::new(100, second, 0, 1);
        let expect = !(64..128).contains(&second);
        assert_eq!(is_public(ip), expect, "unexpected result for {ip}");
    }
}

#[test]
fn is_public_rejects_reserved_range_boundaries() {
    let blocked_ranges = [
        (ip_u32(10, 0, 0, 0), ip_u32(10, 255, 255, 255)),
        (ip_u32(100, 64, 0, 0), ip_u32(100, 127, 255, 255)),
        (ip_u32(127, 0, 0, 0), ip_u32(127, 255, 255, 255)),
        (ip_u32(169, 254, 0, 0), ip_u32(169, 254, 255, 255)),
        (ip_u32(172, 16, 0, 0), ip_u32(172, 31, 255, 255)),
        (ip_u32(192, 168, 0, 0), ip_u32(192, 168, 255, 255)),
    ];

    for (start, end) in blocked_ranges {
        let before = Ipv4Addr::from(start - 1);
        let first = Ipv4Addr::from(start);
        let middle = Ipv4Addr::from(start + (end - start) / 2);
        let last = Ipv4Addr::from(end);
        let after = Ipv4Addr::from(end + 1);

        assert!(is_public(before), "expected public before range: {before}");
        assert!(!is_public(first), "expected blocked range start: {first}");
        assert!(!is_public(middle), "expected blocked range mid: {middle}");
        assert!(!is_public(last), "expected blocked range end: {last}");
        assert!(is_public(after), "expected public after range: {after}");
    }
}

#[test]
fn is_public_rejects_unspecified_and_broadcast_and_accepts_global_examples() {
    assert!(!is_public(Ipv4Addr::UNSPECIFIED));
    assert!(is_public(Ipv4Addr::new(0, 0, 0, 1)));
    assert!(!is_public(Ipv4Addr::BROADCAST));
    assert!(is_public(Ipv4Addr::new(255, 255, 255, 254)));

    for text in [
        "1.1.1.1",
        "8.8.8.8",
        "100.0.0.1",
        "100.255.255.254",
        "192.0.2.1",
        "198.51.100.1",
        "203.0.113.5",
    ] {
        let ip: Ipv4Addr = text.parse().expect("valid IPv4 literal");
        assert!(is_public(ip), "expected public address: {ip}");
    }
}

#[test]
fn is_public_is_deterministic_across_order_and_repeats() {
    let samples: Vec<Ipv4Addr> = [
        (0, 0, 0, 0),
        (10, 1, 2, 3),
        (100, 63, 255, 255),
        (100, 64, 0, 0),
        (100, 127, 255, 255),
        (100, 128, 0, 0),
        (127, 0, 0, 1),
        (169, 254, 10, 20),
        (172, 16, 0, 1),
        (172, 32, 0, 1),
        (192, 168, 1, 1),
        (192, 169, 0, 1),
        (203, 0, 113, 5),
        (255, 255, 255, 255),
    ]
    .into_iter()
    .map(|(a, b, c, d)| Ipv4Addr::new(a, b, c, d))
    .collect();

    let forward: Vec<bool> = samples.iter().copied().map(is_public).collect();
    let expected: Vec<bool> = samples.iter().copied().map(expected_public).collect();
    let mut reverse: Vec<bool> = samples.iter().rev().copied().map(is_public).collect();
    reverse.reverse();

    assert_eq!(forward, expected);
    assert_eq!(reverse, forward);
    for ip in samples {
        assert_eq!(is_public(ip), is_public(ip), "non-deterministic for {ip}");
    }
}
