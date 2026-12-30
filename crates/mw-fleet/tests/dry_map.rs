//! 干格子的增量版本和整船重算一致。
mod common;

use common::Yard;
use mw_fleet::{dry_cells, DryMap};
use mw_space_store::Space;
use mw_world::{coord, BlockPos, BlockRegistry, AIR};
use std::time::Instant;

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

/// 固定种子的伪随机数，出错能原样重放。
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// 改这些格子、喂给增量版本，返回它说变没变。
fn edit(y: &Yard, space: &mut Space, map: &mut DryMap, edits: &[([i32; 3], Option<&str>)]) -> bool {
    let before = space.snapshot();
    for &(c, name) in edits {
        let id = name.map_or(AIR, |n| y.registry.lookup(n).unwrap());
        space.set(at(c), id);
    }
    map.update(space, &y.catalog, &space.snapshot().changed(&before))
}

#[test]
fn random_edits_match_a_full_recount() {
    // 木板挡水，翼面占格子但不挡水。
    let kinds = ["base:planks", "base:vehicle_wing", "base:vehicle_engine"];
    let mut dry_rounds = 0;
    for seed in 1..=40_u64 {
        let mut y = Yard::new();
        let key = y.spaces.create(None);
        let mut space = std::mem::take(y.spaces.get_mut(key).unwrap());
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // 带随机破洞的敞口船壳加两道隔舱壁。
        for x in 0..7 {
            for z in 0..9 {
                for h in 0..5 {
                    let shell = x == 0 || x == 6 || z == 0 || z == 8 || h == 0;
                    let bulkhead = z == 3 || z == 6;
                    if (shell || bulkhead) && dice.roll(40) != 0 {
                        space.set(at([x, h, z]), y.registry.lookup(kinds[0]).unwrap());
                    }
                }
            }
        }
        let mut map = DryMap::new(&space, &y.catalog);
        assert_eq!(
            map.cells(),
            dry_cells(&space, &y.catalog),
            "种子 {seed} 开头"
        );
        for step in 0..150 {
            let edits: Vec<_> = (0..1 + dice.roll(3))
                .map(|_| {
                    // 偶尔改到包围盒外很远，逼它整个重铺。
                    let far = if dice.roll(60) == 0 { 9 } else { 0 };
                    let c = [
                        dice.roll(9) as i32 - 1 + far,
                        dice.roll(7) as i32 - 1,
                        dice.roll(11) as i32 - 1,
                    ];
                    // 三分之一是拆，放的多半是木板。
                    let other = dice.roll(3).saturating_sub(1) as usize * dice.roll(3) as usize;
                    let name = (dice.roll(3) != 0).then(|| kinds[other.min(2)]);
                    (c, name)
                })
                .collect();
            let before = map.cells();
            let said = edit(&y, &mut space, &mut map, &edits);
            let full = dry_cells(&space, &y.catalog);
            assert_eq!(map.cells(), full, "种子 {seed} 第 {step} 步 {edits:?}");
            assert_eq!(said, before != full, "种子 {seed} 第 {step} 步");
            dry_rounds += usize::from(!full.is_empty());
        }
    }
    assert!(dry_rounds > 1000, "随机船大多数时候该有干舱：{dry_rounds}");
}

/// 十万格的船：打印整船算一次和改一格各要多久。
#[test]
fn one_edit_on_a_hundred_thousand_cell_hull() {
    let mut y = Yard::new();
    let key = y.spaces.create(None);
    let mut space = std::mem::take(y.spaces.get_mut(key).unwrap());
    let planks = y.registry.lookup("base:planks").unwrap();
    // 长 850、宽 40、高 16 的壳，每 50 格一道隔舱壁，上面封甲板。
    let mut cells = 0;
    for x in 0..40 {
        for h in 0..16 {
            for z in 0..850 {
                if x == 0 || x == 39 || h == 0 || h == 15 || z % 50 == 0 || z == 849 {
                    space.set(at([x, h, z]), planks);
                    cells += 1;
                }
            }
        }
    }
    assert!(cells >= 100_000, "{cells}");
    let t = Instant::now();
    let mut map = DryMap::new(&space, &y.catalog);
    println!("{cells} 格船壳，整船算一次 {:?}", t.elapsed());
    let dry = map.cells().len();
    assert!(dry > 100_000);
    for (what, c, name) in [
        ("舱里放一格", [20, 1, 20], Some("base:planks")),
        ("甲板上放一格", [20, 16, 200], Some("base:planks")),
        ("舱壁上开一格", [20, 5, 100], None),
        ("舷侧打一个洞", [0, 8, 225], None),
        ("把洞补上", [0, 8, 225], Some("base:planks")),
    ] {
        let before = space.snapshot();
        space.set(at(c), name.map_or(AIR, |_| planks));
        let t = Instant::now();
        let changed = space.snapshot().changed(&before);
        let said = map.update(&space, &y.catalog, &changed);
        let update = t.elapsed();
        let t = Instant::now();
        let n = map.cells().len();
        println!(
            "{what}：增量 {update:?}，干格变了={said}，干格 {n}，取格表 {:?}",
            t.elapsed()
        );
        assert_eq!(map.cells(), dry_cells(&space, &y.catalog), "{what}");
    }
}
