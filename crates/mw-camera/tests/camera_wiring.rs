//! Cross-module wiring tests for `mw-camera`:
//! `volume` + `scene` + `publish` + `frame` invariants.

use mw_camera::frame::View;
use mw_camera::{
    status, Actor, ActorKind, Blocks, Cargo, DecodeError, Facing, Frame, Machine, Publisher, Scene,
    Volume, FRAME_INTERVAL_MS, MAX_FRAME_BYTES,
};
use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};

fn allow_all(_: [Coord; 3]) -> bool {
    true
}

fn machine(pos: [Coord; 3], st: u8, progress: u16, shortfall: u32) -> Machine {
    Machine {
        pos,
        status: st,
        progress,
        shortfall,
    }
}

fn cargo(pos: [Coord; 3], item: u16, count: u32) -> Cargo {
    Cargo { pos, item, count }
}

fn actor(pos: [Coord; 3], kind: ActorKind) -> Actor {
    Actor { pos, kind }
}

#[test]
fn facing_codes_and_range_clamping_cover_all_directions() {
    assert_eq!(Facing::from_code(6), None);
    assert_eq!(Facing::from_code(u8::MAX), None);
    let facings: Vec<Facing> = (0..6).filter_map(Facing::from_code).collect();
    assert_eq!(facings.len(), 6);
    for (i, a) in facings.iter().enumerate() {
        for b in &facings[i + 1..] {
            assert_ne!(a, b);
        }
    }
    let probe: [Coord; 3] = [10, 20, -30];
    for facing in facings {
        let min_v = Volume::new(probe, facing, 0);
        assert_eq!((min_v.size, min_v.cells()), ([1, 1, 1], 1));
        assert_eq!(min_v.index(probe), None);
        assert_eq!(min_v.index(min_v.position(0)), Some(0));

        let max_v = Volume::new(probe, facing, 200);
        let expected = match facing {
            Facing::Up | Facing::Down => [16, 32, 32],
            _ => [32, 32, 16],
        };
        assert_eq!((max_v.size, max_v.cells()), (expected, 16_384));
        assert_eq!(max_v.index(probe), None);
        for idx in [0, 1, 513, max_v.cells() - 1] {
            assert_eq!(max_v.index(max_v.position(idx)), Some(idx));
        }
    }
}

#[test]
fn volume_change_and_dark_reset_publisher_chain_and_due_saturates() {
    let origin: [Coord; 3] = [0, 0, 0];
    let east = Volume::new(origin, Facing::East, 4);
    let north = Volume::new(origin, Facing::North, 4);
    let wider = Volume::new(origin, Facing::East, 5);
    let mut pub_ = Publisher::default();
    assert!(pub_.due(0) && pub_.key_frame().is_none());

    let f1 = pub_.update(1_000, east, |_| 0, allow_all, Scene::default());
    assert_eq!(f1.rev, 1);
    assert_eq!(f1.view.as_ref().unwrap().blocks, Blocks::Runs(Vec::new()));
    assert!(!pub_.due(1_000 + FRAME_INTERVAL_MS - 1));
    assert!(pub_.due(1_000 + FRAME_INTERVAL_MS));

    let f2 = pub_.update(1_500, east, |_| 0, allow_all, Scene::default());
    let b2 = &f2.view.as_ref().unwrap().blocks;
    assert_eq!((f2.rev, b2), (2, &Blocks::Changes(Vec::new())));

    // Changing facing or range resets back to a key frame.
    let f3 = pub_.update(2_000, north, |_| 3, allow_all, Scene::default());
    assert_eq!(f3.rev, 3);
    assert!(matches!(f3.view.as_ref().unwrap().blocks, Blocks::Runs(_)));

    let f4 = pub_.update(u64::MAX - 10, wider, |_| 5, allow_all, Scene::default());
    assert_eq!(f4.rev, 4);
    assert!(matches!(f4.view.as_ref().unwrap().blocks, Blocks::Runs(_)));
    assert!(!pub_.due(u64::MAX - 1)); // saturating_add clamps to u64::MAX
    assert!(pub_.due(u64::MAX));

    let dark = pub_.dark(9_876);
    assert_eq!((dark.rev, dark.game_ms), (5, 9_876));
    assert!(dark.view.is_none() && pub_.key_frame().is_none() && pub_.due(0));

    let f6 = pub_.update(10_000, east, |_| 2, allow_all, Scene::default());
    assert_eq!(f6.rev, 6);
    assert!(matches!(f6.view.as_ref().unwrap().blocks, Blocks::Runs(_)));

    for frame in [&f1, &f2, &f3, &f4, &dark, &f6] {
        assert_eq!(&Frame::decode(&frame.encode()).unwrap(), frame);
    }
}

#[test]
fn actor_subvoxel_clipping_uses_euclidean_division_for_negative_coords() {
    let volume = Volume::new([0, 0, 0], Facing::North, 6);
    // North facing covers z in [-6, -1], x in [-3, 2], y in [-3, 2].
    let inside_neg = actor([-1, 0, -1], ActorKind::Creature(42));
    let deeper_neg = actor([0, 0, -6 * 32], ActorKind::Player);
    let behind = actor([0, 0, 0], ActorKind::Creature(7));
    let clipped = actor([0, 0, -5 * 32], ActorKind::Creature(9));
    let scene = Scene {
        actors: vec![deeper_neg, behind, clipped, inside_neg],
        ..Scene::default()
    };
    let mut pub_ = Publisher::default();
    let frame = pub_.update(500, volume, |_| 1, |p| p[2] != -5, scene);
    let decoded = Frame::decode(&frame.encode()).unwrap();
    assert_eq!(decoded.view.unwrap().actors, vec![inside_neg, deeper_neg]);
}

#[test]
fn scene_statuses_sort_order_and_mark_caps_round_trip() {
    let vol = Volume::new([0, 0, 0], Facing::East, 8);
    let codes = [
        status::IDLE,
        status::RUNNING,
        status::MISSING,
        status::NO_POWER,
        status::BLOCKED,
    ];
    let machines: Vec<Machine> = codes
        .iter()
        .enumerate()
        .rev()
        .map(|(i, &st)| machine(vol.position(i * 10), st, (i as u16) * 200, i as u32))
        .collect();
    let items = vec![
        cargo(vol.position(90), 11, 4),
        cargo(vol.position(5), 3, 25),
    ];
    let mut pub_ = Publisher::default();
    let scene = Scene {
        machines,
        cargo: items,
        actors: Vec::new(),
    };
    let frame = pub_.update(100, vol, |_| 4, allow_all, scene);
    let view = Frame::decode(&frame.encode()).unwrap().view.unwrap();
    let got: Vec<u8> = view.machines.iter().map(|m| m.status).collect();
    assert_eq!(got, codes);
    assert_eq!(
        (view.cargo[0].pos, view.cargo[1].pos),
        (vol.position(5), vol.position(90))
    );

    // Exceeding MAX_MARKS (1024) sets truncated while keeping the frame under cap.
    let big = Volume::new([0, 0, 0], Facing::East, 16);
    let many: Vec<Machine> = (0..1_100)
        .rev()
        .map(|i| machine(big.position(i), status::RUNNING, 100, 0))
        .collect();
    let one = cargo(big.position(2), 9, 1);
    let scene = Scene {
        machines: many,
        cargo: vec![one],
        actors: Vec::new(),
    };
    let capped = pub_.update(600, big, |_| 1, allow_all, scene);
    let bytes = capped.encode();
    assert!(capped.truncated && bytes.len() <= MAX_FRAME_BYTES);
    let view = Frame::decode(&bytes).unwrap().view.unwrap();
    assert_eq!(view.machines.len(), 1_024);
    assert_eq!(
        (view.machines[0].pos, view.machines[1_023].pos),
        (big.position(0), big.position(1_023))
    );
    assert_eq!(view.cargo, vec![one]);
}

#[test]
fn frame_codec_rejects_malformed_inputs_and_drops_outside_marks() {
    let err: DecodeError = Frame::decode(b"BAD!").unwrap_err();
    assert!(!err.to_string().is_empty());
    let _: &dyn std::error::Error = &err;

    let volume = Volume::new([0, 0, 0], Facing::East, 4);
    let inside = machine(volume.position(1), status::MISSING, 250, 7);
    let outside = machine([0, 0, 0], status::IDLE, 0, 0);
    let frame = Frame {
        rev: 7,
        game_ms: 42,
        truncated: true,
        view: Some(View {
            volume,
            blocks: Blocks::Runs(vec![(4, 2)]),
            machines: vec![inside, outside],
            cargo: vec![cargo([99, 0, 0], 1, 1)],
            actors: Vec::new(),
        }),
    };
    let bytes = frame.encode();
    let decoded = Frame::decode(&bytes).unwrap();
    assert!(decoded.truncated);
    let view = decoded.view.unwrap();
    assert_eq!(view.machines, vec![inside]);
    assert!(view.cargo.is_empty());

    let mut bad_kind = bytes.clone();
    bad_kind[4] = 3;
    assert_eq!(Frame::decode(&bad_kind), Err(DecodeError));

    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(Frame::decode(&trailing), Err(DecodeError));

    let dark = Frame {
        rev: 8,
        game_ms: 99,
        truncated: false,
        view: None,
    };
    let mut dark_trailing = dark.encode();
    dark_trailing.push(1);
    assert_eq!(Frame::decode(&dark_trailing), Err(DecodeError));

    // Out-of-range machine cell index inside encoded payload.
    let mut bad_cell = bytes;
    let offset = 4 + 2 + 4 + 8 + 24 + 9 + 3 + 2 + 4 + 2;
    let oob = (volume.cells() as u16).to_le_bytes();
    bad_cell[offset..offset + 2].copy_from_slice(&oob);
    assert_eq!(Frame::decode(&bad_cell), Err(DecodeError));
}

#[test]
fn far_world_publish_pipeline_is_deterministic_and_exact() {
    let edge = Coord::try_from(HORIZONTAL_LIMIT - 64).unwrap();
    for probe in [[edge, 32, -edge], [-edge, -32, edge]] {
        let vol = Volume::new(probe, Facing::West, 6);
        let target = vol.position(15);
        let scene = Scene {
            machines: vec![machine(target, status::NO_POWER, 333, 12)],
            cargo: vec![cargo(target, 77, 5)],
            actors: vec![
                actor(target.map(|v| v * coord(32) + 19), ActorKind::Player),
                actor(
                    vol.origin.map(|v| v * coord(32) + 3),
                    ActorKind::Creature(512),
                ),
            ],
        };
        let run = || {
            let mut p = Publisher::default();
            let k = p.update(1_000, vol, |_| 2, allow_all, scene.clone());
            let d = p.update(
                1_500,
                vol,
                |pos| if pos == target { 9 } else { 2 },
                allow_all,
                scene.clone(),
            );
            (k.encode(), d.encode(), p.key_frame().unwrap().encode())
        };
        let a = run();
        assert_eq!(a, run());
        let view = Frame::decode(&a.1).unwrap().view.unwrap();
        assert_eq!(view.blocks, Blocks::Changes(vec![(15, 9)]));
        assert_eq!(
            (view.machines[0].pos, view.cargo[0].pos, view.actors.len()),
            (target, target, 2)
        );
    }
}
