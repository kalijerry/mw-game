//! 离线单精度模型：逐分支对照基线与改后 `reflection.wgsl` 的返回值、反应标记和取样计数。

pub const SEEK_FAR: f32 = 48.0;
pub const GRAZE: f32 = 1.6;
pub const SEEK_ROUGH: f32 = 0.42;
pub const SOAKED_SEEK: f32 = 0.75;
pub const BRUSHED: f32 = 0.18;
pub const MIRROR_FRESH: f32 = 0.54;
pub const MATTE: f32 = 0.35;
pub const BLUNT: f32 = 0.4;
pub const FAINT: f32 = 0.002;
pub const PLAIN_GLOW: f32 = 2.4;

#[derive(Clone, Copy, Default, Debug)]
pub struct Counts {
    pub skipped: u64,
    pub depth: u64,
    pub light: u64,
    pub shape: u64,
    pub albedo: u64,
    pub material: u64,
    pub mirror_map: u64,
    pub cloud_steps: u64,
    pub on_mover: u64,
    pub mover_ahead: u64,
    pub gloss: u64,
    pub scattered: u64,
}

impl Counts {
    pub fn total_tex(&self) -> u64 {
        self.depth + self.light + self.shape + self.albedo + self.material + self.mirror_map
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PixelData {
    pub depth: f32,
    pub lit: [f32; 4],
    pub shape: [f32; 4],
    pub albedo: [f32; 3],
    pub mat: [f32; 4],
    pub is_mover: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub hiz: bool,
    pub seek_steps: i32,
    pub soaked_rays: i32,
    pub soaked_ground: f32,
    pub tracing_steps: f32,
    pub tracing_rough: f32,
    pub planar_z: f32,
    pub has_movers: bool,
    pub mover_hit_t: Option<f32>,
    pub mover_brushed: bool,
    pub trace_found: f32,
    pub trace_open: f32,
    pub trace_light: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct RayIn {
    pub rough: f32,
    pub metal: f32,
    pub thin: f32,
    pub sky: f32,
    pub ao: f32,
    pub ray_y: f32,
    pub from_z: f32,
    pub dir_z: f32,
    pub screen_u: f32,
    pub screen_du: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    pub color: [f32; 3],
    pub mirror_wary: f32,
    pub counts: Counts,
}

pub struct Buffer {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<PixelData>,
}

impl Buffer {
    pub(super) fn at(&self, p: [i32; 2]) -> PixelData {
        self.pixels[(p[1] * self.w + p[0]) as usize]
    }
}

fn clamp(x: f32, a: f32, b: f32) -> f32 {
    x.max(a).min(b)
}

pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

pub(super) fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

pub(super) fn project(r: &RayIn, dist: f32) -> [f32; 3] {
    let z = r.from_z + r.dir_z * dist;
    let u = r.screen_u + r.screen_du * dist;
    [u, 0.5, z]
}

pub(super) fn clamp_px(buf: &Buffer, uv: [f32; 2]) -> [i32; 2] {
    let x = ((uv[0] * buf.w as f32) as i32).clamp(0, buf.w - 1);
    let y = ((uv[1] * buf.h as f32) as i32).clamp(0, buf.h - 1);
    [x, y]
}

pub(super) fn lit_at(
    buf: &Buffer,
    p: [i32; 2],
    lit: [f32; 4],
    mut shape: [f32; 4],
    optimized: bool,
    c: &mut Counts,
) -> [f32; 3] {
    let px = buf.at(p);
    c.albedo += 1;
    let raw = px.albedo;
    if optimized && raw == [0.0; 3] {
        return [0.0; 3];
    }
    if lit[3] > 0.0 {
        c.shape += 1;
        shape = px.shape;
    }
    let col = raw.map(|v| v.powf(2.2));
    c.material += 1;
    let mat = px.mat;
    if lit[3] > 0.0 && smoothstep(0.96, 0.99, mat[0]) > 0.5 {
        return col.map(|v| v * (0.3 + lit[0] * shape[2]));
    }
    let glow = (lit[2] * lit[2] * 64.0).min(PLAIN_GLOW);
    if mat[1] > 0.5 {
        let sky_w = lit[0] * lit[0] * shape[2];
        let around = [
            0.05 + lit[1] * 0.4,
            0.04 + lit[1] * 0.25,
            0.03 + lit[1] * 0.1,
        ];
        let env = if optimized && sky_w == 0.0 {
            around
        } else {
            c.mirror_map += 1;
            mix3(around, [0.3, 0.45, 0.7], sky_w)
        };
        return [0, 1, 2].map(|i| (col[i] * 1.7).min(1.0) * env[i] + col[i] * glow);
    }
    let recv = 0.05 + lit[0] * 0.6 + lit[1] * 0.5 + glow;
    col.map(|v| v * recv)
}
