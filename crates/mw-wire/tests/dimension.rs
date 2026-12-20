//! 维度作用域的线格式、比较规则和“维度已变”帧。
use mw_wire::{
    open, open_dim_changed, seal, seal_dim_changed, DimScope, Kind, ScopeCheck, WireDim, WireError,
    FIRST_EPOCH, WIRE_VERSION,
};

fn scope(dim: &str, epoch: u64) -> DimScope {
    DimScope::new(WireDim::parse(dim).unwrap(), epoch)
}

#[test]
fn scope_round_trips_with_fixed_bytes() {
    let main = DimScope::initial();
    let mut expected = vec![14];
    expected.extend(b"base:overworld");
    expected.extend(1u64.to_le_bytes());
    assert_eq!(main.encode(), expected);
    assert_eq!(DimScope::decode(&expected).unwrap(), main);
    let far = scope("mod_x:far_side", u64::MAX);
    assert_eq!(DimScope::decode(&far.encode()).unwrap(), far);
    let mut stream: &[u8] = &[far.encode(), main.encode()].concat();
    assert_eq!(DimScope::decode_from(&mut stream).unwrap(), far);
    assert_eq!(DimScope::decode_from(&mut stream).unwrap(), main);
    assert!(stream.is_empty());
}

#[test]
fn malformed_scopes_are_rejected() {
    for bad in [
        "", "base", "base:", ":x", "Base:x", "a:b:c", "a:b-c", "a b:c",
    ] {
        assert!(WireDim::parse(bad).is_err(), "{bad}");
    }
    assert!(WireDim::parse(&format!("a:{}", "b".repeat(70))).is_err());
    let good = DimScope::initial().encode();
    assert_eq!(
        DimScope::decode(&good[..good.len() - 1]),
        Err(WireError::Truncated)
    );
    assert_eq!(DimScope::decode(&[]), Err(WireError::Truncated));
    assert!(DimScope::decode(&[good.clone(), vec![0]].concat()).is_err());
    let mut zero = good.clone();
    let n = zero.len();
    zero[n - 8..].fill(0);
    assert!(DimScope::decode(&zero).is_err(), "epoch 0 is never valid");
    let mut long = good.clone();
    long[0] = 200;
    assert!(DimScope::decode(&long).is_err());
    let mut bad_name = good;
    bad_name[1] = b'B';
    assert!(DimScope::decode(&bad_name).is_err());
}

#[test]
fn epochs_order_and_dimensions_must_agree() {
    let now = scope("base:overworld", 5);
    assert_eq!(now.check(&scope("base:overworld", 5)), ScopeCheck::Current);
    assert_eq!(now.check(&scope("base:overworld", 4)), ScopeCheck::Late);
    assert_eq!(now.check(&scope("mod_x:far", 4)), ScopeCheck::Late);
    assert_eq!(now.check(&scope("base:overworld", 6)), ScopeCheck::Ahead);
    assert_eq!(now.check(&scope("mod_x:far", 5)), ScopeCheck::Invalid);
    assert_eq!(now.check(&scope("base:overworld", 0)), ScopeCheck::Invalid);
    let next = now.advance(WireDim::parse("mod_x:far").unwrap()).unwrap();
    assert_eq!(next.epoch, 6);
    assert_eq!(next.check(&now), ScopeCheck::Late);
    assert!(scope("base:overworld", u64::MAX)
        .advance(WireDim::main())
        .is_none());
    assert_eq!(FIRST_EPOCH, DimScope::initial().epoch);
}

#[test]
fn dimension_changed_frame_uses_a_new_tag() {
    let to = scope("mod_x:far", 9);
    let frame = seal_dim_changed(&to);
    let (version, kind, payload) = open(&frame).unwrap();
    assert_eq!(
        (version, kind, payload),
        (WIRE_VERSION, Kind::DimChanged, &to.encode()[..])
    );
    assert_eq!(frame[4], 13, "既有标签不变，新消息只分配新标签");
    assert_eq!(open_dim_changed(&frame).unwrap(), to);
    let other = seal(WIRE_VERSION, Kind::Request, &to.encode());
    assert!(open_dim_changed(&other).is_err());
    let trailing = seal(
        WIRE_VERSION,
        Kind::DimChanged,
        &[to.encode(), vec![0]].concat(),
    );
    assert!(open_dim_changed(&trailing).is_err());
}
