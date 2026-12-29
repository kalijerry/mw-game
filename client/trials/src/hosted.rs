//! 经本地服务器布景的场景（#3733）：建超平坦新世界，摆好后存档。
//!
//! 服务端的世界里不带玩家位置和时刻，这两样由进场指令补上。

use mw_network::authority::Scene;
use mw_showcase::running_hall::Sample;
use mw_world::{coord, Coord};
use mw_worldgen::FLAT_SURFACE;
use std::cell::Cell;
use std::ops::RangeInclusive;
use std::path::Path;

/// 地面最上面一层实心方块的 y。
const GROUND: i32 = FLAT_SURFACE as i32;

/// 站在地面最上层方块上的脚高。
pub(crate) const DECK_FEET: f32 = GROUND as f32 + 1.05;

/// 一个在服务端布景的场景。
#[derive(Clone, Copy)]
pub(crate) struct Hosted {
    pub(crate) build: fn(&mut Scene<'_>) -> anyhow::Result<()>,
    /// 进场时脚的位置。
    pub(crate) feet: [f32; 3],
    /// 进场后让玩家匀速左右平移。
    pub(crate) sweep: bool,
}

impl Hosted {
    /// 进场站在地面上的 `(x, z)`。
    pub(crate) const fn standing(
        build: fn(&mut Scene<'_>) -> anyhow::Result<()>,
        x: i32,
        z: i32,
    ) -> Self {
        let feet = [x as f32 + 0.5, DECK_FEET, z as f32 + 0.5];
        Self {
            build,
            feet,
            sweep: false,
        }
    }
}

/// 场景坐标：以出生点为原点，y 相对地面。
pub(crate) fn at(x: i32, y: i32, z: i32) -> [Coord; 3] {
    let [dx, dz] = origin();
    [coord(x + dx), coord(GROUND + y), coord(z + dz)]
}

thread_local! {
    static ORIGIN: Cell<[i32; 2]> = const { Cell::new([0, 0]) };
}

/// 当前布景的原点（`x`、`z`）。单独试一个场景时就是出生点；大地图里是它那一区。
pub(crate) fn origin() -> [i32; 2] {
    ORIGIN.get()
}

/// 在原点挪到 `by` 的情况下做 `work`。布景全在服务端模拟线程上，所以按线程记就够。
pub(crate) fn with_origin<R>(by: [i32; 2], work: impl FnOnce() -> R) -> R {
    let before = ORIGIN.replace(by);
    let out = work();
    ORIGIN.set(before);
    out
}

pub(crate) fn fill(
    scene: &mut Scene<'_>,
    xs: RangeInclusive<i32>,
    ys: RangeInclusive<i32>,
    zs: RangeInclusive<i32>,
    name: &str,
) -> anyhow::Result<()> {
    for x in xs {
        for z in zs.clone() {
            for y in ys.clone() {
                scene.put(at(x, y, z), name)?;
            }
        }
    }
    Ok(())
}

/// 走和旧单机 `frames` 个画面帧（每秒 60 帧）一样长的游戏时间，服务端一拍是三帧。
pub(crate) fn settle(scene: &mut Scene<'_>, frames: usize) -> anyhow::Result<()> {
    scene.beats(frames.div_ceil(3))
}

/// 按标识找样板厂房。
pub(crate) fn hall(id: &str) -> Result<&'static Sample, String> {
    let found = mw_showcase::running_hall::ALL
        .into_iter()
        .find(|s| s.id == id);
    found.ok_or_else(|| format!("缺少样板厂房 {id}"))
}

pub(crate) fn build_hall(id: &str, dir: &Path) -> Result<(), String> {
    let sample = hall(id)?;
    create(dir, move |scene| sample.stage(scene))
}

pub(crate) fn build(hosted: Hosted, dir: &Path) -> Result<(), String> {
    create(dir, hosted.build)
}

/// 在 `dir` 建超平坦新世界，做完 `work` 后存档。
pub(crate) fn create(
    dir: &Path,
    work: impl FnOnce(&mut Scene<'_>) -> anyhow::Result<()> + Send + 'static,
) -> Result<(), String> {
    let made = mw_showcase::world::create(dir, mw_worldgen::FLAT_PRESET, work);
    made.map_err(|e| format!("{e:#}"))
}
