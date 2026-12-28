//! 手画展开图的面片：顶点和贴图坐标在打包时已经算好（见 `tools/rig_skin.py`），这里照着出三角形。

use super::occlude::Around;
use super::Slots;
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex};
use glam::{Mat4, Vec3};
use serde::Deserialize;

/// 一片凸多边形面，从外面看逆时针。
#[derive(Clone, Debug, Deserialize)]
pub struct Facet {
    /// 贴图名。
    #[serde(rename = "t")]
    pub tile: String,
    /// 顶点：`[x, y, z, u, v]`，位置是造型单位（部件自身的转角已经算进去），贴图坐标每 32 是一张材质层宽，整块贴图里 0..=128。
    #[serde(rename = "v")]
    pub verts: Vec<[f32; 5]>,
}

/// 一个部件的全部面片画进 `out`。`near` 给了就去掉被盖住的面。
/// 不另算墙角暗部：明暗是画的人画在图上的，和建模软件里看到的一致。
pub(super) fn push(
    facets: &[Facet],
    world: Mat4,
    slots: &Slots,
    light: [u8; 2],
    glow: bool,
    near: Option<&Around>,
    out: &mut MeshPart,
) {
    for facet in facets {
        let points: Vec<Vec3> = facet
            .verts
            .iter()
            .map(|v| Vec3::new(v[0], v[1], v[2]))
            .collect();
        let [a, b, c, ..] = points[..] else { continue };
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if let (Some(near), &[a, b, c, d]) = (near, &points[..]) {
            if near.covers([a, b, c, d], normal) {
                continue;
            }
        }
        let tile = slots.get(&facet.tile).copied().unwrap_or(0);
        let turned = turned_normal(world.transform_vector3(normal));
        let base = out.vertices.len() as u32;
        for (at, v) in points.iter().zip(&facet.verts) {
            out.vertices.push(ChunkVertex {
                pos: world.transform_point3(*at).to_array(),
                normal: turned,
                u: v[3] as u8,
                v: v[4] as u8,
                tile,
                block_light: if glow { 255 } else { light[0] },
                sky_light: light[1],
                ao: 0,
                flags: flags::FINE_UV | if glow { flags::EMISSIVE } else { 0 },
            });
        }
        for i in 2..points.len() as u32 {
            out.indices.extend([base, base + i - 1, base + i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{parse, textures, Look, Placed};

    const RIG: &str = r#"{"m":{"size":[1,1,1],"groups":[{"solids":[{"box":[0,0,0,16,16,16],
        "tex":{"all":"rig_art_m_0"},"skin":[
        {"t":"rig_art_m_0","v":[[0,0,0,0,32],[0,16,0,0,0],[16,16,0,32,0],[16,0,0,32,32]]},
        {"t":"rig_art_m_1","v":[[0,0,16,0,0],[16,0,16,8,0],[16,16,16,8,8]]}]}]}]}}"#;

    #[test]
    fn a_painted_solid_draws_its_facets_as_authored() {
        let rigs = parse(RIG).unwrap();
        assert_eq!(textures(&rigs), ["rig_art_m_0", "rig_art_m_1"]);
        let at = Placed {
            at: [0.; 3],
            turns: 0,
            tilt: glam::Quat::IDENTITY,
            look: Look::Run,
            seconds: 0.,
            clock: 0.,
            light: [0, 255],
        };
        let slots = [
            ("rig_art_m_0".to_string(), 7),
            ("rig_art_m_1".to_string(), 9),
        ]
        .into();
        let mut out = Default::default();
        rigs["m"].still(&at, [0.; 3], &slots, &mut out);
        assert_eq!((out.vertices.len(), out.indices.len()), (7, 9));
        let first = out.vertices[0];
        assert_eq!((first.tile, first.u, first.v, first.ao), (7, 0, 32, 0));
        assert_eq!(out.vertices[4].tile, 9);
        // 从外面看逆时针：第一片朝北。
        assert_eq!(first.normal, 5);
    }
}
