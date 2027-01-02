//! 机器三档细节（#7390）：距离选档、体量系数、边界回差、影子降档与 `lod_solids` 接口。

use glam::{DVec3, Mat4, Quat, Vec3};
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::{
    lod_solids, occupied_distance, select_tier, size_scale, Crowd, Stand, Tier, Viewpoint,
    LOD_COUNT, MID_DIST, NEAR_DIST, SIZE_SCALE_DIVISOR, TIER_HYSTERESIS,
};
use mw_scene::voxel::rig::{parse, Look, Placed, Slots};
use mw_scene::voxel::Frustum;

const SMALL_RIG: &str = r#"{"rotor":{"size":[1,1,1],"groups":[
  {"ops":[{"spin":{"axis":"y","pivot":[8,0,8],"period":2.0}}],
   "solids":[{"box":[1,1,1,15,15,15],"tex":{"all":"a"}},
             {"drum":{"axis":"y","at":[8,0,8],"radius":6,"span":[2,14],"sides":16},"tex":{"all":"a"}}]}]}}"#;

const TALL_RIG: &str = r#"{"tower":{"size":[4,30,4],"groups":[
  {"ops":[{"spin":{"axis":"y","pivot":[32,0,32],"period":4.0}}],
   "solids":[{"box":[4,0,4,60,480,60],"tex":{"all":"a"}}]}]}}"#;

fn slots() -> Slots {
    [("a".to_string(), 1)].into()
}

fn view(eye: Vec3, target: Vec3) -> Viewpoint {
    let lens = Mat4::perspective_rh(1.2, 1.6, 0.05, 2000.);
    let frustum =
        Frustum::from_view_proj(lens * Mat4::look_at_rh(Vec3::ZERO, target - eye, Vec3::Y));
    Viewpoint {
        eye: eye.as_dvec3(),
        frustum,
    }
}

fn stand(id: u64, rig: u32, at: [f64; 3]) -> Stand {
    Stand {
        id,
        rig,
        placed: Placed {
            at,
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
    let target = Vec3::new(
        s.placed.at[0] as f32,
        s.placed.at[1] as f32,
        s.placed.at[2] as f32,
    );
    crowd.pose(&[s], &view(eye, target), &mut out);
    out
}

#[test]
fn distance_tiers_follow_occupied_aabb_and_cast_lower_shadow_in_mid_range() {
    let mut crowd = Crowd::new(&parse(SMALL_RIG).unwrap(), &slots());
    let rig = crowd.find("rotor").unwrap();
    assert_eq!(crowd.shapes().len(), LOD_COUNT);

    // 1x1x1 占用外框在 [0..1, 0..1, 0..1]，从 +Z 看过去最近点在 z = 1。
    let near = pose(
        &mut crowd,
        stand(1, rig, [0., 0., 0.]),
        Vec3::new(0.5, 0.5, 10.),
    );
    assert_eq!(near.runs.len(), 1);
    assert_eq!((near.runs[0].shape, near.runs[0].casts), (0, 1));

    let mid = pose(
        &mut crowd,
        stand(2, rig, [0., 0., 0.]),
        Vec3::new(0.5, 0.5, 35.),
    );
    assert_eq!(mid.runs.len(), 1);
    assert_eq!((mid.runs[0].shape, mid.runs[0].casts), (1, 0));

    let far = pose(
        &mut crowd,
        stand(3, rig, [0., 0., 0.]),
        Vec3::new(0.5, 0.5, 60.),
    );
    assert_eq!(far.runs.len(), 1);
    assert_eq!((far.runs[0].shape, far.runs[0].casts), (2, 0));
}

#[test]
fn tall_machine_scales_thresholds_and_mid_casts_far_shadow() {
    let rigs = parse(TALL_RIG).unwrap();
    let mut crowd = Crowd::new(&rigs, &slots());
    let rig = crowd.find("tower").unwrap();
    let scale = size_scale([4, 30, 4]);
    assert!((scale - (30. / SIZE_SCALE_DIVISOR)).abs() < 1e-6);
    let near_limit = NEAR_DIST * scale;
    let mid_limit = MID_DIST * scale;
    assert!((near_limit - 60.).abs() < 1e-4);
    assert!((mid_limit - 180.).abs() < 1e-4);

    // 占用外框 [0..4, 0..30, 0..4]，最近点 z = 4。
    let near = pose(
        &mut crowd,
        stand(10, rig, [0., 0., 0.]),
        Vec3::new(2., 15., 62.),
    );
    assert_eq!((near.runs[0].shape, near.runs[0].casts), (0, 1));

    // 距最近点 70 格：落在中档（60..=180）且在影子过渡段（<= 90）内，画面用中档、影子用远档。
    let mid_shadow = pose(
        &mut crowd,
        stand(11, rig, [0., 0., 0.]),
        Vec3::new(2., 15., 74.),
    );
    assert_eq!(mid_shadow.runs.len(), 2);
    assert_eq!(
        (
            mid_shadow.runs[0].shape,
            mid_shadow.runs[0].hidden,
            mid_shadow.runs[0].casts
        ),
        (1, 0, 0)
    );
    assert_eq!(
        (
            mid_shadow.runs[1].shape,
            mid_shadow.runs[1].hidden,
            mid_shadow.runs[1].casts
        ),
        (2, 1, 1)
    );

    let mid_plain = pose(
        &mut crowd,
        stand(12, rig, [0., 0., 0.]),
        Vec3::new(2., 15., 154.),
    );
    assert_eq!(mid_plain.runs.len(), 1);
    assert_eq!((mid_plain.runs[0].shape, mid_plain.runs[0].casts), (1, 0));

    let far = pose(
        &mut crowd,
        stand(13, rig, [0., 0., 0.]),
        Vec3::new(2., 15., 204.),
    );
    assert_eq!(far.runs.len(), 1);
    assert_eq!((far.runs[0].shape, far.runs[0].casts), (2, 0));

    let dist = occupied_distance(
        crowd.rig(rig).unwrap(),
        &stand(14, rig, [0., 0., 0.]).placed,
        DVec3::new(2., 15., 74.),
    );
    assert!((dist - 70.).abs() < 1e-4);
}

#[test]
fn hysteresis_stops_boundary_flicker() {
    let s = 1.;
    assert_eq!(select_tier(NEAR_DIST - 0.5, s, None), Tier::Near);
    assert_eq!(
        select_tier(NEAR_DIST + TIER_HYSTERESIS - 0.2, s, Some(Tier::Near)),
        Tier::Near
    );
    assert_eq!(
        select_tier(NEAR_DIST + TIER_HYSTERESIS + 0.2, s, Some(Tier::Near)),
        Tier::Mid
    );
    assert_eq!(
        select_tier(NEAR_DIST - TIER_HYSTERESIS + 0.2, s, Some(Tier::Mid)),
        Tier::Mid
    );
    assert_eq!(
        select_tier(NEAR_DIST - TIER_HYSTERESIS - 0.2, s, Some(Tier::Mid)),
        Tier::Near
    );

    assert_eq!(
        select_tier(MID_DIST + TIER_HYSTERESIS - 0.2, s, Some(Tier::Mid)),
        Tier::Mid
    );
    assert_eq!(
        select_tier(MID_DIST + TIER_HYSTERESIS + 0.2, s, Some(Tier::Mid)),
        Tier::Far
    );
    assert_eq!(
        select_tier(MID_DIST - TIER_HYSTERESIS + 0.2, s, Some(Tier::Far)),
        Tier::Far
    );
    assert_eq!(
        select_tier(MID_DIST - TIER_HYSTERESIS - 0.2, s, Some(Tier::Far)),
        Tier::Mid
    );
}

#[test]
fn lod_solids_returns_unmodified_solids_and_reports_shape_memory() {
    let rigs = parse(SMALL_RIG).unwrap();
    let group = &rigs["rotor"].groups[0];
    for tier in Tier::ALL {
        assert_eq!(lod_solids(group, tier).len(), group.solids.len());
    }
    let crowd = Crowd::new(&rigs, &slots());
    let shapes = crowd.shapes();
    let old_v: usize = shapes[..2].iter().map(|m| m.vertices.len()).sum();
    let old_i: usize = shapes[..2].iter().map(|m| m.indices.len()).sum();
    let new_v: usize = shapes.iter().map(|m| m.vertices.len()).sum();
    let new_i: usize = shapes.iter().map(|m| m.indices.len()).sum();
    assert!(new_v > old_v && new_i > old_i);
    eprintln!(
        "lod_shapes: 2->3, vertices: {old_v}->{new_v} (+{:.1}%), indices: {old_i}->{new_i} (+{:.1}%)",
        (new_v - old_v) as f64 * 100. / old_v as f64,
        (new_i - old_i) as f64 * 100. / old_i as f64,
    );
}
