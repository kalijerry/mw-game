//! 与锁定的通用超分着色器共用 240 字节常量布局。只使用正向深度、低分辨率运动和单精度。
use wgpu::{util::DeviceExt, Buffer, BufferUsages, Device};
use wgpu_ffx::FsrDispatchInfo;

#[repr(C)]
#[derive(Default, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Constants {
    render: [u32; 2],
    previous_render: [u32; 2],
    display: [u32; 2],
    previous_display: [u32; 2],
    max_render: [u32; 2],
    max_display: [u32; 2],
    depth: [f32; 4],
    jitter: [f32; 2],
    previous_jitter: [f32; 2],
    motion: [f32; 2],
    scale: [f32; 2],
    cancel_jitter: [f32; 2],
    tan_half_fov: f32,
    phases: f32,
    delta: f32,
    exposure_ratio: f32,
    meters: f32,
    frame: f32,
    velocity: f32,
    reactivity: f32,
    change: f32,
    accumulation: f32,
    on_disocclusion: f32,
    padding: [u32; 3],
    auto_mask: [u32; 4],
    sharpness: [u32; 4],
    mask: [u32; 4],
    levels: u32,
    groups: u32,
    offset: [u32; 2],
    extent: [u32; 2],
    tail: [u32; 2],
}
const _: () = assert!(size_of::<Constants>() == 240);

impl Constants {
    pub fn update(&mut self, d: &Device, info: &FsrDispatchInfo, reset: bool) -> Buffer {
        let render = info.render_size;
        let display = info.upscale_size;
        let [w, h] = render;
        let aspect = w as f32 / h as f32;
        let angle = info.camera_fov_y * 0.5;
        let cot = angle.cos() / angle.sin();
        let q = info.camera_far / (info.camera_near - info.camera_far);
        *self = Self {
            render,
            display,
            max_render: render,
            max_display: display,
            previous_render: self.render,
            previous_display: self.display,
            depth: [
                -q,
                q * info.camera_near,
                (cot / aspect).recip(),
                cot.recip(),
            ],
            jitter: info.jitter_offset,
            previous_jitter: self.jitter,
            motion: std::array::from_fn(|n| info.motion_vector_scale[n] / render[n] as f32),
            scale: std::array::from_fn(|n| render[n] as f32 / display[n] as f32),
            tan_half_fov: (angle.tan() * aspect).atan().tan(),
            phases: wgpu_ffx::get_jitter_phase_count(w as i32, display[0] as i32) as f32,
            delta: (info.frame_time_delta * 0.001).clamp(0., 1.),
            exposure_ratio: 1.,
            meters: info.view_space_to_meters_factor,
            frame: if reset { 0. } else { self.frame + 1. },
            velocity: 1.,
            reactivity: 1.,
            change: 1.,
            accumulation: 1. / 3.,
            on_disocclusion: -1. / 3.,
            sharpness: [(2. * info.sharpness - 2.).exp2().to_bits(), 0, 0, 0],
            levels: w.max(h).ilog2().min(12),
            groups: w.div_ceil(64) * h.div_ceil(64),
            extent: render,
            ..Default::default()
        };
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("upscale parameters"),
            contents: bytemuck::bytes_of(self),
            usage: BufferUsages::UNIFORM,
        })
    }
}
