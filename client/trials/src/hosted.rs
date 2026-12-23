//! 经本地服务器布景的场景（#3733）：建超平坦新世界，摆好后存档。
//!
//! 服务端的世界里不带玩家位置和时刻，这两样由进场指令补上。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec, Scene,
};
use mw_showcase::running_hall::Sample;
use mw_world::{coord, ChunkPos, Coord};
use mw_worldgen::FLAT_SURFACE;
use std::ops::RangeInclusive;
use std::path::Path;

/// 地面最上面一层实心方块的 y。
const GROUND: i32 = FLAT_SURFACE as i32;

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
        let feet = [x as f32 + 0.5, GROUND as f32 + 1.05, z as f32 + 0.5];
        Self {
            build,
            feet,
            sweep: false,
        }
    }
}

/// 场景坐标：以出生点为原点，y 相对地面。
pub(crate) fn at(x: i32, y: i32, z: i32) -> [Coord; 3] {
    [coord(x), coord(GROUND + y), coord(z)]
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
fn create(
    dir: &Path,
    work: impl FnOnce(&mut Scene<'_>) -> anyhow::Result<()> + Send + 'static,
) -> Result<(), String> {
    let spec = NewWorldSpec {
        preset: mw_worldgen::FLAT_PRESET.into(),
        ..NewWorldSpec::new(1)
    };
    create_world_with(dir, &spec).map_err(fail)?;
    // 布景时没有玩家进服，这个身份只用来开服。
    let origin = [ChunkPos::new(0, 0, 0)].into();
    let grants = AuthorityGrants::for_owner(&[0; 32], "trial", origin).map_err(fail)?;
    let service = AuthorityService::open(AuthorityConfig::from_saved(dir, grants)).map_err(fail)?;
    let out = service
        .stage(work)
        .and_then(|()| service.save_at_boundary(dir));
    service.close();
    out.map_err(fail)
}

fn fail(e: anyhow::Error) -> String {
    format!("{e:#}")
}
