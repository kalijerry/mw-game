//! 炽隙维度跨维状态快照 `MWCR` v1 二进制编解码集成测试。

use mw_world::cinder_barter::{FloatwingHatchState, FLOATWING_TOTAL_HATCH_TICKS};
use mw_world::cinder_codec::{
    CinderCodecError, CinderPlayerRecord, CinderTravelSnapshot, CINDER_CODEC_MAGIC,
    CINDER_CODEC_VERSION,
};
use mw_world::cinder_portal_net::{
    PortalAxis, PortalFrame, PORTAL_MAX_OUTER_HEIGHT, PORTAL_MAX_OUTER_WIDTH,
};
use mw_world::cinder_travel::{LodestoneBinding, RespawnAnchorState, TravelDimension};
use mw_world::coords::{BlockPos, Coord};

const fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const fn frame(origin: BlockPos, axis: PortalAxis, w: Coord, h: Coord) -> PortalFrame {
    PortalFrame {
        origin,
        axis,
        outer_width: w,
        outer_height: h,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn resign(mut buf: Vec<u8>) -> Vec<u8> {
    let len = buf.len();
    let crc = crc32(&buf[..len - 4]).to_le_bytes();
    buf[len - 4..].copy_from_slice(&crc);
    buf
}

fn sample_snapshot() -> CinderTravelSnapshot {
    let mut snap = CinderTravelSnapshot::new();
    let p_ow = frame(pos(-2, 63, 0), PortalAxis::X, 4, 5);
    let p_cr = frame(
        pos(Coord::MAX - 30, 70, Coord::MIN + 1),
        PortalAxis::Z,
        PORTAL_MAX_OUTER_WIDTH,
        PORTAL_MAX_OUTER_HEIGHT,
    );
    snap.set_portal(TravelDimension::Overworld, p_ow).unwrap();
    snap.set_portal(TravelDimension::CinderRift, p_cr).unwrap();

    snap.set_anchor(
        TravelDimension::CinderRift,
        pos(12, 80, -34),
        RespawnAnchorState::with_charge(3).unwrap(),
    );
    snap.set_anchor(
        TravelDimension::Other(7),
        pos(-1_000_000_000_000, 12, 99),
        RespawnAnchorState::with_charge(0).unwrap(),
    );

    let mut hatch_mid = FloatwingHatchState::new();
    hatch_mid.step(true, 4_500);
    let mut hatch_done = FloatwingHatchState::new();
    hatch_done.step(true, FLOATWING_TOTAL_HATCH_TICKS);
    snap.set_floatwing(TravelDimension::Overworld, pos(5, 64, 5), hatch_mid);
    snap.set_floatwing(TravelDimension::CinderRift, pos(-8, 40, 22), hatch_done);

    snap.set_player(CinderPlayerRecord {
        player_id: 101,
        spawn_anchor: Some((
            pos(12, 80, -34),
            RespawnAnchorState::with_charge(4).unwrap(),
        )),
        lodestone: Some(LodestoneBinding::new(
            TravelDimension::CinderRift,
            pos(Coord::MAX - 10, 65, Coord::MIN + 10),
        )),
        barter_seed: 0xC1D3_0001,
        barter_next_roll: 17,
        barter_provoked: true,
    });
    snap.set_player(CinderPlayerRecord {
        player_id: 42,
        spawn_anchor: None,
        lodestone: None,
        barter_seed: 9,
        barter_next_roll: 0,
        barter_provoked: false,
    });
    snap
}

#[test]
fn empty_snapshot_roundtrip_and_header() {
    let empty = CinderTravelSnapshot::new();
    let bytes = empty.encode();
    assert_eq!(&bytes[..4], &CINDER_CODEC_MAGIC);
    assert_eq!(
        u16::from_le_bytes([bytes[4], bytes[5]]),
        CINDER_CODEC_VERSION
    );
    let decoded = CinderTravelSnapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, empty);
    assert_eq!(decoded.portal_count(), 0);
    assert_eq!(decoded.anchor_count(), 0);
    assert_eq!(decoded.floatwing_count(), 0);
    assert_eq!(decoded.player_count(), 0);
}

#[test]
fn full_snapshot_roundtrip_and_extreme_coords() {
    let snap = sample_snapshot();
    let bytes = snap.encode();
    let decoded = CinderTravelSnapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, snap);

    let p = decoded.get_player(101).unwrap();
    assert_eq!(p.barter_seed, 0xC1D3_0001);
    assert_eq!(p.barter_next_roll, 17);
    assert!(p.barter_provoked);
    assert_eq!(
        p.lodestone.unwrap().target,
        pos(Coord::MAX - 10, 65, Coord::MIN + 10)
    );
}

#[test]
fn encoding_is_insertion_order_independent() {
    let a = sample_snapshot();
    let mut b = CinderTravelSnapshot::new();
    let p_cr = frame(
        pos(Coord::MAX - 30, 70, Coord::MIN + 1),
        PortalAxis::Z,
        PORTAL_MAX_OUTER_WIDTH,
        PORTAL_MAX_OUTER_HEIGHT,
    );
    let p_ow = frame(pos(-2, 63, 0), PortalAxis::X, 4, 5);
    b.set_portal(TravelDimension::CinderRift, p_cr).unwrap();
    b.set_portal(TravelDimension::Overworld, p_ow).unwrap();

    b.set_anchor(
        TravelDimension::Other(7),
        pos(-1_000_000_000_000, 12, 99),
        RespawnAnchorState::with_charge(0).unwrap(),
    );
    b.set_anchor(
        TravelDimension::CinderRift,
        pos(12, 80, -34),
        RespawnAnchorState::with_charge(3).unwrap(),
    );

    let mut hatch_done = FloatwingHatchState::new();
    hatch_done.step(true, FLOATWING_TOTAL_HATCH_TICKS);
    let mut hatch_mid = FloatwingHatchState::new();
    hatch_mid.step(true, 4_500);
    b.set_floatwing(TravelDimension::CinderRift, pos(-8, 40, 22), hatch_done);
    b.set_floatwing(TravelDimension::Overworld, pos(5, 64, 5), hatch_mid);

    b.set_player(CinderPlayerRecord {
        player_id: 42,
        spawn_anchor: None,
        lodestone: None,
        barter_seed: 9,
        barter_next_roll: 0,
        barter_provoked: false,
    });
    b.set_player(CinderPlayerRecord {
        player_id: 101,
        spawn_anchor: Some((
            pos(12, 80, -34),
            RespawnAnchorState::with_charge(4).unwrap(),
        )),
        lodestone: Some(LodestoneBinding::new(
            TravelDimension::CinderRift,
            pos(Coord::MAX - 10, 65, Coord::MIN + 10),
        )),
        barter_seed: 0xC1D3_0001,
        barter_next_roll: 17,
        barter_provoked: true,
    });

    assert_eq!(a.encode(), b.encode());
}

#[test]
fn rejects_corrupt_header_checksum_and_trailing_bytes() {
    let bytes = sample_snapshot().encode();
    assert_eq!(
        CinderTravelSnapshot::decode(&bytes[..4]),
        Err(CinderCodecError::Truncated)
    );

    let mut bad_magic = bytes.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(
        CinderTravelSnapshot::decode(&bad_magic),
        Err(CinderCodecError::BadMagic)
    );

    let mut bad_ver = bytes.clone();
    bad_ver[4] = 99;
    assert_eq!(
        CinderTravelSnapshot::decode(&bad_ver),
        Err(CinderCodecError::UnsupportedVersion(99))
    );

    let mut bad_crc = bytes.clone();
    bad_crc[10] ^= 0x01;
    assert_eq!(
        CinderTravelSnapshot::decode(&bad_crc),
        Err(CinderCodecError::ChecksumMismatch)
    );

    let mut extra = bytes[..bytes.len() - 4].to_vec();
    extra.push(0xaa);
    extra.extend_from_slice(&[0; 4]);
    let extra = resign(extra);
    assert_eq!(
        CinderTravelSnapshot::decode(&extra),
        Err(CinderCodecError::TrailingBytes)
    );
}

#[test]
fn rejects_invalid_domain_values() {
    let mut snap = CinderTravelSnapshot::new();
    let bad_frame = frame(pos(0, 0, 0), PortalAxis::X, 3, 5);
    assert_eq!(
        snap.set_portal(TravelDimension::Overworld, bad_frame),
        Err(CinderCodecError::InvalidPortalSize(3, 5))
    );

    // 构造一个包含非法重生锚电量 (5) 的载荷
    let mut buf = Vec::new();
    buf.extend_from_slice(&CINDER_CODEC_MAGIC);
    buf.extend_from_slice(&CINDER_CODEC_VERSION.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // portals
    buf.extend_from_slice(&1u32.to_le_bytes()); // anchors
    buf.push(1); // CinderRift
    buf.extend_from_slice(&[0, 0, 0]); // pos(0, 0, 0)
    buf.push(5); // invalid charge
    buf.extend_from_slice(&0u32.to_le_bytes()); // floatwings
    buf.extend_from_slice(&0u32.to_le_bytes()); // players
    buf.extend_from_slice(&[0; 4]);
    assert_eq!(
        CinderTravelSnapshot::decode(&resign(buf)),
        Err(CinderCodecError::InvalidAnchorCharge(5))
    );
}
