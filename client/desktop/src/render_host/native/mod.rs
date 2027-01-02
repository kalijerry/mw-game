//! 可选本机渲染宿主。窗口和输入仍归桌面端，设备、图像、传输与回收归本机库。
mod abi;
mod budget;
mod camera;
mod canvas;
mod cracks;
mod draw;
mod geometry;
mod host;
mod layout;
mod lighting;
mod materials;
mod metrics;
mod objects;
#[cfg(feature = "factory")]
pub(crate) mod offline;
mod pack;
mod page;
mod pool;
#[cfg(feature = "factory")]
pub(crate) mod replay;
mod scene;
mod shots;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_pack;
#[cfg(test)]
mod tests_pack_bench;
#[cfg(all(test, feature = "factory"))]
mod walk;
mod world;

use super::{
    HostCapabilities, HostDrawTimes, HostPassTime, HostVoxelStats, RenderHost, WindowDraw,
};
use abi::{Device, Reply};
use canvas::Canvas;
use mw_scene::{
    delivery::{materials::TileSet, Picture},
    scene::Frame,
};
use mw_telemetry::GpuInfo;
use objects::Draws;
use shots::Shots;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use world::World;

pub(crate) struct Native {
    device: Device,
    // 设备先释放，随后才能清理上次运行标记。
    lighting: Option<lighting::Lighting>,
    window: Option<Arc<Window>>,
    reply: Reply,
    flags: u32,
    eyes: u32,
    layout: layout::Layout,
    ipd: f32,
    size: [u32; 2],
    overridden: bool,
    info: GpuInfo,
    tiles: Option<(u64, TileSet)>,
    pending_tiles: Vec<u32>,
    world: World,
    draws: Draws,
    canvas: Canvas,
    shots: Shots,
    day: f32,
    fixed_sky: Option<mw_scene::voxel::mood::Mood>,
    immersed: f32,
    water: Option<mw_scene::voxel::submerged::Submerged>,
    fog: [f32; 2],
    times: HostDrawTimes,
    metrics: metrics::Metrics,
    problem: Option<String>,
    delivered: bool,
    last_eye: glam::DVec3,
    drained_this_frame: bool,
}

fn handle(window: Option<&Window>) -> Result<u64, String> {
    let Some(w) = window else {
        return Ok(0);
    };
    match w.window_handle().map_err(|e| e.to_string())?.as_raw() {
        RawWindowHandle::Win32(h) => Ok(h.hwnd.get() as u64),
        _ => Err("需要桌面窗口句柄".into()),
    }
}

impl Native {
    pub(crate) fn new(
        window: Option<Arc<Window>>,
        size: [u32; 2],
        vsync: bool,
        overridden: bool,
    ) -> Result<Self, String> {
        let enabled = |name| std::env::var(name).as_deref() == Ok("1");
        let eyes = if enabled("MW_NATIVE_STEREO") { 2 } else { 1 };
        let flags = u32::from(vsync)
            | (u32::from(enabled("MW_NATIVE_VALIDATE")) * 2)
            | ((eyes - 1) * 4)
            | (u32::from(enabled("MW_NATIVE_COUNTERS")) * 8)
            | (u32::from(enabled("MW_NATIVE_SAMPLE")) * 16);
        let hwnd = handle(window.as_deref())?;
        let mask = camera::mask(size, eyes);
        let (device, reply, lighting) = if window.is_some() {
            let (device, reply, catalog) =
                lighting::Lighting::start(hwnd, size, flags & !16, &mask)?;
            (device, reply, Some(catalog))
        } else {
            let (device, reply) = Device::open(hwnd, size, flags, &mask)?;
            (device, reply, None)
        };
        let info = GpuInfo {
            name: reply.message(),
            vendor_id: reply.vendor,
            device_id: reply.device,
            device_type: "other".into(),
            backend: "native-vulkan".into(),
            driver: format!("{:#x}", reply.driver),
            driver_info: "Vulkan 1.4".into(),
            limits: vec![
                ("views".into(), eyes.to_string()),
                ("tile".into(), "16".into()),
            ],
        };
        crate::diag::log(
            mw_telemetry::Level::Info,
            "render_host",
            &format!("本机管线已启用，{}，视图数 {eyes}", info.name),
        );
        Ok(Self {
            layout: layout::Layout::new(
                eyes,
                std::env::var("MW_NATIVE_MASK").as_deref() == Ok("lens"),
            ),
            device,
            lighting,
            window,
            reply,
            flags: if hwnd != 0 { flags & !16 } else { flags },
            eyes,
            ipd: camera::ipd(),
            size: reply.size,
            overridden,
            info,
            tiles: None,
            pending_tiles: vec![8, 1, 0, 0, 0, 0, 0, 0, 0xffffffff],
            world: World::from_env(),
            draws: Draws::default(),
            canvas: Canvas::default(),
            shots: Shots::default(),
            day: 0.5,
            fixed_sky: None,
            immersed: 0.,
            water: None,
            fog: [90., 180.],
            times: HostDrawTimes::default(),
            metrics: metrics::Metrics::new()?,
            problem: None,
            delivered: false,
            last_eye: glam::DVec3::ZERO,
            drained_this_frame: false,
        })
    }

    fn eye_size(&self) -> [u32; 2] {
        [(self.size[0] / self.eyes).max(1), self.size[1].max(1)]
    }
    fn change_size(&mut self, size: [u32; 2]) -> Result<(), String> {
        self.reply = self.device.resize(
            handle(self.window.as_deref())?,
            size,
            self.flags,
            &camera::mask(size, self.eyes),
        )?;
        self.size = self.reply.size;
        Ok(())
    }
    fn rebuild(&mut self, window: Option<Arc<Window>>, size: [u32; 2]) -> Result<(), String> {
        let hwnd = handle(window.as_deref())?;
        let mask = camera::mask(size, self.eyes);
        let reply = if let Some(l) = self.lighting.as_mut() {
            l.resume(&mut self.device, hwnd, size, self.flags, &mask)?
        } else {
            let (device, reply) = Device::open(hwnd, size, self.flags, &mask)?;
            self.device = device;
            reply
        };
        self.window = window;
        self.reply = reply;
        self.size = reply.size;
        self.reset_scene()
    }
    fn reset_scene(&mut self) -> Result<(), String> {
        self.shots.cancel("设备重建前截图未完成");
        self.delivered = false;
        self.pending_tiles = vec![8, 1, 0, 0, 0, 0, 0, 0, 0xffffffff];
        self.world = World::from_env();
        self.draws = Draws::default();
        self.canvas.restore();
        if let Some((_, set)) = &self.tiles {
            self.pending_tiles = materials::build(set, &cracks::textures(set.layers.len()))?;
        }
        self.problem = None;
        self.drained_this_frame = false;
        Ok(())
    }
}
