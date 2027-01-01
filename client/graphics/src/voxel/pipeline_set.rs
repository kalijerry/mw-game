//! 随着色器包、颜色格式和采样数变化的一组管线。整组新建、整组替换，不碰区块网格和贴图，
//! 所以换着色器包或画面设置都不必重传世界。[`Layouts`] 可以复制到工作线程，在后台编译。
use super::clear::pipelines::{self as clear_pipelines, ClearPipelines};
use super::clouds::{cloud_pipeline, PACE, SHADE, SHEET};
use super::creatures::{CREATURES, JOINTS};
use super::deferred;
use super::mirror::FORMAT as MIRROR;
use super::pack::ShaderPack;
use super::parts::INSTANCES;
use super::ray_lamps;
use super::surface_array;
use super::water::pipelines::{self as water_pipelines, WaterPipelines};
use crate::pipeline::{Output, DEPTH};
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

mod build;

// 快速光栅只在这两种窗口或离屏格式下确定直写显示颜色。
fn color_constants(
    caps: super::pack::Caps,
    format: TextureFormat,
) -> &'static [(&'static str, f64)] {
    use TextureFormat::{Bgra8Unorm, Rgba8Unorm};
    if caps.fast_raster && matches!(format, Bgra8Unorm | Rgba8Unorm) {
        &[("direct_display", 1.)]
    } else {
        &[]
    }
}

/// 区块顶点的字段：位置、法线与贴图坐标、贴图编号与光照。
const ATTRIBUTES: [VertexAttribute; 3] =
    vertex_attr_array![0 => Float32x3, 1 => Uint8x4, 2 => Uint8x4];

/// 区块顶点缓冲的布局。
pub(crate) const VERTICES: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: VERTEX_BYTES as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
};

/// 一套着色器包在一种输出上的全部管线。
pub(crate) struct PipelineSet {
    /// 不透明区块。最高档写几何贴图，其余直接写颜色。
    pub opaque: RenderPipeline,
    /// 按几何贴图全屏打光，低档以上才有。
    pub light: Option<RenderPipeline>,
    pub(super) light_rays: Option<RenderPipeline>,
    /// 仅主视图符合静止命中复用条件时选用。
    pub light_hits: Option<RenderPipeline>,
    /// 会动的部件，目标与 `opaque` 相同。着色器包没有这个入口时不画。
    pub parts: Option<RenderPipeline>,
    /// 合批的生物，目标与 `opaque` 相同。只有内置的着色器会画。
    pub creatures: Option<RenderPipeline>,
    pub translucent: RenderPipeline,
    /// 水面，低档以上才有。它和 `clear` 一起代替 `translucent`。
    pub water: Option<WaterPipelines>,
    /// 冰和玻璃，低档以上才有。
    pub clear: Option<ClearPipelines>,
    pub sky: RenderPipeline,
    /// 近处的区块阴影，最高档把方块和草叶一起画。
    pub shadow: Option<RenderPipeline>,
    /// 最高档的动态模型不投叶簇与草片的影子，其他档复用区块管线。
    pub model_shadow: Option<RenderPipeline>,
    /// 往近处阴影图里补画会动的部件。
    pub part_shadow: Option<RenderPipeline>,
    /// 往近处阴影图里补画合批的生物。
    pub creature_shadow: Option<RenderPipeline>,
    /// 远处的区块阴影。
    pub far_shadow: Option<RenderPipeline>,
    /// 玻璃的边框当实心的画，目标与 `opaque` 相同。着色器包没有这个入口时不画。
    pub frames: Option<RenderPipeline>,
    /// 边框在近处阴影图里的影子，低档以上才有。
    pub frame_shadow: Option<RenderPipeline>,
    /// 阳光穿过玻璃后的颜色。
    pub stained: Option<RenderPipeline>,
    /// 画灯影，低档以上才有。
    pub lamp_shadow: Option<RenderPipeline>,
    /// 往灯影里补画合批的生物。
    pub lamp_creatures: Option<RenderPipeline>,
    /// 往灯影里补画机器部件。
    pub lamp_parts: Option<RenderPipeline>,
    /// 画云图，低档以上才有。
    pub clouds: Option<RenderPipeline>,
    /// 画云影图，低档以上才有。
    pub shade: Option<RenderPipeline>,
    /// 画环境贴图最清楚的一级，低档以上才有。
    pub mirror: Option<RenderPipeline>,
    /// 雾和光柱的两步，低档以上才有。
    pub air: Option<super::air::Pipelines>,
}

/// 各管线共用的绑定布局，与包和输出无关。
#[derive(Clone)]
pub(crate) struct Layouts {
    /// 第 0 组：全局量、镜头和天空。
    pub(super) globals: BindGroupLayout,
    sky: PipelineLayout,
    pub(super) base: PipelineLayout,
    /// 最高档画影子的，第 1 组多两张材质数组：要认出树叶。
    cast: PipelineLayout,
    shadowed: PipelineLayout,
    pub(super) shadow: BindGroupLayout,
    lighting: PipelineLayout,
    /// 轻量画法半透明方块的：第 3 组多了水下的画面和深度。
    wading: PipelineLayout,
    pub(super) wade: BindGroupLayout,
    /// 打光通道的，比 `lighting` 多一组灯影。
    pub(super) lit: PipelineLayout,
    pub(super) light_rays: Option<ray_lamps::Layout>,
    pub(super) lamps: super::lamp_maps::Layout,
    pub(super) stained: super::stained::Layout,
    pub(super) geometry: BindGroupLayout,
    pub(super) hit_fallback: Option<Buffer>,
    pub(super) reflection_depth: Option<deferred::reflection_depth::Layout>,
    /// 写几何贴图的管线，第 1 组多两张材质数组。
    solid: PipelineLayout,
    pub(super) surfaced: BindGroupLayout,
    wet: PipelineLayout,
    pub(super) water: BindGroupLayout,
    thick: PipelineLayout,
    pub(super) clear: BindGroupLayout,
    pub(super) air: super::air::Layout,
}

impl Layouts {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        tiles: &BindGroupLayout,
        origins: &BindGroupLayout,
        shadow: BindGroupLayout,
    ) -> Self {
        let layout = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let all = [Some(globals), Some(tiles), Some(origins), Some(&shadow)];
        let reflection_depth = deferred::reflection_depth::Layout::new(device);
        let geometry_layout =
            |hits| super::geometry_group::layout(device, reflection_depth.is_some(), hits);
        let hit_layout = super::hit_history::enabled(device)
            .then(|| crate::guarded(device, || geometry_layout(true)).ok())
            .flatten();
        let hit_fallback = hit_layout
            .as_ref()
            .and_then(|_| super::hit_history::buffer(device, [1, 1]));
        let geometry = hit_layout
            .filter(|_| hit_fallback.is_some())
            .unwrap_or_else(|| geometry_layout(false));
        let surfaced = surface_array::layout(device);
        let water = water_pipelines::layout(device);
        let wade = super::lite_water::layout(device);
        let clear = clear_pipelines::layout(device);
        let lamps = super::lamp_maps::Layout::new(device, globals, tiles, origins);
        Self {
            light_rays: ray_lamps::Layout::new(device, [globals, &geometry, &lamps.maps, &shadow]),
            lit: layout(&[
                Some(globals),
                Some(&geometry),
                Some(&lamps.maps),
                Some(&shadow),
            ]),
            lamps,
            stained: super::stained::Layout::new(device, globals, &surfaced),
            lighting: layout(&[Some(globals), Some(&geometry), None, Some(&shadow)]),
            air: super::air::Layout::new(device, globals, &geometry, &shadow),
            globals: globals.clone(),
            geometry,
            reflection_depth,
            hit_fallback,
            cast: layout(&[Some(globals), Some(&surfaced), Some(origins)]),
            solid: layout(&[Some(globals), Some(&surfaced), Some(origins), Some(&shadow)]),
            wet: layout(&[Some(globals), Some(tiles), Some(&water), Some(&shadow)]),
            water,
            wading: layout(&[Some(globals), Some(tiles), Some(origins), Some(&wade)]),
            wade,
            thick: layout(&[Some(globals), Some(&surfaced), Some(&clear), Some(&shadow)]),
            surfaced,
            clear,
            sky: layout(&all[..1]),
            base: layout(&all[..3]),
            shadowed: layout(&all),
            shadow,
        }
    }
}
