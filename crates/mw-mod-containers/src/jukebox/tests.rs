//! 唱片机规则单元测试：1–15 信号映射、容器准入、漏斗装卸、3 盘箱体无缝循环守恒与存档编解码校验。

use super::*;
use crate::hopper::{room, step_hoppers, HopperWorld, Port};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn items() -> Arc<ItemRegistry> {
    let mut entries = vec![
        r#"{"key":"stone","name":"stone","category":"block","max_stack":64}"#.to_owned(),
        r#"{"key":"iron_ingot","name":"iron","category":"material","max_stack":64}"#.to_owned(),
    ];
    for d in DISCS {
        entries.push(format!(
            r#"{{"key":"{}","name":"{}","category":"other","max_stack":1}}"#,
            d.key, d.key
        ));
    }
    let json = format!(r#"{{"items":[{}]}}"#, entries.join(","));
    Arc::new(ItemRegistry::from_json(&json).unwrap())
}

#[test]
fn all_fifteen_discs_map_signals_one_to_fifteen() {
    let reg = items();
    let mut seen = BTreeSet::new();
    for (i, spec) in DISCS.iter().enumerate() {
        assert_eq!(spec.track, (i + 1) as u8);
        assert!(reg.id(spec.key).is_some(), "missing {}", spec.key);
        assert_eq!(disc_signal(spec.key), Some(spec.track));
        assert!(seen.insert(spec.track));
        assert!(spec.duration_ms >= 15_000);
    }
    assert_eq!(seen.len(), 15);
    assert!(!is_music_disc("iron_ingot"));
    assert_eq!(disc_by_track(0), None);
    assert_eq!(disc_by_track(16), None);
}

#[test]
fn hopper_inserts_only_discs_and_extracts_only_when_idle() {
    struct Mem {
        blocks: BTreeMap<[Coord; 3], &'static str>,
        slots: BTreeMap<[Coord; 3], Vec<Option<ItemStack>>>,
        playing: BTreeSet<[Coord; 3]>,
    }
    impl HopperWorld for Mem {
        fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
            self.blocks.get(&pos).copied()
        }
        fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
            self.slots.get(&pos).cloned()
        }
        fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
            self.slots.insert(pos, slots);
        }
        fn allows(&self, _: [Coord; 3], _: [Coord; 3]) -> bool {
            true
        }
        fn jukebox_can_extract(&self, pos: [Coord; 3]) -> bool {
            !self.playing.contains(&pos)
        }
    }
    let reg = items();
    let stone = ItemStack::new(reg.id("stone").unwrap(), 1);
    let disc = ItemStack::new(reg.id("music_disc_anvil").unwrap(), 1);
    assert_eq!(room(&[None], Port::Jukebox, true, &stone, &reg), None);
    assert_eq!(room(&[None], Port::Jukebox, true, &disc, &reg), Some(0));
    assert_eq!(room(&[Some(disc)], Port::Jukebox, true, &disc, &reg), None);

    let (top, jb, low, out) = ([0, 3, 0], [0, 2, 0], [0, 1, 0], [0, 0, 0]);
    let mut mem = Mem {
        blocks: BTreeMap::from([
            (top, "base:hopper_floor"),
            (jb, JUKEBOX_BLOCK),
            (low, "base:hopper_floor"),
            (out, "base:chest"),
        ]),
        slots: BTreeMap::from([
            (top, vec![Some(stone), Some(disc), None, None, None]),
            (jb, vec![None]),
            (low, vec![None; 5]),
            (out, vec![None; 27]),
        ]),
        playing: BTreeSet::new(),
    };
    assert!(step_hoppers(&mut mem, &[top, low], &reg));
    assert_eq!(mem.slots[&jb], vec![Some(disc)], "跳过非唱片直接装入唱片");
    assert_eq!(mem.slots[&top][0], Some(stone));

    mem.playing.insert(jb);
    assert!(!step_hoppers(&mut mem, &[low], &reg), "播放中不抽走");
    mem.playing.remove(&jb);
    assert!(step_hoppers(&mut mem, &[low], &reg), "停止后抽走");
    assert_eq!(mem.slots[&jb], vec![None]);
    assert_eq!(mem.slots[&low][0], Some(disc));
}

#[test]
fn three_disc_playlist_loops_and_conserves_items() {
    let reg = items();
    let d1 = ItemStack::new(reg.id(DISCS[0].key).unwrap(), 1);
    let d2 = ItemStack::new(reg.id(DISCS[2].key).unwrap(), 1);
    let d3 = ItemStack::new(reg.id(DISCS[14].key).unwrap(), 1);
    let mut chest = vec![Some(d1), Some(d2), Some(d3), None];
    let mut jukebox: Option<ItemStack>;
    let mut last = None;
    let mut order = Vec::new();
    for _ in 0..6 {
        let (slot, track) = pick_next_disc_slot(&chest, last, &reg).unwrap();
        let taken = chest[slot].take().unwrap();
        jukebox = Some(taken);
        order.push(track);
        let next = peek_next_track(&chest, Some(slot), track, &reg);
        assert_ne!(next, 0);
        let count = chest.iter().flatten().count() + usize::from(jukebox.is_some());
        assert_eq!(count, 3, "播放中守恒");
        let dst = return_disc_slot(&chest, slot).unwrap();
        assert_eq!(dst, slot);
        chest[dst] = jukebox.take();
        last = Some(slot);
        assert_eq!(chest.iter().flatten().count(), 3, "归还后守恒");
    }
    assert_eq!(order, vec![1, 3, 15, 1, 3, 15]);
    assert_eq!(chest, vec![Some(d1), Some(d2), Some(d3), None]);

    // 原槽被占时回退到首个空槽；全满返回 None（保留在唱片机内不吞盘）。
    chest[0] = Some(d2);
    assert_eq!(return_disc_slot(&chest, 0), Some(3));
    let full = vec![Some(d1); 4];
    assert_eq!(return_disc_slot(&full, 0), None);
}

#[test]
fn state_codec_round_trips_and_rejects_corruption() {
    let pos = [1_000_000_000_000i64, 64, -900_000_000_000i64];
    let chest = [1_000_000_000_000i64, 65, -900_000_000_000i64];
    let st = JukeboxState::play_from_chest(14, 12_345, chest, 2, 1);
    let map = BTreeMap::from([(pos, st)]);
    let bytes = encode_records(7, &map);
    assert_eq!(decode_records(&bytes).unwrap(), (7, map));
    assert_eq!(st.signal(), Some(14));
    assert!(!st.is_due(12_345 + 21_999));
    assert!(st.is_due(12_345 + 22_000));

    assert!(decode_records(&bytes[..bytes.len() - 1]).is_err());
    let mut bad_ver = bytes.clone();
    bad_ver[0] = 9;
    assert!(decode_records(&bad_ver).is_err());
    let mut trailing = bytes;
    trailing.push(0);
    assert!(decode_records(&trailing).is_err());
}
