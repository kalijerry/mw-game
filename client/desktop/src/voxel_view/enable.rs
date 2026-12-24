//! 打开体素渲染器，分两步：[`prepare`] 读贴图、上传、编译管线，可以放在别的线程上；
//! [`install`] 在窗口线程上换上建好的那份。

use super::fit;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::{BuiltVoxels, Renderer, VoxelBuilder};
use mw_scene::voxel::environment::EnvironmentPack;

type Pixels = (u32, Vec<Vec<u8>>);

/// 建好还没装上的一整套。
pub struct Prepared {
    voxels: BuiltVoxels,
    log: Vec<String>,
    environment: EnvironmentPack,
    crack: Option<Pixels>,
    breach: Option<(u32, Vec<u8>)>,
}

/// 耗时的部分。分段记进录制，看得出时间花在哪。
pub fn prepare(
    builder: &VoxelBuilder,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    tier: Tier,
) -> Result<Prepared, String> {
    let (set, log) =
        crate::probe::timed("load.tiles", || fit::fitting_tiles(builder, blocks, named));
    crate::block_colors::publish(crate::block_colors::BlockColors::from_tiles(blocks, &set));
    let pack = ShaderPack::load(None, tier);
    let voxels = crate::probe::timed("load.renderer", || builder.build(&set, &pack))?;
    Ok(Prepared {
        voxels,
        log,
        environment: crate::voxel_pack::environment(),
        crack: crate::voxel_pack::crack_textures(),
        breach: crate::voxel_pack::breach_texture(),
    })
}

/// 换上 [`prepare`] 的结果，返回要打印的日志。
pub fn install(gpu: &mut Renderer, made: Prepared) -> Result<Vec<String>, String> {
    let mut log = made.log;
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
