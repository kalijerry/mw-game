//! 机器中远档手做低模覆盖（#7394）：读入内嵌与独立覆盖、贴图登记、编号稳定与渲染选档切换。

use glam::{Mat4, Quat, Vec3};
use mw_scene::voxel::models::Models;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::{Crowd, Stand, Viewpoint};
use mw_scene::voxel::rig::{parse, textures, Look, Placed, Slots};
use mw_scene::voxel::Frustum;

fn view(eye: Vec3, target: Vec3) -> Viewpoint {
    let lens = Mat4::perspective_rh(1.2, 1.6, 0.05, 2000.);
    let frustum =
        Frustum::from_view_proj(lens * Mat4::look_at_rh(Vec3::ZERO, target - eye, Vec3::Y));
    Viewpoint {
        eye: eye.as_dvec3(),
        frustum,
    }
}

fn stand(id: u64, rig: u32) -> Stand {
    Stand {
        id,
        rig,
        placed: Placed {
            at: [0.; 3],
            turns: 0,
            tilt: Quat::IDENTITY,
            look: Look::Run,
            seconds: 0.,
            clock: 0.,
            light: [0, 255],
        },
    }
}

fn pose(crowd: &mut Crowd, s: Stand, eye: Vec3) -> PartFrame {
    let mut out = PartFrame::default();
    crowd.pose(&[s], &view(eye, Vec3::new(0.5, 0.5, 0.5)), &mut out);
    out
}

#[test]
fn book_merges_inline_and_standalone_overrides_without_shifting_ids() {
    let base_topic = r#"{
        "alpha": {"size":[1,1,1],"groups":[{"solids":[{"box":[0,0,0,16,16,16],"tex":{"all":"rig_a"}}]}]},
        "beta":  {"size":[1,1,1],"groups":[{"solids":[{"box":[0,0,0,16,16,16],"tex":{"all":"rig_a"}}]}],
                  "lod_mid":[{"solids":[{"box":[1,1,1,15,15,15],"tex":{"all":"rig_mid_only"}}]}]}
    }"#;
    let override_topic = r#"{
        "alpha_lod_far": {"size":[1,1,1],"groups":[{"solids":[{"box":[2,2,2,14,14,14],"tex":{"all":"rig_far_only"}}]}]}
    }"#;
    let blocks = r#"{"blocks":{"base:a":{"rig":"alpha"},"base:b":{"rig":"beta"}}}"#;
    let mut models = Models::default();
    models
        .add_rigs(blocks, &[base_topic, override_topic])
        .unwrap();

    // 独立条目不占造型编号，alpha 仍是 0、beta 仍是 1。
    let (alpha_id, alpha) = models.rigs.find("alpha").unwrap();
    let (beta_id, beta) = models.rigs.find("beta").unwrap();
    assert_eq!((alpha_id, beta_id), (0, 1));
    assert!(alpha.lod_mid.is_none() && alpha.lod_far.is_some());
    assert!(beta.lod_mid.is_some() && beta.lod_far.is_none());

    let tex_names: Vec<&str> = models.textures().map(|(_, n)| n).collect();
    assert!(tex_names.contains(&"rig_mid_only"));
    assert!(tex_names.contains(&"rig_far_only"));

    // 缺基础造型或与内嵌覆盖冲突时报错。
    let orphan = r#"{"ghost_lod_mid":{"size":[1,1,1],"groups":[]}}"#;
    assert!(Models::default()
        .add_rigs(blocks, &[base_topic, orphan])
        .unwrap_err()
        .contains("ghost"));
    let dup = r#"{"beta_lod_mid":{"size":[1,1,1],"groups":[]}}"#;
    assert!(Models::default()
        .add_rigs(blocks, &[base_topic, dup])
        .unwrap_err()
        .contains("beta_lod_mid"));
}

#[test]
fn crowd_uses_hand_authored_mid_far_overrides_and_falls_back_cleanly() {
    let json = r#"{
        "both": {
            "size": [4, 30, 4],
            "groups": [
                {"ops": [{"spin": {"axis": "y", "pivot": [32, 0, 32], "period": 2.0}}],
                 "solids": [{"box": [4, 0, 4, 60, 480, 60], "tex": {"all": "a"}}]}
            ],
            "lod_mid": [
                {"solids": [{"box": [0, 0, 0, 64, 480, 64], "tex": {"all": "m"}}]},
                {"ops": [{"spin": {"axis": "y", "pivot": [32, 0, 32], "period": 4.0}}],
                 "solids": [{"box": [8, 8, 8, 56, 472, 56], "tex": {"all": "m"}}]}
            ],
            "lod_far": [
                {"solids": [{"box": [0, 0, 0, 64, 480, 64], "tex": {"all": "f"}}]}
            ]
        },
        "only_far": {
            "size": [1, 1, 1],
            "groups": [
                {"ops": [{"spin": {"axis": "y", "pivot": [8, 0, 8], "period": 2.0}}],
                 "solids": [{"box": [1, 1, 1, 15, 15, 15], "tex": {"all": "a"}}]}
            ],
            "lod_far": [
                {"solids": [{"box": [0, 0, 0, 16, 16, 16], "tex": {"all": "f"}}]}
            ]
        }
    }"#;
    let rigs = parse(json).unwrap();
    let slots: Slots = textures(&rigs)
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n, (i + 1) as u16))
        .collect();
    let mut crowd = Crowd::whole(&rigs, &slots);
    let both = crowd.find("both").unwrap();
    let only_far = crowd.find("only_far").unwrap();
    // both: 3 个自动档 + 2 个 mid 覆盖 + 1 个 far 覆盖 = 6 个形状；only_far: 3 + 1 = 4 个。
    assert_eq!(crowd.shapes().len(), 10);

    let mid_tile = slots["m"];
    let far_tile = slots["f"];
    let base_tile = slots["a"];

    // both 近档用自动近档（shape 0，贴图 a）。
    let near_frame = pose(&mut crowd, stand(1, both), Vec3::new(2., 15., 62.));
    assert_eq!(near_frame.runs.len(), 1);
    assert_eq!(near_frame.runs[0].shape, 0);
    assert_eq!(crowd.shapes()[0].vertices[0].tile, base_tile);

    // both 中档（影子过渡段内）：画面用 2 个 mid 覆盖（shape 3、4，贴图 m），影子用 far 覆盖（shape 5，贴图 f）。
    let mid_frame = pose(&mut crowd, stand(2, both), Vec3::new(2., 15., 74.));
    assert_eq!(mid_frame.runs.len(), 3);
    assert_eq!((mid_frame.runs[0].shape, mid_frame.runs[0].casts), (3, 0));
    assert_eq!((mid_frame.runs[1].shape, mid_frame.runs[1].casts), (4, 0));
    assert_eq!(
        (
            mid_frame.runs[2].shape,
            mid_frame.runs[2].hidden,
            mid_frame.runs[2].casts
        ),
        (5, 1, 1)
    );
    assert_eq!(crowd.shapes()[3].vertices[0].tile, mid_tile);
    assert_eq!(crowd.shapes()[5].vertices[0].tile, far_tile);

    // both 远档用 far 覆盖（shape 5，贴图 f）。
    let far_frame = pose(&mut crowd, stand(3, both), Vec3::new(2., 15., 204.));
    assert_eq!(far_frame.runs.len(), 1);
    assert_eq!((far_frame.runs[0].shape, far_frame.runs[0].casts), (5, 0));

    // only_far：中档回退到自动中档（shape 7，贴图 a），远档使用 hand far 覆盖（shape 9，贴图 f）。
    let of_mid = pose(&mut crowd, stand(4, only_far), Vec3::new(0.5, 0.5, 35.));
    assert_eq!(of_mid.runs.len(), 1);
    assert_eq!(of_mid.runs[0].shape, 7);
    assert_eq!(crowd.shapes()[7].vertices[0].tile, base_tile);

    let of_far = pose(&mut crowd, stand(5, only_far), Vec3::new(0.5, 0.5, 60.));
    assert_eq!(of_far.runs.len(), 1);
    assert_eq!(of_far.runs[0].shape, 9);
    assert_eq!(crowd.shapes()[9].vertices[0].tile, far_tile);
}
