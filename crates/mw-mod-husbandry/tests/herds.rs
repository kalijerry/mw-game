//! 野外牲畜群：挑中的区块列首次装载时在草地上放一群，记下后不再放。

use mw_mod_husbandry::herd_species;
use mw_mod_husbandry::host::{Cell, HusbandryHost, PastureHost, PenPos, Stray};
use mw_runtime::local::Interval;
use mw_runtime::{coord, Coord};
use mw_world::{ChunkPos, WorldEvent, CHUNK_SIZE};

/// 高度 4 处是一整层草地，其余为空气。
#[derive(Default)]
struct Meadow {
    spawned: Vec<(String, [Coord; 3])>,
    open: bool,
}

impl PastureHost for Meadow {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        7
    }
    fn cell(&self, pos: PenPos) -> Option<Cell> {
        Some(if pos[1] == 4 { Cell::Grass } else { Cell::Open })
    }
    fn restock_spot(&self, _: PenPos) -> bool {
        self.open
    }
    fn strays(&self) -> Vec<Stray> {
        let made = self.spawned.iter().enumerate();
        made.map(|(i, (species, pos_mm))| Stray {
            id: i as u64 + 1,
            species: species.clone(),
            pos_mm: *pos_mm,
        })
        .collect()
    }
    fn spawn(&mut self, species: &str, pos_mm: [Coord; 3]) -> Option<u64> {
        self.spawned.push((species.to_owned(), pos_mm));
        Some(self.spawned.len() as u64)
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

fn load(host: &mut HusbandryHost, world: &mut Meadow, chunk: ChunkPos) {
    let time = Interval { from: 0, to: 0 };
    host.step(0, &[WorldEvent::ChunkLoaded(chunk)], time, world);
}

fn columns() -> impl Iterator<Item = (Coord, Coord)> {
    (0..40).flat_map(|x| (0..40).map(move |z| (x, z)))
}

#[test]
fn herd_appears_once_per_chosen_column() {
    let (x, z) = columns()
        .find(|&(x, z)| herd_species(7, x, z).is_some())
        .unwrap();
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    load(&mut host, &mut world, ChunkPos::new(x, 0, z));
    assert_eq!(world.spawned.len(), 2);
    for (species, pos) in &world.spawned {
        assert_eq!(Some(species.as_str()), herd_species(7, x, z));
        assert_eq!(pos[1], 5_000);
        assert_eq!(pos[0].div_euclid(coord(1_000 * CHUNK_SIZE)), x);
    }
    let mut again = HusbandryHost::new();
    again.load(Some(&host.save()), None).unwrap();
    load(&mut again, &mut world, ChunkPos::new(x, 0, z));
    assert_eq!(world.spawned.len(), 2);
}

#[test]
fn herds_are_sparse_and_all_three_species_occur() {
    let found: Vec<_> = columns()
        .filter_map(|(x, z)| herd_species(7, x, z))
        .collect();
    assert!(found.len() > 10 && found.len() < 80, "{}", found.len());
    assert!(found.contains(&"base:animal_dairy"));
    assert!(found.contains(&"base:animal_fowl"));
    assert!(found.contains(&"base:animal_fleece"));
}

#[test]
fn wild_herds_follow_the_biome_and_are_placed_once() {
    // 别的列也能挑中野生动物：种类由那一列的生态决定。
    let mut kinds = std::collections::BTreeSet::new();
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    // 生态成片很大，取样要跨得开，稀有生态里的每一种才抽得到。
    let mut columns = (0..600).flat_map(|x| (0..200).map(move |z| (x * 17, z * 23)));
    for (x, z) in columns.by_ref() {
        if herd_species(7, x, z).is_some() {
            continue;
        }
        // 每列单独看，别让数量上限挡住后面的列。
        world.spawned.clear();
        let before = world.spawned.len();
        load(&mut host, &mut world, ChunkPos::new(x, 0, z));
        let fresh = &world.spawned[before..];
        let Some((kind, _)) = fresh.first() else {
            continue;
        };
        let animal = mw_fauna::animal(kind).expect("不是牲畜列就该是野生动物");
        assert_eq!(fresh.len(), animal.herd);
        kinds.insert(animal.kind.as_str());
        let placed = world.spawned.len();
        load(&mut host, &mut world, ChunkPos::new(x, 0, z));
        assert_eq!(world.spawned.len(), placed, "放过的列不再放");
    }
    assert_eq!(kinds.len(), mw_fauna::animals().len(), "{kinds:?}");
}

#[test]
fn wild_herds_stop_at_the_active_cap() {
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    for x in 0..4_000 {
        if herd_species(7, x, 0).is_none() {
            load(&mut host, &mut world, ChunkPos::new(x, 0, 0));
        }
    }
    assert_eq!(world.spawned.len(), mw_mod_husbandry::MAX_ACTIVE_WILD);
}

#[test]
fn a_hunted_out_herd_comes_back_on_the_next_period() {
    let (x, z) = columns()
        .find(|&(x, z)| herd_species(7, x, z).is_some())
        .unwrap();
    let chunk = ChunkPos::new(x, 0, z);
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    load(&mut host, &mut world, chunk);
    let pass = |host: &HusbandryHost, world: &mut Meadow, from: u64, to: u64| {
        let time = Interval { from, to };
        host.restock(time, [chunk].into_iter(), world);
    };
    let period = mw_mod_husbandry::RESTOCK_EVERY_MS;
    world.open = true;
    // 群还在：不补。
    pass(&host, &mut world, period - 50, period);
    assert_eq!(world.spawned.len(), 2);
    world.spawned.clear();
    // 没跨周期、或宿主不许（夜里、玩家在跟前）：不补。
    pass(&host, &mut world, period, period + 50);
    world.open = false;
    pass(&host, &mut world, period * 2 - 50, period * 2);
    assert!(world.spawned.is_empty());
    // 跨了几个周期也只补一群。
    world.open = true;
    pass(&host, &mut world, period * 2, period * 9);
    assert_eq!(world.spawned.len(), 2);
    assert_eq!(Some(world.spawned[0].0.as_str()), herd_species(7, x, z));
}
