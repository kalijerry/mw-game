//! 超远视距：把加载范围之外的地形存成高度场，在显卡上逐像素追踪。
//!
//! 逐级最大值跳过空处的做法出自公开论文《Maximum mipmaps for fast, accurate, and scalable
//! dynamic height field rendering》（I3D 2008），代码自写。只画近处地形没画到的像素，
//! 所以不改近处画面。只依赖渲染器公开的 [`mw_graphics::effect`]；地形数据由桌面端喂入。
#![warn(missing_docs)]

mod coverage;
mod field;
mod mirror;
/// 高空地表的可见瓦片与细分优先级。
pub mod orbit;
mod pipeline;
mod rings;
mod textures;
mod tree;

mod aerial;
pub use aerial::Aerial;

pub use field::{Bed, Cell, Field, CELL, REACH, SIZE};
pub use pipeline::source;
pub use rings::{ring_center, RingSampler, Rings};
pub use textures::{SurfaceAtlas, SurfacePatch};
pub use tree::Tree;

use bytemuck::Zeroable;
use glam::Vec3;
use mirror::Mirrors;
use mw_graphics::effect::{
    FarSea, FrameInputs, GeometryInputs, MirrorView, SceneEffect, SceneInputs,
};
use pipeline::{Pipeline, Uniforms};
use std::cell::RefCell;
use std::rc::Rc;
use textures::Textures;
use wgpu::*;
mod group;

/// 画多远、多细、花多少。降档时改这里。
#[derive(Clone, Copy, Debug)]
pub struct Detail {
    /// 画到离中心多远（方块），超出只接着画海面。
    pub reach: f32,
    /// 0 在近处看得清一个个方块，1 起一律按 [`CELL`] 一格画。
    pub coarse: u32,
    /// 每个像素最多走几步。
    pub steps: u32,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            reach: REACH * 0.94,
            coarse: 0,
            steps: 320,
        }
    }
}

/// 不画倒影时水面高度填这个。
const ABSENT: f32 = -1e6;

/// 通道在渲染器里的名字，也是实验清单里的编号。
pub const ID: &str = "far-horizon";

/// 桌面端往里放东西：新算好的远景，以及开始追踪的距离和雾。
#[derive(Default)]
pub struct Inbox {
    /// 暂时关闭远景绘制，保留已上传资源。
    pub hidden: bool,
    /// 曲率、贴图、树木距离和日影；缺省沿用原画面。
    pub controls: Option<[f32; 4]>,
    /// 当前世界的方块图集。
    pub materials: Option<std::sync::Arc<SurfaceAtlas>>,
    /// 近中环本次交付的精细样本。
    pub surface: Option<SurfacePatch>,
    /// 全细节环半径与可见上限。
    pub range: Option<[f32; 3]>,
    /// 待上传的远景。
    pub field: Option<Field>,
    /// 新到的外层地形，缺席时沿用上次上传的一份。
    pub rings: Option<Rings>,
    /// 高空俯瞰的新页表与待上传的增量，缺席时沿用上一次。
    pub aerial: Option<Aerial>,
    /// 仅用于高空地表取景的离海高度，缺省时按实际距离投影。
    pub aerial_height: Option<f32>,
    /// 近处地形覆盖到的水平距离（方块）。
    pub near: f32,
    /// 海面高度，与近处画出来的水面相同。
    pub sea: f32,
    /// 近处地形往下覆盖到的高度，再低的地面由远景画；没有值表示一直到底。
    pub floor: Option<f32>,
    /// 雾起和雾满的距离，和近处地形一致。
    pub fog: [f32; 2],
    /// 画多远、多细。
    pub detail: Detail,
}

/// 与实现方共享的收件箱。
pub type Feed = Rc<RefCell<Inbox>>;

/// 这一帧画到哪里。
enum Target<'a> {
    /// 场景画完后叠在天空像素上，读场景深度。
    Over(&'a TextureView),
    /// 最高档画进场景通道。
    Scene,
}

/// 远景通道。
pub struct Horizon {
    feed: Feed,
    coverage: coverage::Coverage,
    textures: Textures,
    atlas: rings::Atlas,
    pages: aerial::Pages,
    uniforms: Buffer,
    pipeline: Option<Pipeline>,
    unsupported: Option<(u32, TextureFormat, bool)>,
    /// 最高档本帧备好的绑定组；有它时画进场景通道，不再事后叠加。
    ready: Option<BindGroup>,
    /// 最高档本帧的全局量，画倒影时只换相机。
    now: Uniforms,
    mirrors: Mirrors,
}

impl Horizon {
    /// 建贴图和缓冲。数据经 `feed` 送进来。
    pub fn new(device: &Device, feed: Feed) -> Self {
        Self {
            feed,
            coverage: coverage::Coverage::new(device),
            textures: Textures::new(device),
            atlas: rings::Atlas::new(device),
            pages: aerial::Pages::new(device),
            uniforms: device.create_buffer(&BufferDescriptor {
                label: Some("horizon frame"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pipeline: None,
            unsupported: None,
            ready: None,
            now: Uniforms::zeroed(),
            mirrors: Mirrors::default(),
        }
    }

    /// 上传远景、写全局量、备好管线和绑定组。没有数据时返回 `None`。
    fn bind(
        &mut self,
        device: &Device,
        queue: &Queue,
        frame: &FrameInputs,
        target: Target<'_>,
        light: [Vec3; 4],
    ) -> Option<BindGroup> {
        let mut inbox = self.feed.borrow_mut();
        if inbox.hidden {
            return None;
        }
        self.textures
            .update_surface(queue, inbox.materials.take(), inbox.surface.take());
        if let Some(field) = inbox.field.take() {
            self.textures.set(queue, &field);
        }
        if let Some(rings) = inbox.rings.take() {
            self.atlas.set(queue, rings);
        }
        if let Some(update) = inbox.aerial.take() {
            self.pages.set(device, queue, update);
        }
        let mut aerial = self.pages.uniform(frame.origin, inbox.sea, frame.eye.y);
        if aerial[3] > 0. {
            aerial[3] = inbox
                .aerial_height
                .unwrap_or(frame.eye.y - inbox.sea)
                .max(1.);
        }
        // 高空首批地表可以先于近处高度场送到。
        let rings = self.atlas.uniform(frame.origin, frame.eye.to_array());
        let (origin, top) = self
            .textures
            .loaded
            .or_else(|| (aerial[3] > 0. || rings[3] > 0.).then_some((frame.origin, ABSENT)))?;
        let on_top = matches!(target, Target::Scene);
        let key = (frame.samples, frame.format, on_top);
        if self.unsupported == Some(key) {
            return None;
        }
        let fits = |p: &Pipeline| {
            p.top == on_top && p.samples == frame.samples && p.format == frame.format
        };
        if !self.pipeline.as_ref().is_some_and(fits) {
            match mw_graphics::guarded(device, || {
                Pipeline::new(device, frame.samples, frame.format, on_top)
            }) {
                Ok(made) => self.pipeline = Some(made),
                Err(e) => {
                    eprintln!("超远视距管线不可用，已跳过：{e}");
                    self.unsupported = Some(key);
                    self.pipeline = None;
                    return None;
                }
            }
        }
        let p = self.pipeline.as_ref()?;
        let linear = frame.linear || frame.format.is_srgb();
        // 颜色写法：0 显示值，1 sRGB，2 场景亮度；最后一种只有轻量画法会写。
        let scene = frame.linear && frame.plain.is_some();
        let output = f32::from(u8::from(linear) + u8::from(scene));
        let mut light = light;
        // 叠加画的远景本来用不到这三项，轻量画法的光色放在这里。
        let plain = frame.plain.filter(|_| !on_top).map_or([[0.; 4]; 2], |p| {
            light[1..].copy_from_slice(&[p.sun, p.up, p.side]);
            [
                p.sky[0].extend(1.).to_array(),
                p.sky[1].extend(p.haze).to_array(),
            ]
        });
        let [toward, main, up, side] = light;
        // 保留已上传的窗口供恢复使用，停采时高度上界和片元都只读普通高度场。
        let (top, surface) = if inbox.surface_enabled() {
            (
                top.max(self.textures.surface_top()),
                self.textures.surface_uniform(frame.origin),
            )
        } else {
            (top, [0.; 4])
        };
        let uniforms = Uniforms {
            inv_eye_proj: frame.eye_proj.inverse().to_cols_array_2d(),
            eye: frame.eye.extend(inbox.near).to_array(),
            sun: toward.extend(frame.daylight).to_array(),
            field: [
                // 一格的四角是取样点，取样点在记录的格子正中。
                (origin[0] - frame.origin[0]) as f32 + CELL as f32 / 2.,
                (origin[1] - frame.origin[1]) as f32 + CELL as f32 / 2.,
                CELL as f32,
                top,
            ],
            fog: [inbox.fog[0], inbox.fog[1], output, 0.],
            eye_proj: frame.eye_proj.to_cols_array_2d(),
            sky_up: up.extend(frame.size[0] as f32).to_array(),
            sky_side: side.extend(frame.size[1] as f32).to_array(),
            main_light: main.extend(ABSENT).to_array(),
            rings,
            aerial,
            plain,
            covered: self.coverage.origin,
            controls: inbox.controls.unwrap_or([0., 0., 1e8, 1.]),
            surface,
            range: {
                let [fine, max, caves] = inbox.range.unwrap_or([1e8, 1e8, 0.]);
                [fine, max, caves, 0.]
            },
            detail: {
                let d = inbox.detail;
                let reach = d.reach.min(REACH * 0.98) / CELL as f32;
                let floor = inbox.floor.unwrap_or(-1e6);
                [reach, d.coarse as f32, d.steps as f32, floor]
            },
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.coverage.upload(queue);
        self.now = uniforms;
        Some(self.group(device, p, &self.uniforms, target))
    }
}
