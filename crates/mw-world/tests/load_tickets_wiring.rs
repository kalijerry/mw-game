//! 加载票据接线集成测试：驻留半径、多玩家叠加、过期回收、非法载荷拒收、步长确定性与远坐标 `Coord`。

use mw_coord::Coord;
use mw_world::{
    ChunkPos, LoadTickets, TicketBudget, TicketError, TicketSource, DEFAULT_SPAWN_LOAD_RADIUS,
    LOAD_TICKETS_VERSION, MAX_TICKET_RADIUS,
};
use TicketSource::{Command, Internal, Spawn};

const fn p(x: Coord, y: Coord, z: Coord) -> ChunkPos {
    ChunkPos::new(x, y, z)
}

fn add(
    t: &mut LoadTickets,
    src: TicketSource,
    o: u64,
    c: ChunkPos,
    r: (u8, u8),
    e: Option<u64>,
    n: u64,
) -> Result<mw_world::LoadTicket, TicketError> {
    t.add(src, o, c, r.0, r.1, e, n)
}

fn raw_t(id: u64, source: u8, center: ChunkPos, rh: u8, tag: u8) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&id.to_le_bytes());
    out.push(source);
    out.extend_from_slice(&7u64.to_le_bytes());
    mw_coord::put3(&mut out, [center.x, center.y, center.z]);
    out.extend_from_slice(&[rh, 0, tag]);
    if tag == 1 {
        out.extend_from_slice(&0u64.to_le_bytes());
    }
    out
}

fn raw_stream(version: u32, next_id: u64, entries: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"MWT1");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&next_id.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for e in entries {
        out.extend_from_slice(e);
    }
    out
}

#[test]
fn multi_player_overlap_spawn_replace_and_expiry_reclaim() {
    let (mut t, base, shared) = (LoadTickets::default(), p(10, 0, -10), p(2, 0, 0));
    let rev0 = t.rev();
    assert!(t.expire(100).is_empty() && t.rev() == rev0);

    let s1 = t.set_spawn(base, DEFAULT_SPAWN_LOAD_RADIUS, 0).unwrap();
    assert_eq!(t.world_chunk_count(), 9);
    assert!(t.rev() > rev0);

    // 替换出生区票时旧票失效，半径 0 关闭出生区强制加载。
    let s2 = t.set_spawn(p(100, 0, 100), 1, 0).unwrap();
    assert!(s1.is_some() && s2.is_some() && s1 != s2);
    assert!(!t.is_forced(base) && t.is_forced(p(100, 0, 100)));
    assert_eq!(t.set_spawn(base, 0, 0).unwrap(), None);
    assert_eq!(t.world_chunk_count(), 0);

    // 两名玩家在共享区块叠加，单方过期/移除不释放共享块。
    let p1 = add(&mut t, Command, 11, p(1, 0, 0), (1, 0), Some(500), 0).unwrap();
    let p2 = add(&mut t, Internal, 22, p(3, 0, 0), (1, 0), Some(1_000), 0).unwrap();
    assert_eq!((t.player_chunk_count(11), t.player_chunk_count(22)), (9, 9));
    assert_eq!(t.world_chunk_count(), 15);
    let ids: Vec<u64> = t.tickets_covering(shared).iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![p1.id, p2.id]);
    assert_eq!(t.get(p1.id), Some(p1));
    assert!(t.remove_at(p1.center, Some(22)).is_empty());

    // 500ms 仅玩家 1 到期，共享块仍由玩家 2 驻留。
    assert_eq!(t.expire(500), vec![p1]);
    assert!(!t.is_forced(p(0, 0, 0)) && t.is_forced(shared));
    assert_eq!(t.world_chunk_count(), 9);

    // 续期为永久票后推进到 u64::MAX 也不会回收，随后按中心移除。
    let perm = t.renew(p2.id, None).unwrap();
    assert_eq!(perm.expires_at_ms, None);
    assert!(t.expire(u64::MAX).is_empty() && t.is_forced(shared));
    assert_eq!(t.remove_at(p2.center, None), vec![perm]);
    assert_eq!(t.world_chunk_count(), 0);
    assert_eq!(t.remove(p2.id), None);
    assert_eq!(t.renew(p2.id, Some(10)), Err(TicketError::NotFound(p2.id)));
}

#[test]
fn add_expires_before_budget_check_and_rejects_atomically() {
    let mut t = LoadTickets::new(TicketBudget {
        world_limit: 9,
        player_limit: 9,
    });
    add(&mut t, Command, 5, p(0, 0, 0), (1, 0), Some(200), 0).unwrap();

    // 未到期时新增不重叠区域被拒，原状态不变。
    let snap = t.clone();
    let err = add(&mut t, Command, 5, p(10, 0, 0), (1, 0), None, 199).unwrap_err();
    let exp_p = TicketError::PlayerLimitExceeded {
        owner: 5,
        next: 18,
        limit: 9,
    };
    assert_eq!((err, &t), (exp_p, &snap));

    // 到期时刻 200ms 时先回收旧票再校验，新票得以成功写入。
    let added = add(&mut t, Command, 5, p(10, 0, 0), (1, 0), None, 200).unwrap();
    assert!(!t.is_forced(p(0, 0, 0)) && t.is_forced(added.center));
    assert_eq!(t.world_chunk_count(), 9);

    // 收紧预算不删既有票据，但会阻止超额新增。
    t.set_budget(TicketBudget {
        world_limit: 1,
        player_limit: 1,
    });
    assert_eq!(t.world_chunk_count(), 9);
    let before = t.clone();
    let werr = add(&mut t, Command, 9, p(50, 0, 0), (0, 0), None, 200).unwrap_err();
    let exp_w = TicketError::WorldLimitExceeded { next: 10, limit: 1 };
    assert_eq!((werr, &t), (exp_w, &before));
}

#[test]
fn invalid_radius_overflow_and_corrupt_codec_payloads_rejected() {
    let (mut t, mr, v) = (
        LoadTickets::default(),
        MAX_TICKET_RADIUS + 1,
        LOAD_TICKETS_VERSION,
    );
    let snap = t.clone();
    let bounds = [
        (p(0, 0, 0), mr, 0),
        (p(0, 0, 0), 0, mr),
        (p(Coord::MAX, 0, 0), 1, 0),
        (p(0, Coord::MIN, 0), 0, 1),
        (p(0, 0, Coord::MAX - 1), 2, 0),
    ];
    for (c, rh, rv) in bounds {
        let exp = Err(TicketError::RadiusOutOfRange {
            radius_h: rh,
            radius_v: rv,
        });
        assert_eq!(add(&mut t, Command, 1, c, (rh, rv), None, 0), exp);
    }
    assert_eq!(t, snap);

    add(&mut t, Spawn, 0, p(-4, 2, 9), (1, 0), None, 0).unwrap();
    add(&mut t, Internal, 3, p(8, -1, 3), (0, 1), Some(900), 0).unwrap();
    let valid = t.encode();
    for len in 0..valid.len() {
        assert!(matches!(
            LoadTickets::decode(&valid[..len]),
            Err(TicketError::Corrupt(_))
        ));
    }
    let (mut trailing, mut bad_magic) = (valid.clone(), valid);
    trailing.push(0x42);
    bad_magic[3] = b'0';
    for bytes in [trailing, bad_magic] {
        assert!(matches!(
            LoadTickets::decode(&bytes),
            Err(TicketError::Corrupt(_))
        ));
    }

    let z = p(0, 0, 0);
    let corrupt_cases = [
        raw_stream(v + 1, 1, &[]),
        raw_stream(v, 2, &[raw_t(0, 1, z, 0, 0)]),
        raw_stream(v, 5, &[raw_t(3, 1, z, 0, 0), raw_t(3, 1, z, 0, 0)]),
        raw_stream(v, 2, &[raw_t(1, 9, z, 0, 0)]),
        raw_stream(v, 2, &[raw_t(1, 1, z, 0, 2)]),
    ];
    for bytes in corrupt_cases {
        assert!(matches!(
            LoadTickets::decode(&bytes),
            Err(TicketError::Corrupt(_))
        ));
    }
    let bad_r = raw_stream(v, 2, &[raw_t(1, 1, z, mr, 0)]);
    let exp_r = Err(TicketError::RadiusOutOfRange {
        radius_h: mr,
        radius_v: 0,
    });
    assert_eq!(LoadTickets::decode(&bad_r), exp_r);
    let ovf = raw_stream(v, 2, &[raw_t(1, 1, p(Coord::MIN, 0, 0), 1, 0)]);
    let exp_o = Err(TicketError::RadiusOutOfRange {
        radius_h: 1,
        radius_v: 0,
    });
    assert_eq!(LoadTickets::decode(&ovf), exp_o);
}

#[test]
fn step_size_independent_determinism_and_codec_stability() {
    let run = |steps: &[u64]| {
        let mut t = LoadTickets::default();
        t.set_spawn(p(0, 0, 0), 0, 0).unwrap();
        add(&mut t, Internal, 1, p(5, 0, 5), (1, 0), Some(1_000), 0).unwrap();
        add(&mut t, Command, 2, p(6, 0, 5), (0, 1), Some(2_500), 0).unwrap();
        add(&mut t, Internal, 3, p(-5, 0, -5), (0, 0), Some(5_000), 0).unwrap();
        let mut now = 0u64;
        for &dt in steps {
            now = now.saturating_add(dt);
            let _ = t.expire(now);
        }
        (now, t.list(), t.forced_chunks().clone(), t.encode())
    };
    let primes = [37u64, 113, 251, 97, 502, 500, 1_000, 1_500, 1_000];
    let uniform = vec![50u64; 100];
    let res_jump = run(&[5_000u64]);
    assert_eq!(run(&primes), run(&uniform));
    assert_eq!(run(&uniform), res_jump);
    let decoded = LoadTickets::decode_with_budget(&res_jump.3, TicketBudget::default()).unwrap();
    assert_eq!(decoded.encode(), res_jump.3);
}

#[test]
fn far_64bit_coord_overlap_expiry_and_codec_roundtrip() {
    let (fa, fb): (Coord, Coord) = (1_000_000_000_000, -1_000_000_000_000);
    let edge = p(Coord::MAX - 1, Coord::MIN + 1, Coord::MAX - 1);
    let mut t = LoadTickets::default();
    let t1 = add(&mut t, Command, 1, p(fa, 0, fb), (1, 0), Some(500), 0).unwrap();
    let t2 = add(&mut t, Internal, 2, p(fa + 1, 0, fb), (1, 0), None, 0).unwrap();
    let t3 = add(&mut t, Command, 3, edge, (1, 1), None, 0).unwrap();
    assert_eq!((t.player_chunk_count(1), t.player_chunk_count(2)), (9, 9));
    assert_eq!(t.world_chunk_count(), 9 + 9 - 6 + 27);
    assert!(t.is_forced(p(fa + 1, 0, fb + 1)));
    assert!(t.is_forced(p(Coord::MAX, Coord::MIN, Coord::MAX)));

    let encoded = t.encode();
    let mut restored = LoadTickets::decode(&encoded).unwrap();
    assert_eq!((restored.encode(), restored.list()), (encoded, t.list()));
    assert_eq!(restored.forced_chunks(), t.forced_chunks());
    assert_eq!(restored.expire(500), vec![t1]);
    assert!(!restored.is_forced(p(fa - 1, 0, fb)));
    assert!(restored.is_forced(t2.center) && restored.is_forced(t3.center));
}
