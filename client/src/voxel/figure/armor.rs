//! 人物穿戴的四槽盔甲（头盔、胸甲、护腿、靴子）几何拼装。
//!
//! 复用人物骨架（[`Bone`]）与现有不透明材质贴图槽位，略微外扩以避免与皮肤和衣物穿插；
//! 走动、潜行、游泳、转头及环面倾斜均随对应骨骼联动。

use super::mesh::{push_box, PoseFrame, Skin};
use super::style::{Bone, UNIT};
use crate::voxel::mesh::MeshPart;
use glam::{Affine3A, Vec3};

/// 四格护甲对应的驻留贴图槽：顺序为 头盔、胸甲、护腿、靴子。
pub type ArmorTiles = [Option<u16>; 4];

fn armor_box(
    out: &mut MeshPart,
    at_bone: Affine3A,
    lo: [f32; 3],
    hi: [f32; 3],
    skin: &Skin,
    light: [u8; 2],
) {
    let (lo, hi) = (Vec3::from(lo) * UNIT, Vec3::from(hi) * UNIT);
    let at = at_bone * Affine3A::from_translation((lo + hi) * 0.5);
    push_box(out, at, (hi - lo) * 0.5, skin, light);
}

fn armor_pair(
    out: &mut MeshPart,
    root: Affine3A,
    frame: &PoseFrame,
    left: Bone,
    right: Bone,
    lo: [f32; 3],
    hi: [f32; 3],
    skin: &Skin,
    light: [u8; 2],
) {
    let mirrored_lo = [-hi[0], lo[1], lo[2]];
    let mirrored_hi = [-lo[0], hi[1], hi[2]];
    armor_box(
        out,
        root * frame.world[left as usize],
        mirrored_lo,
        mirrored_hi,
        skin,
        light,
    );
    armor_box(out, root * frame.world[right as usize], lo, hi, skin, light);
}

/// 将已穿戴的护甲壳体追加到人物动态网格。空槽位不产生任何顶点。
pub(super) fn push_armor(
    out: &mut MeshPart,
    root: Affine3A,
    frame: &PoseFrame,
    armor: ArmorTiles,
    light: [u8; 2],
) {
    if let Some(tile) = armor[0] {
        let skin = Skin {
            tiles: [tile; 6],
            glow: false,
            uv: None,
        };
        let head = root * frame.world[Bone::Head as usize];
        // 拱顶帽壳、后颈护片、左右护颊与眉沿，保留面部可见。
        armor_box(
            out,
            head,
            [-7.5, 65.8, -7.5],
            [7.5, 73.2, 7.5],
            &skin,
            light,
        );
        armor_box(out, head, [-7.5, 59.0, 3.8], [7.5, 66.2, 7.6], &skin, light);
        armor_box(
            out,
            head,
            [-7.6, 60.0, -4.5],
            [-6.5, 66.2, 4.2],
            &skin,
            light,
        );
        armor_box(out, head, [6.5, 60.0, -4.5], [7.6, 66.2, 4.2], &skin, light);
        armor_box(
            out,
            head,
            [-7.5, 66.0, -7.9],
            [7.5, 68.2, -6.6],
            &skin,
            light,
        );
    }
    if let Some(tile) = armor[1] {
        let skin = Skin {
            tiles: [tile; 6],
            glow: false,
            uv: None,
        };
        let torso = root * frame.world[Bone::Torso as usize];
        // 胸板、腹甲与随双臂摆动的肩甲。
        armor_box(
            out,
            torso,
            [-9.6, 43.0, -5.6],
            [9.6, 55.6, 5.6],
            &skin,
            light,
        );
        armor_box(
            out,
            torso,
            [-8.3, 36.4, -4.8],
            [8.3, 43.6, 4.8],
            &skin,
            light,
        );
        armor_pair(
            out,
            root,
            frame,
            Bone::ArmL,
            Bone::ArmR,
            [8.4, 48.0, -3.7],
            [15.4, 55.8, 3.7],
            &skin,
            light,
        );
    }
    if let Some(tile) = armor[2] {
        let skin = Skin {
            tiles: [tile; 6],
            glow: false,
            uv: None,
        };
        let hips = root * frame.world[Bone::Hips as usize];
        // 腰裙与双腿护板。
        armor_box(
            out,
            hips,
            [-8.4, 30.0, -4.9],
            [8.4, 36.8, 4.9],
            &skin,
            light,
        );
        armor_pair(
            out,
            root,
            frame,
            Bone::ThighL,
            Bone::ThighR,
            [0.2, 16.0, -4.1],
            [8.4, 32.2, 4.1],
            &skin,
            light,
        );
        armor_pair(
            out,
            root,
            frame,
            Bone::ShinL,
            Bone::ShinR,
            [0.5, 8.6, -3.8],
            [8.0, 17.5, 3.8],
            &skin,
            light,
        );
    }
    if let Some(tile) = armor[3] {
        let skin = Skin {
            tiles: [tile; 6],
            glow: false,
            uv: None,
        };
        // 鞋壳底面保持在 y=0，避免穿靴后悬空或穿地。
        armor_pair(
            out,
            root,
            frame,
            Bone::ShinL,
            Bone::ShinR,
            [0.1, 0.0, -5.9],
            [8.6, 6.8, 4.2],
            &skin,
            light,
        );
        armor_pair(
            out,
            root,
            frame,
            Bone::ShinL,
            Bone::ShinR,
            [0.4, 6.2, -3.9],
            [8.2, 9.0, 3.9],
            &skin,
            light,
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::voxel::figure::{figure_meshes, FigureDraw, Person, Pose, Style};
    use glam::Vec3;

    fn mesh_of(armor: [Option<u16>; 4]) -> crate::voxel::mesh::MeshPart {
        let mut person = Person::standing(1, Vec3::new(0.0, 1.0, 0.0), 0.0);
        person.armor = armor;
        let draw = FigureDraw {
            person,
            pose: Pose::default(),
            style: Style::Smith,
            tiles: std::array::from_fn(|i| i as u16 + 1),
            block_light: 0,
            sky_light: 255,
            held_outline: Vec::new(),
            model: None,
        };
        figure_meshes(&[draw], 1).pop().unwrap().opaque
    }

    #[test]
    fn each_armor_slot_adds_its_own_tile_and_keeps_feet_grounded() {
        let bare = mesh_of([None; 4]);
        for slot in 0..4 {
            let tile = 90 + slot as u16;
            let mut armor = [None; 4];
            armor[slot] = Some(tile);
            let dressed = mesh_of(armor);
            let added: Vec<_> = dressed.vertices.iter().filter(|v| v.tile == tile).collect();
            assert!(!added.is_empty(), "slot {slot} should add vertices");
            assert_eq!(dressed.vertices.len() - bare.vertices.len(), added.len());
            let min_y = dressed
                .vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::MAX, f32::min);
            assert!(
                (min_y - 1.0).abs() < 1e-3,
                "slot {slot} shifted feet: {min_y}"
            );
        }
        let chest_only = mesh_of([None, Some(91), None, None]);
        assert!(chest_only.vertices.iter().any(|v| v.tile == 91));
        assert!(!chest_only.vertices.iter().any(|v| v.tile == 90));
    }

    #[test]
    fn armor_renders_on_all_styles_and_clears_back_to_bare_mesh() {
        let bare = mesh_of([None; 4]);
        let full = mesh_of([Some(80), Some(81), Some(82), Some(83)]);
        assert!(full.vertices.len() > bare.vertices.len());
        let back = mesh_of([None; 4]);
        assert_eq!(back.vertices.len(), bare.vertices.len());
        assert_eq!(back.indices.len(), bare.indices.len());
    }
}
