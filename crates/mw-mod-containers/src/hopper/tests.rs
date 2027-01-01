use super::*;
use mw_items::ItemId;
use mw_runtime::Coord;

struct Fake {
    blocks: BTreeMap<[Coord; 3], &'static str>,
    slots: BTreeMap<[Coord; 3], Vec<Option<ItemStack>>>,
    locked: Vec<[Coord; 3]>,
}

impl HopperWorld for Fake {
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        self.blocks.get(&pos).copied()
    }
    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        self.slots.get(&pos).cloned()
    }
    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        self.slots.insert(pos, slots);
    }
    fn allows(&self, _: [Coord; 3], target: [Coord; 3]) -> bool {
        !self.locked.contains(&target)
    }
}

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","category":"block"},
            {"key":"coal","name":"煤","category":"material"}]}"#,
    )
    .unwrap()
}

fn world(cells: &[([Coord; 3], &'static str, usize)]) -> Fake {
    Fake {
        blocks: cells.iter().map(|&(p, b, _)| (p, b)).collect(),
        slots: cells.iter().map(|&(p, _, n)| (p, vec![None; n])).collect(),
        locked: Vec::new(),
    }
}

fn count(world: &Fake, pos: [Coord; 3], slot: usize) -> u32 {
    world.slots[&pos][slot].map_or(0, |s| s.count)
}

fn put(world: &mut Fake, pos: [Coord; 3], slot: usize, item: usize, n: u32) {
    world.slots.get_mut(&pos).unwrap()[slot] = Some(ItemStack::new(ItemId(item as u32), n));
}

#[test]
fn one_item_moves_one_block_per_period() {
    let items = items();
    let mut w = world(&[
        ([0, 2, 0], "base:chest", 27),
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:hopper_floor", 5),
        ([0, -1, 0], "base:chest", 27),
    ]);
    put(&mut w, [0, 2, 0], 3, 0, 1);
    // 上面的漏斗排在后面处理，下面的排在前面：两种顺序都不能让它一次走两格。
    let order = [[0, 0, 0], [0, 1, 0]];
    for at in [[0, 1, 0], [0, 0, 0], [0, -1, 0]] {
        assert!(step_hoppers(&mut w, &order, &items));
        assert_eq!(count(&w, at, 0), 1, "{at:?}");
    }
    assert!(!step_hoppers(&mut w, &order, &items));
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:hopper_floor", 5),
        ([0, -1, 0], "base:chest", 27),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 1);
    step_hoppers(&mut w, &[[0, 1, 0], [0, 0, 0]], &items);
    assert_eq!(count(&w, [0, 0, 0], 0), 1);
}

#[test]
fn a_burning_furnace_still_takes_and_gives() {
    let items = items();
    for name in [
        "base:furnace_lit",
        "base:blast_furnace_lit",
        "base:smoker_lit",
    ] {
        let mut w = world(&[
            ([0, 1, 0], "base:hopper_floor", 5),
            ([0, 0, 0], name, 4),
            ([0, -1, 0], "base:hopper_floor", 5),
        ]);
        put(&mut w, [0, 1, 0], 0, 0, 1);
        put(&mut w, [0, 0, 0], 3, 0, 1);
        step_hoppers(&mut w, &[[0, -1, 0], [0, 1, 0]], &items);
        assert_eq!(count(&w, [0, 0, 0], 0), 1, "{name}");
        assert_eq!(count(&w, [0, -1, 0], 0), 1, "{name}");
    }
}

#[test]
fn furnace_sides_follow_the_spout() {
    let items = items();
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:furnace", 4),
        ([-1, 0, 0], "base:hopper_east", 5),
        ([0, -1, 0], "base:hopper_floor", 5),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 1);
    put(&mut w, [-1, 0, 0], 0, 0, 1);
    put(&mut w, [-1, 0, 0], 1, 1, 1);
    put(&mut w, [0, 0, 0], 3, 0, 1);
    step_hoppers(&mut w, &[[-1, 0, 0], [0, -1, 0], [0, 1, 0]], &items);
    assert_eq!(count(&w, [0, 0, 0], 0), 1, "从上进原料槽");
    assert_eq!(count(&w, [0, 0, 0], 2), 1, "从侧面只收燃料");
    assert_eq!(count(&w, [-1, 0, 0], 0), 1, "石头不是燃料，留在漏斗里");
    assert_eq!(count(&w, [0, -1, 0], 0), 1, "从下只取输出槽");
}

#[test]
fn locked_full_and_unrelated_targets_are_left_alone() {
    let items = items();
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:chest", 1),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 2);
    w.locked.push([0, 0, 0]);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
    w.locked.clear();
    put(&mut w, [0, 0, 0], 0, 0, 64);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
    w.blocks.insert([0, 0, 0], "base:drawer_1");
    put(&mut w, [0, 0, 0], 0, 0, 1);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
}

#[test]
fn a_dock_sends_a_batch_only_from_out_to_in() {
    use crate::dock::{step_docks, DOCK_BATCH, DOCK_SLOTS};
    let items = items();
    let (from, to) = ([0, 0, 0], [500, 9, -3]);
    let mut w = world(&[
        (from, "base:dock_out:west", DOCK_SLOTS),
        (to, "base:dock_in", DOCK_SLOTS),
    ]);
    put(&mut w, from, 2, 0, 10);
    put(&mut w, from, 5, 1, 30);
    put(&mut w, to, 0, 1, 60);
    assert!(!step_docks(&mut w, &[(to, from)], &items), "收货口不往外送");
    assert!(step_docks(&mut w, &[(from, to)], &items));
    // 十块石头占一个空格，六块煤先补满旧的那组，剩下的两块另开一格。
    let got: Vec<_> = (0..4).map(|i| count(&w, to, i)).collect();
    assert_eq!(got, [64, 10, 2, 0]);
    assert_eq!(count(&w, from, 5), 30 - (DOCK_BATCH - 10));
    assert!(step_docks(&mut w, &[(from, to)], &items));
    assert!(step_docks(&mut w, &[(from, to)], &items));
    assert!(!step_docks(&mut w, &[(from, to)], &items), "送空了就停");
    put(&mut w, from, 0, 0, 5);
    w.locked.push(to);
    assert!(!step_docks(&mut w, &[(from, to)], &items), "锁住的口不收");
}

#[test]
fn hopper_stage_observed_reports_exact_moves_and_skips_halted() {
    let items = items();
    let mut state = crate::Containers::new(std::sync::Arc::new(items));
    let stone = state.items().id("stone").unwrap();
    let coal = state.items().id("coal").unwrap();
    state.set_slots([0, 2, 0], vec![Some(ItemStack::new(stone, 2))]);
    state.set_slots([0, 1, 0], {
        let mut s = vec![None; HOPPER_SLOTS];
        s[0] = Some(ItemStack::new(coal, 1));
        s
    });
    state.set_slots([0, 0, 0], vec![None; 27]);
    let names = |p: [Coord; 3]| match p {
        [0, 2, 0] | [0, 0, 0] => Some("base:chest"),
        [0, 1, 0] => Some("base:hopper_floor"),
        _ => None,
    };

    let (_, halted_moves) =
        hopper_stage_observed(&state, names, |_| true, &[], None, &mut |_, _| None);
    assert!(halted_moves.is_empty(), "信号停住的漏斗不记录搬运");

    let (stage, moves) =
        hopper_stage_observed(&state, names, |_| false, &[], None, &mut |_, _| None);
    assert!(!stage.writes.is_empty());
    assert_eq!(
        moves,
        vec![
            HopperMove {
                hopper: [0, 1, 0],
                from: [0, 1, 0],
                to: [0, 0, 0],
                item: coal,
            },
            HopperMove {
                hopper: [0, 1, 0],
                from: [0, 2, 0],
                to: [0, 1, 0],
                item: stone,
            },
        ]
    );
}
