//! 音符盒权威端测试：25 半音调音、铜块 4 档氧化、头颅覆盖、延时阵列与联机听距过滤。

use super::*;
use crate::authority::circuit::CircuitHost;
use crate::authority::terrain::TerrainModule;
use mw_circuit::{
    register_blocks, register_note_block, Gate, HeadVoice, Look, NoteInstrument, Piece, Switch,
};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::signal_names::NOTE_BLOCK;
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, NameTable, Registry};
use std::sync::Arc;

pub(super) fn build_names() -> Arc<NameTable> {
    let mut reg = Registry::new();
    register_blocks(&mut reg).unwrap();
    register_note_block(&mut reg).unwrap();
    let mut all = vec!["base:air".to_owned()];
    for name in [
        "base:stone",
        "base:planks",
        "base:sand",
        "base:pack_ice",
        "base:gold_block",
        "base:copper_block",
        "base:exposed_copper_block",
        "base:weathered_copper_block",
        "base:oxidized_copper_block",
        "base:sanctum_trophy",
        "base:wanderer_head",
    ] {
        all.push(name.to_owned());
    }
    for p in Piece::all() {
        let name = p.name();
        if !all.contains(&name) {
            all.push(name);
        }
    }
    Arc::new(NameTable::from_names(all))
}

fn id_of(names: &NameTable, target: &str) -> BlockId {
    let idx = names.names().iter().position(|n| n == target).unwrap();
    BlockId(idx as u32)
}

pub(super) fn host_with_names(names: Arc<NameTable>) -> AuthorityState {
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), Chunk::default())].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    )
}

pub(super) fn place(st: &mut AuthorityState, names: &NameTable, pairs: &[(Cell, &str)]) {
    let edits = pairs
        .iter()
        .map(|&([x, y, z], name)| (BlockPos::new(x, y, z), id_of(names, name)))
        .collect();
    assert!(st.land_block_edits(edits));
}

#[test]
fn tune_cycles_25_semitones_strike_preserves_pitch_and_persistence_works() {
    let names = build_names();
    let mut st = host_with_names(names.clone());
    let nb = [4, 5, 4];
    place(
        &mut st,
        &names,
        &[(nb, NOTE_BLOCK), ([4, 4, 4], "base:gold_block")],
    );

    let mut store = MemoryStore::default();
    for step in 1..=25u8 {
        let (pitch, ev) = st.tune_note_block(nb).expect("音符盒调音须成功");
        let expected = if step == 25 { 0 } else { step };
        assert_eq!(pitch.value(), expected);
        let ev = ev.expect("上方为空气时调音须发声");
        assert_eq!(ev.voice, NoteVoice::Instrument(NoteInstrument::Bell));
    }
    st.tune_note_block(nb).unwrap();
    st.tune_note_block(nb).unwrap();
    let struck = st.strike_note_block(nb).expect("左键敲击应发声");
    assert_eq!(struck.pitch.value(), 2, "敲击不应改变音高");

    st.dim.circuit.save(&mut store).unwrap();
    let reopened = CircuitHost::open(&mut store, names.names()).unwrap();
    assert_eq!(reopened.notes.pitch(nb).value(), 2);

    // 拆掉音符盒后自动清理音高记录。
    st.step_circuit().unwrap();
    place(&mut st, &names, &[(nb, "base:air")]);
    st.step_circuit().unwrap();
    assert_eq!(st.dim.circuit.notes.pitch(nb).value(), 0);
}

#[test]
fn materials_four_copper_oxidations_blocked_top_and_mob_heads() {
    let names = build_names();
    let mut st = host_with_names(names.clone());
    let nb = [6, 5, 6];
    let below = [6, 4, 6];
    let above = [6, 6, 6];
    place(&mut st, &names, &[(nb, NOTE_BLOCK)]);

    for (block, expected) in [
        ("base:planks", NoteInstrument::Bass),
        ("base:stone", NoteInstrument::BaseDrum),
        ("base:sand", NoteInstrument::Snare),
        ("base:pack_ice", NoteInstrument::Chime),
        ("base:gold_block", NoteInstrument::Bell),
        ("base:copper_block", NoteInstrument::CopperHorn(0)),
        ("base:exposed_copper_block", NoteInstrument::CopperHorn(1)),
        ("base:weathered_copper_block", NoteInstrument::CopperHorn(2)),
        ("base:oxidized_copper_block", NoteInstrument::CopperHorn(3)),
    ] {
        place(&mut st, &names, &[(below, block)]);
        let ev = st.strike_note_block(nb).unwrap();
        assert_eq!(ev.voice, NoteVoice::Instrument(expected), "below={block}");
    }

    place(&mut st, &names, &[(above, "base:stone")]);
    assert!(st.strike_note_block(nb).is_none(), "非空气非头颅应静音");

    place(&mut st, &names, &[(above, "base:sanctum_trophy")]);
    assert_eq!(
        st.strike_note_block(nb).unwrap().voice,
        NoteVoice::Head(HeadVoice::Warden)
    );
    place(&mut st, &names, &[(above, "base:wanderer_head")]);
    assert_eq!(
        st.strike_note_block(nb).unwrap().voice,
        NoteVoice::Head(HeadVoice::Wanderer)
    );
}

#[test]
fn delay_array_drives_note_blocks_and_status_lines_filter_by_distance() {
    let names = build_names();
    let mut st = host_with_names(names.clone());
    let lever = [2, 5, 2];
    let wire = Piece::Wire(0).name();
    let d1 = Piece::Gate(Gate::Delay(1), Look::Off, 3).name();
    let d4 = Piece::Gate(Gate::Delay(4), Look::Off, 3).name();
    place(
        &mut st,
        &names,
        &[
            (lever, &Piece::Switch(Switch::Lever, false).name()),
            ([2, 5, 3], &wire),
            ([2, 5, 4], &wire),
            ([3, 5, 2], &d1),
            ([4, 5, 2], NOTE_BLOCK),
            ([4, 4, 2], "base:gold_block"),
            ([3, 5, 4], &d4),
            ([4, 5, 4], NOTE_BLOCK),
            ([4, 4, 4], "base:copper_block"),
        ],
    );
    st.step_circuit().unwrap();
    place(
        &mut st,
        &names,
        &[(lever, &Piece::Switch(Switch::Lever, true).name())],
    );
    for _ in 0..16 {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
    }
    let voices: Vec<_> = st
        .dim
        .circuit
        .notes
        .events()
        .iter()
        .map(|e| e.voice)
        .collect();
    assert_eq!(
        voices,
        [
            NoteVoice::Instrument(NoteInstrument::Bell),
            NoteVoice::Instrument(NoteInstrument::CopperHorn(0)),
        ]
    );

    let near = PlayerId(1);
    let far = PlayerId(2);
    for (id, seed, feet) in [
        (near, 11u8, [4.5, 5.0, 4.5]),
        (far, 22u8, [200.5, 5.0, 200.5]),
    ] {
        let ticket = [seed; 32];
        st.grants
            .grant(
                crate::authority::hash_ticket(&ticket),
                id,
                1,
                ChunkPos::new(0, 0, 0),
            )
            .unwrap();
        st.update_presence(
            &ticket,
            &crate::dimension::DimScope::main(),
            mw_wire::PlayerMove::default(),
        )
        .unwrap();
        assert!(st.place_player(id, feet));
    }
    let near_lines = status_lines(&st, near);
    assert!(near_lines.contains("note 1 bell 0 4 5 2"), "{near_lines}");
    assert!(
        near_lines.contains("note 2 copper_horn_0 0 4 5 4"),
        "{near_lines}"
    );
    assert!(status_lines(&st, far).is_empty(), "超出听距不应下发");
}
