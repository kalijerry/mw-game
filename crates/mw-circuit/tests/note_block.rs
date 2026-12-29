//! 音符盒纯规则集成测试：20 种乐器（含 4 档氧化铜号角）、生物头颅、调音回绕、存档与延时阵列旋律。

use mw_circuit::{
    head_voice_for_block, instrument_for_block, note_pitch_color, register_note_block,
    resolve_note_voice, Gate, HeadVoice, Look, NoteBank, NoteInstrument, NotePitch, NoteVoice,
    Piece, Site, Switch, RECEIVERS,
};
use mw_sandbox::signal_names::NOTE_BLOCK;
use mw_world::{BlockRegistry, Coord, Registry};
use std::collections::BTreeSet;

#[test]
fn note_block_registers_as_receiver_and_usable_block() {
    assert!(RECEIVERS.contains(&NOTE_BLOCK));
    let piece = Piece::parse(NOTE_BLOCK).expect("note_block 须属于电路接收端");
    assert!(matches!(piece, Piece::Receiver(_)));

    let mut reg = Registry::new();
    register_note_block(&mut reg).unwrap();
    let id = reg.lookup(NOTE_BLOCK).expect("音符盒应已登记");
    let def = reg.def(id).unwrap();
    assert!(def.solid && def.opaque && def.usable);
    register_note_block(&mut reg).unwrap();
}

#[test]
fn instruments_cover_all_materials_and_four_copper_oxidation_stages() {
    let cases = [
        ("base:dirt", NoteInstrument::Harp),
        ("base:planks", NoteInstrument::Bass),
        ("base:stone", NoteInstrument::BaseDrum),
        ("base:sandstone", NoteInstrument::BaseDrum),
        ("base:sand", NoteInstrument::Snare),
        ("base:glass", NoteInstrument::Hat),
        ("base:gold_block", NoteInstrument::Bell),
        ("base:clay", NoteInstrument::Flute),
        ("base:pack_ice", NoteInstrument::Chime),
        ("base:cloth_white", NoteInstrument::Guitar),
        ("base:bone_block", NoteInstrument::Xylophone),
        ("base:iron_block", NoteInstrument::IronXylophone),
        ("base:soul_sand", NoteInstrument::CowBell),
        ("base:barrel", NoteInstrument::Didgeridoo),
        ("base:emerald_block", NoteInstrument::Bit),
        ("base:hay_block", NoteInstrument::Banjo),
        ("base:glowstone", NoteInstrument::Pling),
        ("base:copper_block", NoteInstrument::CopperHorn(0)),
        ("base:exposed_copper_block", NoteInstrument::CopperHorn(1)),
        ("base:weathered_copper_block", NoteInstrument::CopperHorn(2)),
        ("base:oxidized_copper_block", NoteInstrument::CopperHorn(3)),
    ];
    let mut seen = BTreeSet::new();
    for (block, expected) in cases {
        let got = instrument_for_block(block);
        assert_eq!(got, expected, "block={block}");
        seen.insert(got);
    }
    assert_eq!(seen.len(), NoteInstrument::ALL.len());
    assert_eq!(NoteInstrument::ALL.len(), 20);
}

#[test]
fn mob_heads_override_air_check_and_non_mob_heads_are_ignored() {
    assert_eq!(
        resolve_note_voice(Some("base:stone"), Some("base:gold_block")),
        None
    );
    assert_eq!(
        resolve_note_voice(Some("base:air"), Some("base:gold_block")),
        Some(NoteVoice::Instrument(NoteInstrument::Bell))
    );
    assert_eq!(
        resolve_note_voice(Some("base:sanctum_trophy"), Some("base:gold_block")),
        Some(NoteVoice::Head(HeadVoice::Warden))
    );
    assert_eq!(
        resolve_note_voice(Some("base:wanderer_head"), Some("base:planks")),
        Some(NoteVoice::Head(HeadVoice::Wanderer))
    );
    assert_eq!(
        resolve_note_voice(Some("base:villager_skull"), Some("base:stone")),
        Some(NoteVoice::Head(HeadVoice::Villager))
    );
    assert_eq!(head_voice_for_block("base:piston_head:east"), None);
    assert_eq!(head_voice_for_block("base:held_head_flint"), None);
    assert_eq!(head_voice_for_block("base:sensor_head"), None);
}

#[test]
fn tuning_wraps_25_semitones_colors_vary_and_save_handles_64bit_coords() {
    let mut bank = NoteBank::new();
    let far = [5_000_000_000 as Coord, 64, -9_000_000_000];
    assert_eq!(bank.pitch(far), NotePitch::from_clamped(0));
    let mut colors = Vec::new();
    for step in 1..=25 {
        let p = bank.tune(far);
        assert_eq!(p.value(), if step == 25 { 0 } else { step });
        colors.push(note_pitch_color(p));
    }
    assert!(bank.is_empty(), "回绕到 0 后不应保留稀疏条目");
    assert_ne!(colors[0], colors[6]);
    assert_ne!(colors[6], colors[12]);

    bank.set_pitch(far, NotePitch::new(19).unwrap());
    let bytes = bank.save().expect("非空音高表应写出存档");
    let loaded = NoteBank::load(&bytes).unwrap();
    assert_eq!(loaded.pitch(far).value(), 19);
    assert!(NoteBank::load(&[99, 0, 0, 0, 0]).is_err());
}

#[test]
fn delay_array_triggers_note_block_rising_edges_in_sequence() {
    let note = Piece::parse(NOTE_BLOCK).unwrap();
    let mut site = Site::new();
    let lever = [0, 0, 0];
    let d1 = [1, 0, 0];
    let nb1 = [2, 0, 0];
    let d2 = [1, 0, 2];
    let nb2 = [2, 0, 2];
    site.edit(lever, Some(Piece::Switch(Switch::Lever, false)));
    site.edit([0, 0, 1], Some(Piece::Wire(0)));
    site.edit([0, 0, 2], Some(Piece::Wire(0)));
    site.edit(d1, Some(Piece::Gate(Gate::Delay(1), Look::Off, 3)));
    site.edit(d2, Some(Piece::Gate(Gate::Delay(4), Look::Off, 3)));
    site.edit(nb1, Some(note));
    site.edit(nb2, Some(note));
    site.advance(0, &[]);

    site.edit(lever, Some(Piece::Switch(Switch::Lever, true)));
    let mut risen = Vec::new();
    for tick in 1..=12u64 {
        let out = site.advance(tick * 50, &[]);
        for c in out.signals {
            if c.old == 0 && c.new > 0 {
                risen.push((tick, c.cell));
            }
        }
    }
    assert_eq!(risen.len(), 2, "上升沿应各触发一次：{risen:?}");
    assert_eq!(risen[0].1, nb1);
    assert_eq!(risen[1].1, nb2);
    assert!(risen[1].0 > risen[0].0, "延时阵列须依次奏响");
}
