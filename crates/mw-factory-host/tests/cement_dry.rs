//! 水泥干法线端到端：预分解炉、短窑和掺炉渣的立磨。成品柜收满后上游停下，取走再出，一件不少。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const OUT: BlockPos = BlockPos::new(1, 2, 13);

/// 三组挨着的工位，每组各带自己的柜子。
const DEVICES: [&str; 3] = [
    "cement_crusher_t3+cement_raw_mill_t3+cement_preheater_t3+plant_loader+plant_control+plant_power",
    "cement_precalciner_t4+cement_short_kiln_t4+cement_cooler_t3+plant_control+plant_power",
    "cement_slag_mill_t4+plant_loader+plant_control+plant_power",
];

/// 12 石灰岩配 4 黏土破成 16 份料，预热后过预分解炉和短窑（各 2 批、各配 2 煤）出 16 热熟料；
/// 篦冷 2 批得 12 熟料，配 8 炉渣磨成 24 水泥。
#[test]
fn the_dry_line_makes_slag_cement() {
    let mut hall = Hall::open(None);
    let far = hall.line_up(&DEVICES);
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    let goods = [
        (3, "limestone", 12),
        (5, "clay", 4),
        (7, "coal", 4),
        (9, "slag", 8),
    ];
    for (z, _, _) in goods {
        hall.put(BlockPos::new(1, 2, z), "port_item_in");
    }
    hall.put(OUT, "port_item_out");
    for z in [7, 11, 15] {
        hall.put(BlockPos::new(48, 2, z), "port_energy_t4");
        hall.put(BlockPos::new(49, 2, z), "cable_t4");
        hall.put(BlockPos::new(50, 2, z), "creative_source");
    }
    for x in 2..10 {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
    }
    hall.put(TERMINAL, "plant_terminal_cement");
    hall.flush();
    hall.run(5_000);
    for (z, key, n) in goods {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        let port = BlockPos::new(1, 2, z);
        assert_eq!(
            hall.state.industry.with_machine(port, load),
            Some(n),
            "{key}"
        );
    }
    hall.run(300_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (7, 0), "{view:?}");
    assert_eq!(hall.output(OUT, "cement"), 24, "{view:?}");
}
