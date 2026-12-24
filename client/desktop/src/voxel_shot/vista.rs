//! 光影验收景观的截图：载入 `mw-showcase --vista` 生成的存档，按景观自带的机位拍一张。
//!
//! 存档目录名就是景观标识。`MW_SIZE=宽x高` 改画面大小，默认 1920x1080。
//! `MW_UPSCALE=own:67` 用自研的时域放大、每边按 67% 绘制，`general` 是通用的，比例 100 只抗锯齿；
//! `ai` 和 `ai:50` 都是实验性两倍超分；不支持插帧，遇到算法回退时拒绝出图。
//! 逗号隔开几种就各拍一遍，文件名后面加上算法和比例。
//! `MW_STEPS=24` 先平移加转头走这么多帧再到机位，最后四帧各存一张（`路径-3.png` 到 `路径-0.png`），看移动时的画质；
//! 站定后再拍 `路径.png`。`MW_TURN=3` 改成每帧转 3 度。
//! `MW_FILM=200:60` 连拍 200 帧、每秒 60 帧，时间照常走，存成 `路径-000.png` 起；后面再接四项是每秒前进几格、转几度、比机位高几格、每秒低头几度；`MW_SWAP=x,y,z,方块名,第几秒` 拍到半路换一格方块；`MW_FUSE=x,y,z:速度` 开拍时点着那里的炸药。
//! `MW_SELF=4` 连拍时带上第一人称的自己：从机位往前 4 格开始，前四秒左右走，之后挥镐，看倒影里的动作。
//! `MW_GI=0` 关掉全局光照，`MW_GI=射线数:步数:缩小倍数` 换细致程度；
//! `MW_TRACE=0` 关掉体素光追，`MW_TRACE=96:2:2` 走 96 步、倒影每像素两条射线、两盏没有阴影图的灯查遮挡。
//! `MW_MIRROR=1` 或方块名在机位四周搭一个倒影对照用的小院，`MW_MIRROR=lamps` 搭一间灯很多的暗屋。
//! `MW_LIFTOFF=4` 先让世界运转到有火箭离台升空了这么多秒（最多五分钟）。
//! `MW_CARTS=3` 先让世界接着运转，等厂房里同时有这么多辆搬运车在跑（最多一分钟）。
//! `MW_FRAMEGEN=1` 走动时同时插帧：`路径-3-made.png` 是推算的画面，`路径-3-true.png` 是那一刻真正画出来的。
//! 启用 `reconstruction` 后，`MW_VISTA_PAIRS=目录` 改为导出验收序列，要求高档、光晕和至少两帧。

use super::{stage::Stage, view};
use glam::Vec3;
use mw_graphics::grid::Tracing;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{Quality, Renderer};
use mw_play::{Vista, VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_radiance::Detail;
use mw_scene::scene::Cube;
use mw_scene::voxel::{mood::Mood, rain::RainCover};
use mw_stream::{LodRing, StreamConfig};
use quality::{quality, Shot};
use std::path::Path;
use std::time::{Duration, Instant};
pub use take::tagged;
use take::{camera, take};

mod film;
#[cfg(feature = "factory")]
mod liftoff;
mod myself;
#[cfg(feature = "reconstruction")]
mod pairs;
#[cfg(feature = "reconstruction")]
pub(super) use pairs::check_dispatch;
mod quality;
mod shoot_ops;
mod take;
#[cfg(feature = "factory")]
use shoot_ops::carts;
#[cfg(not(feature = "factory"))]
use shoot_ops::carts;
pub use shoot_ops::shoot;

/// 等区块加载完的上限；视距比平常远得多。
const LOAD_LIMIT: Duration = Duration::from_secs(900);
/// 连续这么多帧没有新网格才算加载完。
const CALM: u32 = 30;
/// 一辆搬运车画成几块。
const PER_CART: usize = 5;
/// 能不能淋到雨每帧只算几行，拍之前先把一圈都算完。
const RAIN_WARM: usize = 8;

fn size() -> Result<[u32; 2], String> {
    let Ok(text) = std::env::var("MW_SIZE") else {
        return Ok([1920, 1080]);
    };
    text.split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or_else(|| format!("MW_SIZE 的格式应为 宽x高：{text}"))
}

/// `MW_GI=射线数:步数:缩小倍数`，后两个可以不写；射线数 0 关掉，不设用默认。
fn global_light() -> Option<Option<Detail>> {
    let text = std::env::var("MW_GI").ok()?;
    let mut parts = text.split(':').map(|v| v.parse().ok());
    let mut next = |usual| parts.next().flatten().unwrap_or(usual);
    let usual = Detail::default();
    let detail = Detail {
        rays: next(usual.rays),
        steps: next(usual.steps),
        shrink: next(usual.shrink),
    };
    Some((detail.rays > 0).then_some(detail))
}

/// `MW_TRACE=步数:射线数:灯数`，步数 0 关掉，后两个可以不写；不设用默认。
fn tracing() -> Option<Tracing> {
    let text = std::env::var("MW_TRACE").ok()?;
    let mut parts = text.split(':').map(|part| part.parse::<u32>().ok());
    let usual = Tracing::default();
    Some(Tracing {
        steps: parts.next()??,
        rays: parts.next().flatten().unwrap_or(usual.rays),
        lamps: parts.next().flatten().unwrap_or(usual.lamps),
        ..usual
    })
}

/// 定住玩家和时刻，直到视距内的区块都画得出来。
fn load(stage: &mut Stage, gpu: &mut Renderer, at: &VistaView) -> Result<(), String> {
    let deadline = Instant::now() + LOAD_LIMIT;
    let (mut calm, mut arrived) = (0, 0);
    while calm < CALM {
        if Instant::now() > deadline {
            return Err("景观迟迟没有加载完".into());
        }
        let mut out = stage.frame(1. / 60.);
        let now = stage.arrived();
        let arriving = std::mem::replace(&mut arrived, now) != now;
        let game = stage.game();
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = arriving
            || s.generating + s.meshing + s.lighting > 0
            || !out.meshes.is_empty()
            || crate::voxel_grid::busy();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
    // 挑光照时临时换个时刻看，不改机位。
    let hours = std::env::var("MW_HOURS").ok().and_then(|v| v.parse().ok());
    stage.sky(hours.unwrap_or(at.hours), at.weather)
}

pub fn run(path: &Path, world: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let slug = world.file_name().unwrap_or_default().to_string_lossy();
    let vista = Vista::ALL
        .into_iter()
        .find(|v| v.slug() == slug)
        .ok_or_else(|| format!("{} 不是景观存档", world.display()))?;
    if !world.is_dir() {
        return Err(format!("没有存档目录 {}", world.display()));
    }
    let world = World::Saved(world);
    shoot(path, world, &vista.view(), false, compat, tier)
}

/// 在哪个世界里拍。
#[derive(Clone, Copy)]
pub enum World<'a> {
    /// 载入这个目录里的存档。
    Saved(&'a Path),
    /// 按种子新开一个，不存盘。
    New(i64),
}
