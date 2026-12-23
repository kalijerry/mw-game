//! 按图搭建脚本共用：半空中的工位、下工程命令、等公告。
use crate::{feet, view};
use mw_crew::Order;
use mw_net_glue::Stepper;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};

/// 终端、控制器所在的高度（相对出生点）。
pub const UP: i32 = 32;

/// 站在半空一格石头上的台架；`bench` 先于目录丢弃。
pub struct High {
    pub bench: Stepper,
    _tmp: tempfile::TempDir,
}

/// 开一个视距够装下整座厂房的世界，人传到 [`UP`] 高处，脚在相对出生点的 (0, UP, -3)。
pub fn open() -> High {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 101).unwrap();
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 3,
        ..view()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    b.set([0, UP - 1, -3], "base:stone").unwrap();
    let p = b.at(0, UP, -3);
    let line = format!("/tp {} {} {}", p.x as f64 + 0.5, p.y, p.z as f64 + 0.5);
    b.command(line, |b| {
        let now = feet(b);
        now.x == p.x && now.z == p.z && (now.y - p.y).abs() <= 1
    })
    .unwrap();
    b.beats(10).unwrap();
    High {
        bench: b,
        _tmp: tmp,
    }
}

/// 在 `post` 下工程命令，命令发到并收到回执；世界不走拍。
pub fn send(b: &mut Stepper, post: BlockPos, order: Order) {
    let at: [Coord; 3] = [post.x, post.y, post.z];
    assert!(b.game.request_crew(at, order));
    b.frame(Default::default());
    b.settle().unwrap();
}

/// 走拍直到第 `from` 条以后的公告里出现 `text`，最多 `max` 拍。
pub fn hear(b: &mut Stepper, from: usize, text: &str, max: usize) {
    let found = |b: &mut Stepper| b.net.told.iter().skip(from).any(|t| t.contains(text));
    let waited = b.beats_until(text, max, found);
    assert!(waited.is_ok(), "{waited:?} {:?}", b.net.told);
}
