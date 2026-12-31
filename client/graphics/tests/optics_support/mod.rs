//! 高级镜头测试的合成输入：直接驱动 `LensRack`，读回叠加光。
#![allow(dead_code, unused_imports)]
use glam::{Mat4, Vec3};
use mw_graphics::effect::FrameInputs;
use mw_graphics::lens::{LensGpu, LensInputs, LensRack, LensSettings, SkySource};
use mw_graphics::optics::Optics;
use wgpu::*;

mod gpu;
pub use gpu::{depth_texture, half, read, unhalf};

/// 一张线性光图。
#[derive(Clone)]
pub struct Image {
    pub size: [u32; 2],
    pub data: Vec<[f32; 3]>,
}

impl Image {
    pub fn new(size: [u32; 2], fill: [f32; 3]) -> Self {
        let data = vec![fill; (size[0] * size[1]) as usize];
        Self { size, data }
    }

    /// 按画面比例画一个实心圆：位置是 0 到 1，半径以画面高为 1。
    pub fn disc(&mut self, at: [f32; 2], radius: f32, color: [f32; 3]) {
        let [w, h] = self.size.map(|v| v as f32);
        for (i, px) in self.data.iter_mut().enumerate() {
            let x = (i as u32 % self.size[0]) as f32 + 0.5;
            let y = (i as u32 / self.size[0]) as f32 + 0.5;
            if (x - at[0] * w).hypot(y - at[1] * h) <= radius * h {
                *px = color;
            }
        }
    }

    pub fn at(&self, uv: [f32; 2]) -> [f32; 3] {
        let x = ((uv[0] * self.size[0] as f32) as u32).min(self.size[0] - 1);
        let y = ((uv[1] * self.size[1] as f32) as u32).min(self.size[1] - 1);
        self.data[(y * self.size[0] + x) as usize]
    }

    /// 全图每个像素三通道之和的平均。
    pub fn mean(&self) -> f32 {
        let sum: f64 = self.data.iter().flatten().map(|v| f64::from(*v)).sum();
        (sum / self.data.len() as f64) as f32
    }

    pub fn is_black(&self) -> bool {
        self.data.iter().flatten().all(|v| *v == 0.)
    }
}

/// 一帧场景。`walls` 是挡住天空的矩形（左、上、右、下，0 到 1）。
#[derive(Clone)]
pub struct Scene {
    pub color: Image,
    pub walls: Vec<[f32; 4]>,
    pub sky: [SkySource; 2],
    pub exposure: Option<f32>,
    pub depth: bool,
}

pub const NO_SOURCE: SkySource = SkySource {
    at: None,
    radius: 0.,
    color: [0.; 3],
};

impl Scene {
    pub fn dark(size: [u32; 2]) -> Self {
        Self {
            color: Image::new(size, [0.; 3]),
            walls: Vec::new(),
            sky: [NO_SOURCE; 2],
            exposure: Some(1.),
            depth: true,
        }
    }

    pub fn sun(mut self, at: [f32; 2], color: [f32; 3]) -> Self {
        self.sky[0] = SkySource {
            at: Some(at),
            radius: 0.03,
            color,
        };
        self
    }

    pub fn lamp(mut self, at: [f32; 2], color: [f32; 3]) -> Self {
        self.color.disc(at, 0.03, color);
        self
    }
}

/// 全部八项都开到 `v`。
pub fn all(v: f32) -> Optics {
    Optics {
        flare: v,
        ghosts: v,
        light_spots: v,
        starburst: v,
        halo: v,
        dirt: v,
        haze_glare: v,
        point_spread: v,
    }
}

pub struct Rig {
    pub device: Device,
    pub queue: Queue,
    pub rack: LensRack,
}

impl Rig {
    /// 没有离屏设备时返回 `None`。
    pub fn new(features: Features) -> Option<Self> {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
        let Ok(adapter) = adapter else {
            eprintln!("跳过：没有离屏设备");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            required_features: features & adapter.features(),
            ..Default::default()
        }))
        .ok()?;
        let mut rack = LensRack::default();
        for (slot, pass) in mw_graphics::optics::passes(&device) {
            rack.install(slot, pass);
        }
        Some(Self {
            device,
            queue,
            rack,
        })
    }

    /// 新装一遍通道，丢掉上一帧记下的东西。
    pub fn reset(&mut self) {
        for (slot, pass) in mw_graphics::optics::passes(&self.device) {
            self.rack.install(slot, pass);
        }
    }

    /// 跑一帧，返回叠加光；这一帧没东西可画时为 `None`。
    pub fn frame(&mut self, scene: &Scene, optics: Optics, delta_ms: f32) -> Option<Image> {
        let settings = LensSettings {
            optics,
            ..LensSettings::default()
        };
        self.frame_with(scene, settings, delta_ms)
    }

    pub fn frame_with(
        &mut self,
        scene: &Scene,
        settings: LensSettings,
        delta_ms: f32,
    ) -> Option<Image> {
        let size = scene.color.size;
        let color = gpu::color_texture(self, size, &scene.color.data);
        let depth = depth_texture(self, size, &scene.walls);
        let exposure = scene.exposure.map(|e| gpu::exposure_texture(self, e));
        let inputs = LensInputs {
            frame: FrameInputs {
                format: TextureFormat::Rgba16Float,
                linear: true,
                samples: 1,
                size,
                eye_proj: Mat4::IDENTITY,
                eye: Vec3::ZERO,
                origin: [0; 2],
                sun: Vec3::Y,
                daylight: 1.,
                plain: None,
            },
            delta_ms,
            settings,
            color: Some(&color),
            depth: scene.depth.then_some(&depth),
            exposure: exposure.as_ref(),
            sky: scene.sky,
            visibility: None,
            highlights: None,
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut gpu = LensGpu {
            device: &self.device,
            queue: &self.queue,
            encoder: &mut encoder,
        };
        let light = self.rack.run(&mut gpu, inputs).light;
        self.queue.submit([encoder.finish()]);
        light.map(|view| read(self, view.texture()))
    }
}
