//! 世界体素网格顶点转换：同时兼容 `mw_scene::voxel::ChunkMesh` 与
//! `crates/mw-world/src/mesh.rs` 语义的 [`RawWorldVertex`]。

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::vertex::{
    flags as scene_flags, turned_direction, FINE_UV_STEPS, NORMALS, TURNED_FIRST,
};
use mw_scene::voxel::{ChunkVertex, MeshPart};

/// 完整基线世界体素顶点布局（64 字节，`#[repr(C)]`，16 字节对齐）。
///
/// 包含 UV、法线、纹理数组层索引、环境光遮蔽、天光/方块光、色调与基础 flags。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct WorldVoxelVertex {
    /// 相对区块原点的局部坐标（单位：方块）。
    pub position: [f32; 3],
    /// 单位法线向量。
    pub normal: [f32; 3],
    /// 贴图坐标（重复平铺）。
    pub uv: [f32; 2],
    /// 纹理数组层索引。
    pub texture_index: u32,
    /// 环境光遮蔽亮度系数（`1.0` 无遮蔽，`0.45` 最暗）。
    pub ao: f32,
    /// 光照通道：`[sky_light, block_light]`，范围 `0.0..=1.0`。
    pub light: [f32; 2],
    /// 色调 RGB（`0.0..=1.0`，白色 `[1.0, 1.0, 1.0]` 表示无色）。
    pub tint: [f32; 3],
    /// 顶点标志位（bit0=随风摆动, bit1=液体表面, bit2=自发光, bit3=细分UV）。
    pub flags: u32,
}

/// 与 `crates/mw-world/src/mesh.rs::Vertex` 字段一一对应的跨包输入顶点，
/// 避免 `mw-metal` 直接依赖 `mw-world`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawWorldVertex {
    /// 相对区块原点的局部位置（方块）。
    pub pos: [f32; 3],
    /// 贴图坐标（方块单位）。
    pub uv: [f32; 2],
    /// 面下标（0..6，同 `mw_world::coords::Face::ALL` / `mw_scene::voxel::vertex::NORMALS`）。
    pub face: u8,
    /// 逻辑纹理数组层索引。
    pub texture: u32,
    /// 环境遮蔽等级：`0` 无遮蔽，`3` 最暗。
    pub ao: u8,
    /// 天光，`0..=255`。
    pub sky_light: u8,
    /// 方块光，`0..=255`。
    pub block_light: u8,
    /// 方块光或水色色调 RGB，`0..=255`。
    pub tint: [u8; 3],
    /// 标志位（bit0=摆动, bit1=液体, bit2=自发光, bit4..5=水色/叶簇/火苗）。
    pub flags: u8,
}

/// `ao` 等级 `0..=3` 到亮度系数的映射表（与 `mw-graphics` 基线着色器一致）。
const AO_SHADE: [f32; 4] = [1.0, 0.80, 0.62, 0.45];

/// 水体色调映射表（对应 `(flags >> 4) & 3`）。
const WATER_TONE: [[f32; 3]; 4] = [
    [1.0, 1.0, 1.0],
    [0.62, 1.2, 0.98],
    [0.9, 1.0, 0.55],
    [0.66, 0.74, 1.04],
];

/// 把 `mw-scene` 法线编号（轴向 0..6 或斜面 8..248）解码为单位法线。
pub fn decode_normal(code: u8) -> [f32; 3] {
    if let Some(axis) = NORMALS.get(code as usize) {
        return [axis[0] as f32, axis[1] as f32, axis[2] as f32];
    }
    if (TURNED_FIRST..248).contains(&code) {
        return turned_direction(code).normalize_or_zero().to_array();
    }
    [0.0, 1.0, 0.0]
}

/// 将 `ao` 等级（`0..=3`）映射为亮度系数。
pub fn ao_to_shade(ao: u8) -> f32 {
    AO_SHADE[(ao & 3) as usize]
}

/// 将 `mw_scene::voxel::ChunkVertex` 转换为基线 [`WorldVoxelVertex`]。
pub fn convert_scene_vertex(v: &ChunkVertex) -> WorldVoxelVertex {
    let flags = v.flags;
    let is_liquid = (flags & scene_flags::LIQUID) != 0;
    let is_fine = (flags & scene_flags::FINE_UV) != 0;
    let is_emissive = (flags & scene_flags::EMISSIVE) != 0;
    let is_hurt = scene_flags::is_hurt(flags);

    let uv = if is_liquid && (flags & scene_flags::EMISSIVE) == 0 {
        let scale = if is_fine { FINE_UV_STEPS } else { 1.0 };
        [v.pos[0] * scale, v.pos[2] * scale]
    } else if is_fine {
        [v.u as f32 / FINE_UV_STEPS, v.v as f32 / FINE_UV_STEPS]
    } else {
        [v.u as f32, v.v as f32]
    };

    let sky = v.sky_light as f32 / 255.0;
    let block = if is_emissive {
        1.0
    } else {
        v.block_light as f32 / 255.0
    };
    let tint = if is_liquid {
        WATER_TONE[((flags >> 4) & 3) as usize]
    } else if is_hurt {
        let strength = ((v.ao & 3) + 1) as f32 * 0.25;
        [1.0, 1.0 - 0.65 * strength, 1.0 - 0.65 * strength]
    } else {
        [1.0, 1.0, 1.0]
    };
    let ao = if is_hurt { 1.0 } else { ao_to_shade(v.ao) };

    WorldVoxelVertex {
        position: v.pos,
        normal: decode_normal(v.normal),
        uv,
        texture_index: u32::from(v.tile),
        ao,
        light: [sky, block],
        tint,
        flags: u32::from(flags),
    }
}

/// 将 `mw_scene::voxel::MeshPart` 校验并转换为 GPU 顶点与索引。
/// 若索引越界或不成三角形则返回 `None`。
pub fn convert_scene_part(part: &MeshPart) -> Option<(Vec<WorldVoxelVertex>, Vec<u32>)> {
    if part.is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    if !part.is_valid() {
        return None;
    }
    let verts = part.vertices.iter().map(convert_scene_vertex).collect();
    Some((verts, part.indices.clone()))
}

/// 将 [`RawWorldVertex`]（对齐 `crates/mw-world/src/mesh.rs::Vertex`）转换为 [`WorldVoxelVertex`]。
pub fn convert_raw_vertex(v: &RawWorldVertex) -> WorldVoxelVertex {
    let is_liquid = (v.flags & scene_flags::LIQUID) != 0;
    let is_emissive = (v.flags & scene_flags::EMISSIVE) != 0;
    let uv = if is_liquid {
        [v.pos[0], v.pos[2]]
    } else {
        v.uv
    };
    let sky = v.sky_light as f32 / 255.0;
    let block = if is_emissive {
        1.0
    } else {
        v.block_light as f32 / 255.0
    };
    let tint = if is_liquid {
        WATER_TONE[((v.flags >> 4) & 3) as usize]
    } else {
        [
            v.tint[0] as f32 / 255.0,
            v.tint[1] as f32 / 255.0,
            v.tint[2] as f32 / 255.0,
        ]
    };

    WorldVoxelVertex {
        position: v.pos,
        normal: decode_normal(v.face),
        uv,
        texture_index: v.texture,
        ao: ao_to_shade(v.ao),
        light: [sky, block],
        tint,
        flags: u32::from(v.flags),
    }
}

/// 批量校验并转换 [`RawWorldVertex`] 切片与索引切片。
pub fn convert_raw_part(
    vertices: &[RawWorldVertex],
    indices: &[u32],
) -> Option<(Vec<WorldVoxelVertex>, Vec<u32>)> {
    if indices.is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    if !indices.len().is_multiple_of(3) || indices.iter().any(|&i| (i as usize) >= vertices.len()) {
        return None;
    }
    let verts = vertices.iter().map(convert_raw_vertex).collect();
    Some((verts, indices.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_voxel_vertex_is_64_bytes() {
        assert_eq!(std::mem::size_of::<WorldVoxelVertex>(), 64);
        assert_eq!(std::mem::align_of::<WorldVoxelVertex>(), 4);
    }

    #[test]
    fn scene_vertex_conversion_handles_fine_uv_liquid_and_emissive() {
        let fine = ChunkVertex {
            pos: [1.0, 2.0, 3.0],
            normal: 2,
            u: 16,
            v: 8,
            tile: 42,
            block_light: 64,
            sky_light: 255,
            ao: 1,
            flags: scene_flags::FINE_UV | scene_flags::EMISSIVE,
        };
        let out = convert_scene_vertex(&fine);
        assert_eq!(out.normal, [0.0, 1.0, 0.0]);
        assert_eq!(out.uv, [0.5, 0.25]);
        assert_eq!(out.texture_index, 42);
        assert!((out.ao - 0.80).abs() < 1e-6);
        assert_eq!(out.light, [1.0, 1.0]);
        assert_eq!(out.tint, [1.0, 1.0, 1.0]);

        let water = ChunkVertex {
            pos: [3.0, 4.0, 5.0],
            normal: 2,
            u: 0,
            v: 0,
            tile: 7,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: scene_flags::LIQUID | (1 << 4),
        };
        let wout = convert_scene_vertex(&water);
        assert_eq!(wout.uv, [3.0, 5.0]);
        assert_eq!(wout.tint, WATER_TONE[1]);
    }

    #[test]
    fn raw_vertex_conversion_preserves_tint_and_rejects_bad_indices() {
        let raw = RawWorldVertex {
            pos: [0.0, 1.0, 2.0],
            uv: [2.0, 3.0],
            face: 4,
            texture: 99,
            ao: 3,
            sky_light: 128,
            block_light: 255,
            tint: [255, 128, 64],
            flags: scene_flags::SWAY,
        };
        let v = convert_raw_vertex(&raw);
        assert_eq!(v.normal, [0.0, 0.0, 1.0]);
        assert_eq!(v.uv, [2.0, 3.0]);
        assert_eq!(v.texture_index, 99);
        assert!((v.ao - 0.45).abs() < 1e-6);
        assert!((v.tint[0] - 1.0).abs() < 1e-6 && (v.tint[1] - 128.0 / 255.0).abs() < 1e-6);

        assert!(convert_raw_part(&[raw], &[0, 1, 2]).is_none());
        assert!(convert_raw_part(&[raw], &[0, 0]).is_none());
        let ok = convert_raw_part(&[raw, raw, raw], &[0, 1, 2]).expect("valid part");
        assert_eq!(ok.0.len(), 3);
    }
}
