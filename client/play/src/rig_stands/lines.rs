//! 排成线的压板机换成整条线的造型：线上各台不再单画，由主机架代表整条线。
//!
//! 只看方块，不问机器状态，单机和联机画得一样。成线规则在 [`mw_machine::press_line`]。

use crate::game::VoxelGame;
use mw_machine::press_line::{Found, Line, Part, Parts, MAX_STANDS};
use mw_scene::voxel::models::Models;
use mw_world::body::turned;
use mw_world::{BlockId, BlockPos, ChunkPos, Registry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 一到三台机架的整条线各用哪份造型。
const LOOKS: [&str; MAX_STANDS] = [
    "plate_information_1",
    "plate_information_2",
    "plate_information",
];
/// 整条线深几格。
const DEEP: i32 = 4;

/// 当前维度里排成的线。
#[derive(Default)]
pub(super) struct Lines {
    parts: Parts,
    rigs: [Option<u32>; MAX_STANDS],
    formed: BTreeMap<BlockPos, Line>,
    joined: BTreeSet<BlockPos>,
}

/// 一台部件此刻怎么画。
pub(super) enum Draw {
    /// 照自己的造型画。
    Alone,
    /// 已并进某条线，不单画。
    Hidden,
    /// 代表整条线：造型编号、占地西下北角相对自己的偏移。
    Whole(u32, [i32; 3]),
}

impl Lines {
    pub fn new(registry: &Registry, models: &Models) -> Self {
        Self {
            parts: Parts::new(registry),
            rigs: LOOKS.map(|name| models.rigs.find(name)),
            ..Self::default()
        }
    }

    /// 是不是线上的部件。
    pub fn is_part(&self, block: BlockId) -> bool {
        self.parts.of(block).is_some()
    }

    /// 有没有线的部件落在 `chunk` 里。
    pub fn any_in(&self, chunk: ChunkPos) -> bool {
        self.joined.iter().any(|p| p.chunk() == chunk)
    }

    /// 重新认线。`spots` 是已载入的全部机器主格。
    pub fn find(&mut self, world: &World, spots: impl Iterator<Item = BlockPos>) {
        use mw_world::BlockAccess;
        self.formed.clear();
        self.joined.clear();
        for pos in spots {
            let part = world.block(pos).and_then(|b| self.parts.of(b));
            if !matches!(part, Some((Part::Press, _))) {
                continue;
            }
            if let Found::Line(line) = self.parts.line(world, pos) {
                self.joined.extend(line.homes());
                self.formed.insert(pos, line);
            }
        }
    }

    /// 主格在 `home` 的部件所在整条线的主机架。
    pub fn press_of(&self, home: BlockPos) -> Option<BlockPos> {
        let mut lines = self.formed.values();
        let line = lines.find(|l| l.homes().any(|p| p == home))?;
        Some(line.press)
    }

    pub fn draw(&self, pos: BlockPos) -> Draw {
        if !self.joined.contains(&pos) {
            return Draw::Alone;
        }
        let Some(line) = self.formed.get(&pos) else {
            return Draw::Hidden;
        };
        // 材质包没带整条线的造型时，主机架照旧单画。
        let Some(rig) = self.rigs[line.stands - 1] else {
            return Draw::Alone;
        };
        let far = turned([line.stands as i32 + 1, 0, DEEP - 1], line.turn);
        let (at, start) = (line.press, line.start);
        Draw::Whole(
            rig,
            [
                start.x - at.x + far[0].min(0),
                0,
                start.z - at.z + far[2].min(0),
            ],
        )
    }
}

impl VoxelGame {
    /// 点在 `home` 这台上时该开谁的窗口：线上的部件都归主机架。
    pub(crate) fn window_home(&self, home: BlockPos) -> BlockPos {
        let lines = self.dim.rigs.lines.as_ref();
        lines.and_then(|l| l.press_of(home)).unwrap_or(home)
    }

    /// 动过压板线的部件，或有区块流入流出时重新认线。
    pub(super) fn find_lines(&mut self, events: &[WorldEvent]) {
        let rigs = &mut self.dim.rigs;
        let new = || Lines::new(&self.registry, &self.models);
        let lines = rigs.lines.get_or_insert_with(new);
        let touched = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => lines.is_part(old) || lines.is_part(new),
            WorldEvent::ChunkLoaded(at) | WorldEvent::ChunkUnloaded(at) => {
                rigs.chunks.contains_key(&at) || lines.any_in(at)
            }
        });
        if touched {
            let spots = rigs.chunks.values().flat_map(|c| c.keys().copied());
            lines.find(self.dim.streamer.world(), spots);
        }
    }
}
