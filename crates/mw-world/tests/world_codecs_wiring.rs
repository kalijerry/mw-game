//! 三套跨维二进制快照编解码（`MWBC` / `MWCR` / `MWVS`）统一契约测试。

use mw_world::bubble_codec::{
    decode_bubble_snapshot, encode_bubble_snapshot, BubbleColumnRecord, BubbleSnapshot,
    GeyserRecord, RegenRecord, BUBBLE_CODEC_MAGIC,
};
use mw_world::cinder_barter::{FloatwingHatchState, FLOATWING_TOTAL_HATCH_TICKS};
use mw_world::cinder_codec::{
    CinderCodecError, CinderPlayerRecord, CinderTravelSnapshot, CINDER_CODEC_MAGIC,
};
use mw_world::cinder_portal_net::{
    PortalAxis, PortalFrame, PORTAL_MAX_OUTER_HEIGHT, PORTAL_MAX_OUTER_WIDTH,
};
use mw_world::cinder_travel::{LodestoneBinding, RespawnAnchorState, TravelDimension};
use mw_world::coords::{BlockPos, Coord, HORIZONTAL_LIMIT as HL};
use mw_world::void_sanctum_codec::{
    decode_sanctum_state, encode_sanctum_state, SanctumCodecError, SanctumStateSnapshot,
    SANCTUM_CODEC_MAGIC, SANCTUM_GATE_MASK_ALL,
};
use mw_world::{BubbleKind, GeyserMode, GeyserState, RegenProduct, MAX_BUBBLE_COLUMN_HEIGHT};

const fn p(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const MIN: Coord = Coord::MIN;
const MAX: Coord = Coord::MAX;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn resign(mut buf: Vec<u8>) -> Vec<u8> {
    let n = buf.len() - 4;
    let sum = crc32(&buf[..n]).to_le_bytes();
    buf[n..].copy_from_slice(&sum);
    buf
}

fn with_magic(bytes: &[u8], magic: &[u8; 4]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[..4].copy_from_slice(magic);
    resign(out)
}

fn with_trailing(bytes: &[u8], extra: &[u8]) -> Vec<u8> {
    let n = bytes.len() - 4;
    let mut out = Vec::with_capacity(bytes.len() + extra.len());
    out.extend_from_slice(&bytes[..n]);
    out.extend_from_slice(extra);
    out.extend_from_slice(&[0; 4]);
    resign(out)
}

fn bubble_snap(rev: bool) -> BubbleSnapshot {
    let col = |pos, kind, height| BubbleColumnRecord { pos, kind, height };
    let reg = |pos, product, scheduled_ms| RegenRecord {
        pos,
        product,
        scheduled_ms,
    };
    let gey = |pos, mode, water_depth, erupting, lift_height, emits_toxic_gas| GeyserRecord {
        pos,
        state: GeyserState {
            mode,
            water_depth,
            erupting,
            lift_height,
            emits_toxic_gas,
        },
    };
    let mut columns = vec![
        col(p(MIN, MIN, MIN), BubbleKind::Up, 1),
        col(
            p(-HL, -64, HL),
            BubbleKind::Down,
            MAX_BUBBLE_COLUMN_HEIGHT as u8,
        ),
        col(p(MAX, MAX, MAX), BubbleKind::Up, 6),
    ];
    let mut geysers = vec![
        gey(
            p(MIN, -128, MAX),
            GeyserMode::DormantToxic,
            0,
            false,
            0,
            true,
        ),
        gey(p(MAX, MAX, MIN), GeyserMode::Periodic, 4, true, 20, false),
    ];
    let mut regens = vec![
        reg(p(MIN, 0, -1), RegenProduct::Obsidian, 0),
        reg(p(MAX, MIN, MAX), RegenProduct::BrittleIce, u64::MAX),
    ];
    if rev {
        columns.reverse();
        geysers.reverse();
        regens.reverse();
    }
    columns.sort_by_key(|r| r.pos);
    geysers.sort_by_key(|r| r.pos);
    regens.sort_by_key(|r| r.pos);
    BubbleSnapshot {
        columns,
        geysers,
        regens,
    }
}

fn cinder_snap(rev: bool) -> CinderTravelSnapshot {
    let (ow, cr) = (TravelDimension::Overworld, TravelDimension::CinderRift);
    let anchor = |c| RespawnAnchorState::with_charge(c).unwrap();
    let hatch = |t| {
        let mut h = FloatwingHatchState::new();
        h.step(true, t);
        h
    };
    let (mw, mh) = (PORTAL_MAX_OUTER_WIDTH, PORTAL_MAX_OUTER_HEIGHT);
    let pf = |origin, axis, outer_width, outer_height| PortalFrame {
        origin,
        axis,
        outer_width,
        outer_height,
    };
    let portals = [
        (ow, pf(p(MIN, MIN, MIN), PortalAxis::X, 4, 5)),
        (
            cr,
            pf(p(MAX - mw, MAX - mh, MIN + 1), PortalAxis::Z, mw, mh),
        ),
    ];
    let anchors = [
        (ow, p(MIN, MAX, MIN), anchor(1)),
        (
            TravelDimension::Other(u16::MAX),
            p(MAX, MIN, MAX),
            anchor(4),
        ),
    ];
    let floatwings = [
        (ow, p(-HL, -1, -HL), hatch(1_234)),
        (cr, p(HL, 255, HL), hatch(FLOATWING_TOTAL_HATCH_TICKS)),
    ];
    let players = [
        CinderPlayerRecord {
            player_id: 1,
            spawn_anchor: Some((p(MIN, -32, MAX), anchor(2))),
            lodestone: Some(LodestoneBinding::new(cr, p(MAX, MIN, MIN))),
            barter_seed: 0x1020_3040_5060_7080,
            barter_next_roll: 9,
            barter_provoked: true,
        },
        CinderPlayerRecord {
            player_id: u64::MAX,
            spawn_anchor: None,
            lodestone: None,
            barter_seed: 0,
            barter_next_roll: u64::MAX,
            barter_provoked: false,
        },
    ];
    let mut snap = CinderTravelSnapshot::new();
    for i in if rev { [1, 0] } else { [0, 1] } {
        snap.set_portal(portals[i].0, portals[i].1).unwrap();
        snap.set_anchor(anchors[i].0, anchors[i].1, anchors[i].2);
        snap.set_floatwing(floatwings[i].0, floatwings[i].1, floatwings[i].2);
        snap.set_player(players[i]);
    }
    snap
}

fn sanctum_snap(origin: BlockPos, gates: &[usize], ships: &[u64]) -> SanctumStateSnapshot {
    let mut s = SanctumStateSnapshot::new(origin);
    (s.first_clear_done, s.first_clear_run_id) = (true, Some(u64::MAX));
    (s.total_clears, s.resummon_count) = (42, 7);
    for &g in gates {
        s.unlock_gate(g);
    }
    for &id in ships {
        s.record_ship_looted(id).unwrap();
    }
    s
}

fn encoded_trio() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let b = encode_bubble_snapshot(&bubble_snap(false)).unwrap();
    let c = cinder_snap(false).encode();
    let s = encode_sanctum_state(&sanctum_snap(p(-HL, MIN, HL), &[0, 5, 19], &[3, 9, 42])).unwrap();
    (b, c, s)
}

#[test]
fn cross_magic_confusion_rejected_by_all_codecs() {
    let (b, c, s) = encoded_trio();
    assert_eq!(&b[..4], BUBBLE_CODEC_MAGIC);
    assert_eq!(&c[..4], &CINDER_CODEC_MAGIC);
    assert_eq!(&s[..4], SANCTUM_CODEC_MAGIC);
    let cm = &CINDER_CODEC_MAGIC;
    for raw in [c.as_slice(), s.as_slice()] {
        assert!(decode_bubble_snapshot(raw).is_err());
    }
    for raw in [b.as_slice(), s.as_slice()] {
        assert_eq!(
            CinderTravelSnapshot::decode(raw),
            Err(CinderCodecError::BadMagic)
        );
    }
    for raw in [b.as_slice(), c.as_slice()] {
        assert_eq!(decode_sanctum_state(raw), Err(SanctumCodecError::BadMagic));
    }
    for m in [cm, SANCTUM_CODEC_MAGIC] {
        assert!(decode_bubble_snapshot(&with_magic(&b, m)).is_err());
    }
    for m in [BUBBLE_CODEC_MAGIC, SANCTUM_CODEC_MAGIC] {
        assert_eq!(
            CinderTravelSnapshot::decode(&with_magic(&c, m)),
            Err(CinderCodecError::BadMagic)
        );
    }
    for m in [BUBBLE_CODEC_MAGIC, cm] {
        assert_eq!(
            decode_sanctum_state(&with_magic(&s, m)),
            Err(SanctumCodecError::BadMagic)
        );
    }
}

#[test]
fn byte_by_byte_truncation_and_trailing_bytes_rejected() {
    let (b, c, s) = encoded_trio();
    for len in 0..b.len() {
        assert!(decode_bubble_snapshot(&b[..len]).is_err());
    }
    for len in 0..c.len() {
        assert!(CinderTravelSnapshot::decode(&c[..len]).is_err());
    }
    for len in 0..s.len() {
        assert!(decode_sanctum_state(&s[..len]).is_err());
    }
    for extra in [&[0u8][..], &[0xaa, 0x55, 0x01, 0x02][..]] {
        let mut bx = b.clone();
        bx.extend_from_slice(extra);
        let mut cx = c.clone();
        cx.extend_from_slice(extra);
        let mut sx = s.clone();
        sx.extend_from_slice(extra);
        assert!(decode_bubble_snapshot(&bx).is_err());
        assert!(CinderTravelSnapshot::decode(&cx).is_err());
        assert!(decode_sanctum_state(&sx).is_err());
        assert!(decode_bubble_snapshot(&with_trailing(&b, extra)).is_err());
        assert_eq!(
            CinderTravelSnapshot::decode(&with_trailing(&c, extra)),
            Err(CinderCodecError::TrailingBytes)
        );
        assert_eq!(
            decode_sanctum_state(&with_trailing(&s, extra)),
            Err(SanctumCodecError::TrailingBytes(extra.len()))
        );
    }
}

#[test]
fn extreme_64bit_and_negative_coord_roundtrip_and_determinism() {
    let ba = encode_bubble_snapshot(&bubble_snap(false)).unwrap();
    assert_eq!(ba, encode_bubble_snapshot(&bubble_snap(true)).unwrap());
    assert_eq!(decode_bubble_snapshot(&ba).unwrap(), bubble_snap(false));

    let ca = cinder_snap(false).encode();
    assert_eq!(ca, cinder_snap(true).encode());
    assert_eq!(
        CinderTravelSnapshot::decode(&ca).unwrap(),
        cinder_snap(false)
    );

    let origin = p(-HL, MIN, HL);
    let sa_obj = sanctum_snap(origin, &[0, 3, 19], &[2, 10, 99, u64::MAX]);
    let sa = encode_sanctum_state(&sa_obj).unwrap();
    let sb =
        encode_sanctum_state(&sanctum_snap(origin, &[19, 3, 0], &[u64::MAX, 10, 99, 2])).unwrap();
    assert_eq!(sa, sb);
    let decoded = decode_sanctum_state(&sa).unwrap();
    assert_eq!((&decoded, decoded.gate_origin), (&sa_obj, origin));

    let mut full = sanctum_snap(p(HL, MAX, -HL), &(0..20).collect::<Vec<_>>(), &[7]);
    full.unlocked_gate_mask = SANCTUM_GATE_MASK_ALL;
    assert_eq!(
        decode_sanctum_state(&encode_sanctum_state(&full).unwrap()).unwrap(),
        full
    );
}
