//! 打开体素渲染器，分两步：[`prepare`] 读贴图、上传、编译管线，可以放在别的线程上；
//! [`install`] 在窗口线程上换上建好的那份。

use super::fit;
use crate::block_colors::BlockColors;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{BuiltVoxels, Renderer, VoxelBuilder};
use mw_scene::voxel::environment::EnvironmentPack;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

type Pixels = (u32, Vec<Vec<u8>>);

/// 建好还没装上的一整套。
pub struct Prepared {
    voxels: BuiltVoxels,
    pub(crate) tiles: Option<(u64, mw_scene::delivery::materials::TileSet)>,
    log: Vec<String>,
    environment: EnvironmentPack,
    colors: BlockColors,
    crack: Option<Pixels>,
    breach: Option<(u32, Vec<u8>)>,
    /// 读贴图用时。
    pub tiles_took: Duration,
}

/// 渲染器用到的贴图和方块表从哪来。两次相同就用不着重建。
pub fn source(blocks: &[(String, [u16; 6])], named: &[(u16, String)]) -> u64 {
    let mut hash = DefaultHasher::new();
    crate::voxel_pack::stack_dirs().hash(&mut hash);
    crate::voxel_pack::chosen_size().hash(&mut hash);
    blocks.hash(&mut hash);
    named.hash(&mut hash);
    hash.finish()
}

/// 耗时的部分。分段记进录制，看得出时间花在哪。
pub fn prepare(
    builder: &VoxelBuilder,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    tier: Tier,
) -> Result<Prepared, String> {
    let start = Instant::now();
    let (set, log) =
        crate::probe::timed("load.tiles", || fit::fitting_tiles(builder, blocks, named));
    let tiles_took = start.elapsed();
    let colors = BlockColors::from_tiles(blocks, &set);
    let pack = crate::fast_raster::pack(tier);
    let key = source(blocks, named);
    let voxels =
        crate::probe::timed("load.renderer", || builder.build(&set, &pack))?.from_source(key);
    Ok(Prepared {
        voxels,
        tiles: Some((key, set)),
        log,
        environment: crate::voxel_pack::environment(),
        colors,
        crack: crate::voxel_pack::crack_textures(),
        breach: crate::voxel_pack::breach_texture(),
        tiles_took,
    })
}

/// 换上 [`prepare`] 的结果，返回要打印的日志。
pub fn install(gpu: &mut Renderer, made: Prepared) -> Result<Vec<String>, String> {
    let mut log = made.log;
    crate::block_colors::publish(made.colors);
    log.push(format!("着色器：{}", gpu.install_voxels(made.voxels)?));
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.environment = made.environment;
    }
    if let Some((size, layers)) = made.crack {
        if let Err(e) = gpu.set_crack_textures(size, &layers) {
            log.push(format!("裂纹贴图改用内置退路：{e}"));
        }
    }
    if let Some((size, pixels)) = made.breach {
        if let Err(e) = gpu.set_breach_texture(size, &pixels) {
            log.push(format!("漏风高亮贴图改用描边退路：{e}"));
        }
    }
    Ok(log)
}

/// 打开体素渲染器，当场等它建完。`tier` 不可用时渲染器自己会用最低档。
pub fn enable(
    gpu: &mut Renderer,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    tier: Tier,
) -> Result<Vec<String>, String> {
    let made = prepare(&gpu.voxel_builder(), blocks, named, tier)?;
    install(gpu, made)
}

/// 游戏中换光影档位，单项覆盖跟着换到新档。失败时画面仍是原来那档。
pub fn set_shaders(gpu: &mut Renderer, tier: Tier) -> Result<(), String> {
    let mut request = gpu.quality_request();
    request.tier = tier;
    gpu.set_shader_pack(&crate::fast_raster::pack(tier).fitted(&request))
}
