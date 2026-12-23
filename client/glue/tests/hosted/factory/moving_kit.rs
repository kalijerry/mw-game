//! 会动机器用例共用：四个朝向的摆法和存档重开。
use crate::{view, World};
use mw_net_glue::Stepper;

/// 货物去向，按变体序号排：""、":east"、":south"、":west"。传送带和机械臂的货往放它的人面朝的方向走。
pub const DIRS: [[i32; 3]; 4] = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];
pub const WAYS: [&str; 4] = ["", ":east", ":south", ":west"];

/// 沿 `dir` 走 `k` 格、再往旁边偏 `side` 格的相对位置；`side` 朝离开出生点的一侧。
pub fn along(dir: [i32; 3], k: i32, side: i32, y: i32) -> [i32; 3] {
    let flat = if dir[0] == 0 { [1, 0] } else { [0, 1] };
    [dir[0] * k + flat[0] * side, y, dir[2] * k + flat[1] * side]
}

/// 存档、关服，再从同一个目录打开。
pub fn reopen(w: World) -> World {
    let World { bench, dir, _tmp } = w;
    bench.close(&dir).unwrap();
    let mut bench = Stepper::open(&dir, view()).unwrap();
    bench.beats(5).unwrap();
    World { bench, dir, _tmp }
}
