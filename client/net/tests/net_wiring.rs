//! `mw-net` 纯 CPU 公开 API 接线集成测试：配置脱敏、区块源队列、诊断边界与编码回环、高坐标与值语义。

use mw_net::optrace::chunks::{decode, encode, ChunkCapture, ChunkStage};
use mw_net::{
    ActorSnapshot, ChainCraftCmd, ChunkDiag, ChunkStats, CommandFailure, Correction, InspectFeed,
    InspectView, Mode, PackRequirements, PlayerId, PlayerInfo, PredictionId, RemoteChunkSource,
    RemoteConfig, RequiredPack, SceneBobber, SemVer, SessionCmd, SessionState, Transport, Trust,
    ENGINE_VERSION, MAX_ACTOR_CHUNKS, MAX_MOVE_QTY,
};
use mw_world::{Chunk, ChunkPos, ChunkSource, Coord};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::num::NonZeroU64;

const HI_X: Coord = 1_i64 << 40;
const HI_Y: Coord = -(1_i64 << 35);
const HI_Z: Coord = -(1_i64 << 45);
const HALF_MAX: Coord = i64::MAX / 2;
const HALF_MIN: Coord = i64::MIN / 2;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn public_handles_are_send_and_sync() {
    assert_send_sync::<ChunkDiag>();
    assert_send_sync::<InspectFeed>();
    assert_send_sync::<InspectView>();
    assert_send_sync::<RemoteChunkSource>();
    assert_send_sync::<SessionState>();
    assert_send_sync::<ActorSnapshot>();
    assert_send_sync::<ChunkStats>();
    assert_send_sync::<SessionCmd>();
    assert_send_sync::<Correction>();
}

#[test]
fn remote_config_debug_redacts_ticket_and_preserves_pack_order() {
    let addr: SocketAddr = "127.0.0.1:25565".parse().expect("valid loopback addr");
    let packs = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![
            RequiredPack::new("alpha_core", SemVer::new(1, 0, 0)),
            RequiredPack::new("beta_tools", SemVer::new(2, 1, 0)),
        ],
    );
    let cfg = RemoteConfig {
        addr,
        trust: Trust::Pinned("cafebabe".to_owned()),
        ticket: [0xA7; 32],
        mode: Mode::Quic,
        expected_packs: packs.clone(),
        appearance_pack: Some("look_v1".to_owned()),
    };

    let dbg = format!("{cfg:?}");
    for needle in ["[REDACTED]", "alpha_core", "beta_tools", "look_v1", "Quic"] {
        assert!(dbg.contains(needle), "missing {needle} in {dbg}");
    }
    for secret in ["167", "a7", "A7"] {
        assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
    }

    let cloned = cfg.clone();
    assert_eq!(cloned.addr, cfg.addr);
    assert_eq!(cloned.ticket, [0xA7; 32]);
    assert_eq!(cloned.expected_packs.ordered_ids(), packs.ordered_ids());
    assert_eq!(cloned.appearance_pack, cfg.appearance_pack);
}

#[test]
fn remote_chunk_source_deferred_fifo_and_high_coords() {
    let (source, mut rx) = RemoteChunkSource::pair();
    assert!(source.deferred());
    let positions = [
        ChunkPos::new(HI_X, HI_Y, HI_Z),
        ChunkPos::new(HALF_MAX, 0, HALF_MIN),
        ChunkPos::new(-1, -2, -3),
    ];

    for (idx, &pos) in positions.iter().enumerate() {
        assert_eq!(source.water_tones(pos), None);
        if idx.is_multiple_of(2) {
            assert!(source.try_generate(pos).is_none());
        } else {
            assert_eq!(source.generate(pos), Chunk::default());
        }
    }
    for expected in positions {
        assert_eq!(rx.try_recv().ok(), Some(expected));
    }
    assert!(rx.try_recv().is_err());

    drop(rx);
    assert!(source.try_generate(positions[0]).is_none());
    assert_eq!(source.generate(positions[1]), Chunk::default());
}

#[test]
fn chunk_diag_radii_packing_boundaries_and_high_coord_center() {
    let diag = ChunkDiag::new();
    assert!(!diag.is_enabled());
    assert_eq!(diag.radii(), (8, 2));
    assert_eq!(diag.center(), ChunkPos::new(0, 0, 0));

    let cases = [
        (0, 0),
        (u32::MAX, 0),
        (0, u32::MAX),
        (u32::MAX, u32::MAX),
        (12_345, 67_890),
    ];
    for &(rh, rv) in &cases {
        diag.set_radii(rh, rv);
        assert_eq!(diag.radii(), (rh, rv));
    }

    let center = ChunkPos::new(HI_X, HI_Y, HI_Z);
    diag.set_center(center);
    assert_eq!(diag.center(), center);
    let current = diag.snapshot_current();
    assert_eq!(current.center, [HI_X, HI_Y, HI_Z]);
    assert_eq!(current.layer_y, HI_Y);
    assert_eq!((current.radius_h, current.radius_v), (12_345, 67_890));

    let custom = diag.snapshot(ChunkPos::new(HALF_MAX, 7, HALF_MIN), 3, 1);
    assert_eq!(custom.center, [HALF_MAX, 7, HALF_MIN]);
    assert_eq!(
        (custom.layer_y, custom.radius_h, custom.radius_v),
        (7, 3, 1)
    );
    assert_eq!(diag.center(), center);
    assert_eq!(diag.radii(), (12_345, 67_890));
}

#[test]
fn chunk_diag_disable_clears_state_and_empty_batches_are_noops() {
    let diag = ChunkDiag::new();
    for on in [false, true] {
        diag.set_enabled(on);
        diag.mark_batch(&[], ChunkStage::Requested);
        diag.remove_batch(&[]);
        diag.apply_updates(&[]);
    }
    assert!(diag.snapshot_current().chunks.is_empty());

    diag.mark(ChunkPos::new(HI_X, 0, HI_Z), ChunkStage::Requested);
    diag.mark_failed(ChunkPos::new(HALF_MAX, 1, HALF_MIN), "io_err");
    assert_eq!(diag.snapshot_current().chunks.len(), 2);

    diag.set_enabled(false);
    assert!(!diag.is_enabled());
    assert!(diag.snapshot_current().chunks.is_empty());
    assert!(diag.problem_snapshot(0).chunks.is_empty());
    diag.set_enabled(true);
    assert!(diag.snapshot_current().chunks.is_empty());
}

#[test]
fn chunk_diag_apply_updates_remove_batch_and_problem_threshold() {
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    let [a, b, c, d] = [0, 1, 2, 3].map(|dx| ChunkPos::new(HI_X + dx, 0, HI_Z));
    diag.mark_failed(a, "corrupt_payload");
    diag.mark(b, ChunkStage::WaitMesh);
    diag.mark(c, ChunkStage::Received);
    diag.mark(d, ChunkStage::WaitUpload);

    diag.apply_updates(&[
        (a, Some(ChunkStage::Requested)),
        (c, Some(ChunkStage::Shown)),
        (d, None),
    ]);

    let snap = diag.snapshot_current();
    let stage = |cap: &ChunkCapture, p: ChunkPos| cap.record_at([p.x, p.y, p.z]).stage;
    assert_eq!(stage(&snap, a), ChunkStage::Failed);
    assert_eq!(snap.record_at([a.x, a.y, a.z]).reason, "corrupt_payload");
    assert_eq!(stage(&snap, b), ChunkStage::WaitMesh);
    assert_eq!(stage(&snap, c), ChunkStage::Shown);
    assert_eq!(stage(&snap, d), ChunkStage::Unrequested);

    let probs = diag.problem_snapshot(u64::MAX);
    assert_eq!(probs.chunks.len(), 1);
    assert_eq!(probs.chunks[0].pos, [a.x, a.y, a.z]);
    assert_eq!(probs.chunks[0].stage, ChunkStage::Failed);

    diag.mark(a, ChunkStage::Received);
    assert!(diag
        .snapshot_current()
        .record_at([a.x, a.y, a.z])
        .reason
        .is_empty());
    diag.remove_batch(&[a, b]);
    let after = diag.snapshot_current();
    assert_eq!(stage(&after, a), ChunkStage::Unrequested);
    assert_eq!(stage(&after, b), ChunkStage::Unrequested);
    assert_eq!(stage(&after, c), ChunkStage::Shown);
}

#[test]
fn chunk_diag_wire_roundtrip_and_deterministic_replay() {
    let center = ChunkPos::new(HI_X, HI_Y, HI_Z);
    let trace = [
        (center, ChunkStage::Requested, None),
        (center, ChunkStage::Received, None),
        (center, ChunkStage::Shown, None),
        (
            ChunkPos::new(HALF_MAX, 0, HALF_MIN),
            ChunkStage::Failed,
            Some("bad_region"),
        ),
        (
            ChunkPos::new(HI_X - 4, HI_Y + 2, HI_Z + 9),
            ChunkStage::WaitLight,
            None,
        ),
    ];

    let build = || {
        let diag = ChunkDiag::new();
        diag.set_center(center);
        diag.set_radii(16, 4);
        diag.set_enabled(true);
        for &(pos, stage, reason) in &trace {
            match reason {
                Some(why) => diag.mark_failed(pos, why),
                None => diag.mark(pos, stage),
            }
        }
        decode(&encode(&diag.snapshot_current())).expect("wire roundtrip")
    };

    let (left, right) = (build(), build());
    assert_eq!(left.center, [HI_X, HI_Y, HI_Z]);
    assert_eq!((left.layer_y, left.radius_h, left.radius_v), (HI_Y, 16, 4));
    assert_eq!(right.center, left.center);
    assert_eq!((right.radius_h, right.radius_v), (16, 4));

    let normalize = |cap: &ChunkCapture| -> BTreeMap<_, _> {
        cap.chunks
            .iter()
            .map(|r| (r.pos, (r.stage, r.reason.clone())))
            .collect()
    };
    assert_eq!(normalize(&left), normalize(&right));
    assert_eq!(normalize(&left).len(), 3);
}

#[test]
fn inspect_feed_and_session_value_types_invariants() {
    let feed = InspectFeed::new();
    let alias = feed.clone();
    let v = alias.view();
    assert!(v.requested.is_none() && v.snapshot.is_none() && !v.denied && v.error.is_none());
    feed.clear();
    feed.clear();
    assert!(alias.view().requested.is_none());

    let snap = ActorSnapshot::default();
    assert!(snap.actors.is_empty() && snap.chunks.is_empty() && snap.error.is_none());
    assert_eq!(MAX_ACTOR_CHUNKS, 64);
    assert_eq!(MAX_MOVE_QTY, mw_network::authority::MAX_MOVE_QTY);

    let [p1, p2, pmax] = [1, 2, u64::MAX].map(|n| PredictionId(NonZeroU64::new(n).expect("nz")));
    assert!(p1 < p2 && p2 < pmax);
    assert_ne!(CommandFailure::NotSent, CommandFailure::NotExecuted);
    assert_ne!(CommandFailure::NotExecuted, CommandFailure::Unknown);

    let connected = SessionState::Connected {
        transport: Transport::Quic,
        rtt_ms: 42,
    };
    assert_eq!(connected.clone(), connected);
    assert_ne!(connected, SessionState::Connecting);
    assert_eq!(
        PlayerInfo { id: PlayerId(9) },
        PlayerInfo { id: PlayerId(9) }
    );

    let bobber = SceneBobber {
        id: 7,
        owner: 3,
        pos_mm: [HI_X, HI_Y, HI_Z],
        vel_mm_s: [0, -100, 0],
        state: 2,
        bite_at_ms: 500,
        trail_seed: 99,
        open_water: true,
    };
    assert_eq!(bobber.pos_mm, [HI_X, HI_Y, HI_Z]);

    let cmd = SessionCmd::ChainCraft(ChainCraftCmd {
        dim: 3,
        steps: vec![("base:planks".to_owned(), 4)],
        containers: vec![[HI_X, HI_Y, HI_Z], [HALF_MAX, 0, HALF_MIN]],
        reuse_held: true,
    });
    assert_eq!(cmd.clone(), cmd);
}
