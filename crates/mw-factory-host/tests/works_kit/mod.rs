//! 按内容自动量尺寸的厂房：新厂的整链测试共用。

use crate::hall_kit::Hall;
use mw_machine::{machine_bodies::hulls, Machine};
use mw_world::{coord, BlockPos, Chunk, AIR, CHUNK_SIZE};

pub const TERMINAL: BlockPos = BlockPos::new(2, 2, 12);

/// 一间按内容自动量尺寸的厂房：`row` 从西往东紧挨着排在北侧，出入口在南墙内侧一排。
pub struct Works {
    pub hall: Hall,
    fluids: Vec<BlockPos>,
    drains: Vec<BlockPos>,
    out: BlockPos,
}

/// `shift` 里的设备往南错开这么多格；`row` 里的 `gap` 空出一格。
pub fn raise(
    terminal: &str,
    row: &[&str],
    items: &[(&str, u32)],
    fluids: &[(&str, u32)],
    drains: usize,
    shift: (&str, i32),
) -> Works {
    let mut hall = Hall::open(None);
    // 场地缺省只铺 80 格宽，整条复合材料线更长。
    for (x, z) in (5..8).flat_map(|x| (0..8).map(move |z| (x, z))) {
        for y in 0..3 {
            let near = BlockPos::new(0, 0, 0).offset([x, y, z].map(|v| v * CHUNK_SIZE));
            hall.world.insert_chunk(near.chunk(), Chunk::filled(AIR));
        }
    }
    hall.world.drain_events();
    let (mut x, mut deep, mut high) = (3, 0, 0);
    for name in row {
        if *name == "gap" {
            x += 1;
            continue;
        }
        // 没有立体造型的设备占一格。
        let hull = hulls().iter().find(|h| h.block == *name);
        let ([w, h, d], home) = hull.map_or(([1, 1, 1], [0, 0, 0]), |h| (h.size, h.home()));
        let south = if *name == shift.0 { shift.1 } else { 0 };
        hall.put(BlockPos::new(coord(x + home[0]), 2, coord(3 + south)), name);
        (x, high, deep) = (x + w, high.max(h), deep.max(d + south));
    }
    let far = BlockPos::new(coord(x + 2), coord(high + 3), coord(deep + 16));
    hall.shell(far, &["plant_wall", "plant_roof"]);
    for at in (3..x).step_by(2) {
        for z in [5, 9, 13] {
            hall.put(BlockPos::new(coord(at), far.y, z), "plant_filter_t3");
        }
        hall.put(BlockPos::new(coord(at), far.y, 7), "plant_exhaust");
    }
    let south = far.z;
    let wall = |i: i32| BlockPos::new(coord(4 + 2 * i), 2, south);
    let mut next = 0;
    let mut port = |hall: &mut Hall, name: &str| {
        let at = wall(next);
        next += 1;
        hall.put(at, name);
        at
    };
    let ins: Vec<_> = items
        .iter()
        .map(|_| port(&mut hall, "port_item_in"))
        .collect();
    let taps: Vec<_> = fluids
        .iter()
        .map(|_| port(&mut hall, "port_fluid_in_t3"))
        .collect();
    let drains = (0..drains)
        .map(|_| port(&mut hall, "port_fluid_out_t3"))
        .collect();
    let out = port(&mut hall, "port_item_out");
    for z in [5, 7, 9, 11] {
        hall.put(BlockPos::new(far.x, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(far.x + 1, 2, z), "cable_t5");
        hall.put(BlockPos::new(far.x + 2, 2, z), "creative_source");
    }
    hall.put(TERMINAL, terminal);
    hall.flush();
    hall.run(100);
    for (&at, &(key, n)) in ins.iter().zip(items) {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        let got = hall.state.industry.with_machine(at, put);
        assert_eq!(got, Some(n), "{key}");
    }
    let mut works = Works {
        hall,
        fluids: taps,
        drains,
        out,
    };
    works.fill(fluids);
    works
}

impl Works {
    fn fill(&mut self, fluids: &[(&str, u32)]) {
        for (&at, &(key, ml)) in self.fluids.iter().zip(fluids) {
            let id = self.hall.state.industry.shop.fluid_id(key).unwrap();
            let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(id, ml);
            let got = self.hall.state.industry.with_machine(at, fill);
            assert_eq!(got, Some(Ok(ml)), "{key}");
        }
    }

    pub fn made(&self, key: &str) -> u32 {
        self.hall.output(self.out, key)
    }

    /// 流体出口里攒了多少这种流体。
    #[allow(dead_code)]
    pub fn drained(&self, key: &str) -> u32 {
        let shop = &self.hall.state.industry;
        let id = shop.shop.fluid_id(key).unwrap();
        let held = |m: &Machine| {
            let tanks = m.tanks_out.iter().map(|t| t.read().unwrap().contents());
            tanks
                .flatten()
                .filter(|(f, _)| *f == id)
                .map(|(_, n)| n)
                .sum()
        };
        let each = |&at: &BlockPos| shop.read_machine(at, held).unwrap_or(0);
        self.drains.iter().map(each).sum::<u32>()
    }
}
