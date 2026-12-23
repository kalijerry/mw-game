//! 单机：机器人厂的机器人放进工程仓，指挥台就多派几台单位；干活时拿走，做完手上的才少。

use mw_command::Area;
use mw_crew::{Job, BUILDER_ITEM, CARRIER_ITEM, DEPOT_BLOCK, DRONES, TRUCKS};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};

#[test]
fn robots_in_the_depot_join_the_crew() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y + 6.0, feet.z].map(|v| v.floor() as Coord);
    let block = |name: &str| g.registry().lookup(name).unwrap();
    let (depot, dirt) = (block(DEPOT_BLOCK), block("base:dirt"));
    // 一块实土平台，上面清空，再堆三层要挖的土。
    for (dx, dz) in (-4..14).flat_map(|dx| (-4..5).map(move |dz| (dx, dz))) {
        for dy in 0..48 {
            let solid = dy == 0 || (dy < 4 && dx > 4 && dx < 13);
            let id = if solid { dirt } else { AIR };
            g.set_block(BlockPos::new(x + dx, y - 1 + dy, z + dz), id);
        }
    }
    g.set_block(BlockPos::new(x, y, z), depot).unwrap();
    let chest = g.chest_at(BlockPos::new(x, y, z)).unwrap();
    let (items, _) = default_items().unwrap();
    let id = |name: &str| items.id(name).unwrap();
    let put = |slot: usize, name: &str, count: u32| {
        let stack = (count > 0).then(|| ItemStack::new(id(name), count));
        chest.write().unwrap().set_slot(slot, stack)
    };
    put(0, CARRIER_ITEM, 3);
    put(1, BUILDER_ITEM, 1);

    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let area = Area::drag([x + 5, z - 4], [x + 12, z + 4]);
    assert!(g.crew_order([x, y, z], &[(area, Job::Dig(3))], None) > 0);
    for _ in 0..20 {
        g.crew_tick(100, &mut s);
    }
    let units = |g: &VoxelGame| (g.crew_drones().count(), g.crew_trucks().count());
    assert_eq!(units(&g), (DRONES + 3, TRUCKS + 1));
    // 它们不是料，挖填都不会用掉。
    let robots = |name: &str| chest.read().unwrap().count_of(id(name).0);
    assert_eq!((robots(CARRIER_ITEM), robots(BUILDER_ITEM)), (3, 1));

    put(0, CARRIER_ITEM, 0);
    let mut fewest = usize::MAX;
    for _ in 0..3000 {
        g.crew_tick(100, &mut s);
        if g.crew_remaining() == 0 {
            break;
        }
        fewest = fewest.min(g.crew_drones().count());
    }
    assert_eq!(g.crew_remaining(), 0);
    assert_eq!(fewest, DRONES, "拿走的三架做完手上的就回去了");
}
