//! 目标分辨率无抖动双通道运动真值（`motion_gt.rg16f`）导出与几何光栅化。
//! 坐标、正负号、单位、深度方向与 `mw-graphics` 运动通道一致：
//! 当前指向上一帧，按输出宽高归一化，`+x` 表示上一帧在右侧，`+y` 表示上一帧在下方，
//! 深度为 `[0, 1]`（近 0 远 1），首帧及相机跳切标记失效并写入有限零向量。

use glam::{DMat4, DVec3, DVec4, Vec3};
use half::f16;
use mw_graphics::voxel::textures::TileSet;
use mw_scene::scene::Frame;
use mw_scene::voxel::{vertex, ChunkMesh};
use serde_json::{json, Value};

mod raster;
#[cfg(test)]
mod tests;
mod triangle;

/// 相机单帧位移超过该距离（格）即视为跳切，与 `mw_graphics::view::JUMP` 一致。
pub(crate) const CUT_DISTANCE: f64 = 8.0;
/// 动态物体单帧位移超过该距离（格）即放弃物体速度，与 `motion.wgsl::LEAP` 一致。
pub(crate) const LEAP_DISTANCE: f64 = 4.0;
/// 不透明镂空材质的透明度阈值（对应着色器 `tex.a < 0.5`）。
pub(crate) const CUTOUT_ALPHA: u8 = 128;
/// 玻璃实心边框的透明度阈值（对应着色器 `tex.a < 0.9`）。
pub(crate) const GLASS_RIM_ALPHA: u8 = 230;
/// 每区块边长（格）。
const CHUNK_BLOCKS: f64 = 16.0;
/// 草叶摆动的空间频率（与 `motion.wgsl::WAVES` 一致，每 4096 格整数个周期）。
const WAVES: [f32; 2] = [
    587.0 * (std::f32::consts::TAU / 4096.0),
    521.0 * (std::f32::consts::TAU / 4096.0),
];

/// 一帧无抖动相机参数，全部投影矩阵以视点为原点在双精度中构造。
#[derive(Clone, Copy, Debug)]
pub(crate) struct CameraView {
    /// 世界坐标视点（64 位浮点，避免远离原点时丢失精度）。
    pub eye: DVec3,
    /// 前向单位方向。
    pub forward: Vec3,
    /// 上方向。
    pub up: Vec3,
    /// 垂直视野（弧度）。
    pub fovy: f32,
    /// 近裁剪面（格）。
    pub near: f32,
    /// 远裁剪面（格）。
    pub far: f32,
    /// 场景动画时间（秒），与风动和动态物体采样时刻一致。
    pub seconds: f32,
    /// 本帧是否显式重置历史（首帧或外层声明的切镜头）。
    pub reset: bool,
}

impl CameraView {
    /// 从渲染帧与时域采集回报的真实投影参数构建视图。
    pub(crate) fn from_frame(
        frame: &Frame<'_>,
        near: f32,
        far: f32,
        fovy: f32,
        reset: bool,
    ) -> Self {
        Self {
            eye: frame.eye,
            forward: frame.forward,
            up: frame.up,
            fovy,
            near,
            far,
            seconds: frame.seconds,
            reset,
        }
    }

    fn validate(&self) -> Result<(), String> {
        let valid_vec = |v: Vec3| v.is_finite() && v.length_squared() > 1e-12;
        let ok = self.eye.is_finite()
            && valid_vec(self.forward)
            && valid_vec(self.up)
            && (0.0..std::f32::consts::PI).contains(&self.fovy)
            && self.fovy > 0.0
            && self.near.is_finite()
            && self.far.is_finite()
            && 0.0 < self.near
            && self.near < self.far
            && self.seconds.is_finite();
        if !ok {
            return Err("motion_gt 相机参数无效".into());
        }
        Ok(())
    }

    /// 以视点为原点的双精度视图投影矩阵（`wgpu` 右手系，`z` 范围 `[0, 1]`）。
    pub(crate) fn relative(&self, display: [u32; 2]) -> DMat4 {
        let aspect = display[0] as f64 / display[1] as f64;
        DMat4::perspective_rh(
            f64::from(self.fovy),
            aspect,
            f64::from(self.near),
            f64::from(self.far),
        ) * DMat4::look_to_rh(DVec3::ZERO, self.forward.as_dvec3(), self.up.as_dvec3())
    }
}

/// 单帧高清无抖动运动真值及其有效状态。
#[derive(Debug)]
pub(crate) struct MotionGtFrame {
    /// 紧密排列的小端 `Rg16Float` 字节流（`display[0] * display[1] * 4` 字节）。
    pub bytes: Vec<u8>,
    /// 本帧运动向量是否可用于监督；首帧或切镜头时为 `false`。
    pub valid: bool,
    /// 本帧是否触发首帧重置或相机跳切。
    pub cut: bool,
    /// 失效原因：`first_frame`、`camera_cut` 或 `None`。
    pub invalid_reason: Option<&'static str>,
}

/// 与 `motion.wgsl::swung` 逐项一致的风动顶点位移。
pub(crate) fn swung(at: Vec3, t: f32) -> Vec3 {
    let mut p = at;
    p.x += (t * 1.7 + p.z * WAVES[0] + p.y).sin() * 0.04;
    p.z += (t * 1.3 + p.x * WAVES[1]).cos() * 0.04;
    p
}

/// 对静态区块顶点施加风动偏移（火苗与刚性方块保持原位）。
pub(crate) fn displaced(at: Vec3, flags: u8, t: f32) -> Vec3 {
    if flags & vertex::flags::SWAY != 0 {
        swung(at, t)
    } else {
        at
    }
}

/// 写入 `manifest.json` 的 `motion_gt_spec` 约定说明。
pub(crate) fn spec_json(display: [u32; 2]) -> Value {
    json!({
        "file": "motion_gt.rg16f",
        "format": "rg16f",
        "size": display,
        "jittered": false,
        "direction": "current_to_previous",
        "sign": "+x_prev_right_+y_prev_down",
        "unit": "fraction_of_display_size",
        "depth_direction": "near_0_far_1",
        "first_frame_invalid": true,
        "cut_distance_blocks": CUT_DISTANCE,
        "object_leap_blocks": LEAP_DISTANCE,
        "invalid_value": [0.0, 0.0],
        "sky_model": "rotation_only_no_cloud_drift",
        "source": "unjittered_display_geometry_raster",
        "cutout_alpha_threshold": 0.5,
        "glass_interior": "transparent_skip_keeps_background",
        "water": "transparent_skip_keeps_background"
    })
}

fn encode_motion(vectors: &[[f32; 2]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vectors.len() * 4);
    for &[mx, my] in vectors {
        let sx = if mx.is_finite() { mx } else { 0.0 };
        let sy = if my.is_finite() { my } else { 0.0 };
        out.extend_from_slice(&f16::from_f32(sx).to_le_bytes());
        out.extend_from_slice(&f16::from_f32(sy).to_le_bytes());
    }
    out
}

fn zero_frame(display: [u32; 2], reason: &'static str) -> MotionGtFrame {
    let pixels = display[0] as usize * display[1] as usize;
    MotionGtFrame {
        bytes: vec![0u8; pixels * 4],
        valid: false,
        cut: true,
        invalid_reason: Some(reason),
    }
}

/// 在目标输出分辨率下以无抖动几何光栅化计算单帧运动真值。
pub(crate) fn render_frame(
    display: [u32; 2],
    static_meshes: &[ChunkMesh],
    dynamic_now: &[ChunkMesh],
    dynamic_was: &[ChunkMesh],
    tiles: &TileSet,
    now: &CameraView,
    prev: Option<&CameraView>,
) -> Result<MotionGtFrame, String> {
    let [w, h] = display;
    if w == 0 || h == 0 {
        return Err("motion_gt 输出尺寸必须大于 0".into());
    }
    now.validate()?;
    let Some(was) = prev else {
        return Ok(zero_frame(display, "first_frame"));
    };
    was.validate()?;
    if now.reset {
        return Ok(zero_frame(display, "first_frame"));
    }
    if now.eye.distance(was.eye) > CUT_DISTANCE {
        return Ok(zero_frame(display, "camera_cut"));
    }

    let now_rel = now.relative(display);
    let was_rel = was.relative(display);
    let inv_now_rel = now_rel.inverse();
    let pixels = w as usize * h as usize;
    let mut motion = vec![[0.0_f32; 2]; pixels];
    let mut depth = vec![1.0_f64; pixels];

    // 无几何命中的天空像素只随相机旋转重投影（忽略视点平移与体积云飘动）。
    for y in 0..h {
        let ndc_y = -(((y as f64 + 0.5) / h as f64) * 2.0 - 1.0);
        for x in 0..w {
            let ndc_x = ((x as f64 + 0.5) / w as f64) * 2.0 - 1.0;
            let dir = (inv_now_rel * DVec4::new(ndc_x, ndc_y, 1.0, 1.0)).truncate();
            let back = was_rel * DVec4::new(dir.x, dir.y, dir.z, 0.0);
            if back.w > 0.0 {
                let mx = ((back.x / back.w - ndc_x) * 0.5) as f32;
                let my = ((back.y / back.w - ndc_y) * -0.5) as f32;
                if mx.is_finite() && my.is_finite() {
                    motion[y as usize * w as usize + x as usize] = [mx, my];
                }
            }
        }
    }

    let mut target = triangle::Target {
        width: w,
        height: h,
        motion: &mut motion,
        depth: &mut depth,
        tiles,
    };
    let mats = raster::Matrices {
        now_rel,
        was_rel,
        now_eye: now.eye,
        was_eye: was.eye,
    };
    for mesh in static_meshes {
        let origin = DVec3::new(
            mesh.key[0] as f64 * CHUNK_BLOCKS,
            mesh.key[1] as f64 * CHUNK_BLOCKS,
            mesh.key[2] as f64 * CHUNK_BLOCKS,
        );
        raster::draw_static(
            &mut target,
            &mats,
            &mesh.opaque,
            origin,
            (now.seconds, was.seconds),
            CUTOUT_ALPHA,
            false,
        );
        raster::draw_static(
            &mut target,
            &mats,
            &mesh.translucent,
            origin,
            (now.seconds, was.seconds),
            GLASS_RIM_ALPHA,
            true,
        );
    }
    raster::draw_dynamic(&mut target, &mats, dynamic_now, dynamic_was, CUTOUT_ALPHA);

    Ok(MotionGtFrame {
        bytes: encode_motion(&motion),
        valid: true,
        cut: false,
        invalid_reason: None,
    })
}
