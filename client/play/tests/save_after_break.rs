//! 刚拆掉储罐、下一帧还没跑就存档：洒出的量只结算一次，不多不少。
//! 箱子、管线、机器、额外维度与漏斗的同类用例在 `client/glue/tests/hosted/saves/`。
#![cfg(feature = "factory")]

#[allow(dead_code)]
mod common;
use common::{cfg, pump_pos, run};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;

const WATER: u32 = 1;

/// 一行四格的线。
struct Line {
    g: VoxelGame,
    dir: PathBuf,
    start: BlockPos,
}

impl Line {
    fn new(name: &str, keys: [&str; 4]) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-break-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut g = VoxelGame::open(Some(dir.clone()), 7, cfg()).unwrap();
        run(&mut g, 60);
        let start = pump_pos(&g).offset([0, 4, 0]);
        for (x, key) in keys.into_iter().enumerate() {
            let id = g.registry().lookup(key).unwrap();
            g.set_block(start.offset([x as i32, 0, 0]), id).unwrap();
        }
        g.frame(&FrameInput::default(), 0.0);
        Self { g, dir, start }
    }

    fn at(&self, x: i32) -> BlockPos {
        self.start.offset([x, 0, 0])
    }

    fn walk(&mut self, frames: u32) -> u32 {
        let mut dropped = 0;
        for _ in 0..frames {
            let out = self.g.frame(&FrameInput::default(), 0.01);
            let items = out.drops.iter().flat_map(|d| &d.items);
            dropped += items.map(|i| i.1).sum::<u32>();
        }
        dropped
    }

    /// 丢掉内存里的世界，从刚才那份存档重开，等这条线所在的区块回来。
    fn reopen(mut self) -> Self {
        drop(self.g);
        self.g = VoxelGame::open(Some(self.dir.clone()), 7, cfg()).unwrap();
        for _ in 0..500 {
            self.g.frame(&FrameInput::default(), 0.0);
            if (0..4).all(|x| self.g.block(self.at(x)).is_some()) {
                return self;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("区块没有回来");
    }

    fn end(self) {
        drop(self.g);
        let _ = std::fs::remove_dir_all(self.dir);
    }
}

/// 储罐拆掉就洒光，重开后剩下的储罐里不多不少；洒出的量仍在下一帧交给宿主。
#[test]
fn a_tank_broken_right_before_a_save_spills_once() {
    let keys = [
        "base:tank",
        "base:fluid_pipe_t0",
        "base:fluid_pipe_t0",
        "base:tank",
    ];
    let mut line = Line::new("tank", keys);
    let tank = line.g.tank_at(line.at(0)).unwrap();
    tank.write().unwrap().fill(WATER, 1000).unwrap();
    line.walk(100);
    line.g.set_block(line.at(3), AIR).unwrap();
    line.g.save().unwrap();
    let out = line.g.frame(&FrameInput::default(), 0.0);
    let spilled: u32 = out.drops.iter().flat_map(|d| &d.fluids).map(|f| f.1).sum();
    let held = |l: &mut Line| {
        let kept =
            l.g.tank_at(l.at(0))
                .map_or(0, |t| t.read().unwrap().amount());
        kept + l.g.production_snapshot().fluid_in_transit
    };
    let kept = held(&mut line);
    assert!(spilled > 0, "拆掉的储罐里有水");
    assert_eq!(kept + spilled, 1000);
    let mut line = line.reopen();
    assert_eq!(held(&mut line), kept);
    line.end();
}
