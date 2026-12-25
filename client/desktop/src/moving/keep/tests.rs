use super::*;
use mw_graphics::voxel::shadow::RADIUS;
use mw_scene::voxel::actor_anim::Animator;
#[cfg(feature = "factory")]
use mw_scene::voxel::actor_mesh::actor_meshes;

const SIZE: [u32; 2] = [1600, 900];
const EYE: DVec3 = DVec3::new(10., 70., -20.);

fn frame(eye: DVec3, forward: Vec3) -> Frame<'static> {
    Frame {
        eye,
        forward: forward.normalize(),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 220.,
    }
}

fn beast(id: u64, pos: DVec3) -> ActorRenderInstance {
    ActorRenderInstance {
        id,
        kind_name: "base:animal_dairy".into(),
        pos: pos.to_array(),
        yaw: 0.,
        tilt: [0.; 2],
        half_width: 0.45,
        height: 1.4,
    }
}

/// 只有主画面和反光面，镜头朝 -Z。
fn plain(eye: DVec3) -> Sight {
    let main = lens(&frame(eye, Vec3::NEG_Z), SIZE, SPARE);
    Sight::new(eye, main, &[])
}

fn sees(sight: &Sight, off: [f64; 3]) -> bool {
    sight.needs(&beast(1, sight.eye + DVec3::from(off)), false)
}

/// 每次都一样的一串随机数，-1 到 1。
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(99991);
        (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.
    }
    fn vec(&mut self) -> Vec3 {
        Vec3::new(self.roll(), self.roll(), self.roll())
    }
}

/// `p` 经 `view` 投影后在画面里。
fn inside(view: Mat4, p: Vec3) -> bool {
    let c = view * p.extend(1.);
    c.w > 0. && c.x.abs() <= c.w && c.y.abs() <= c.w && (0. ..=c.w).contains(&c.z)
}

#[test]
fn what_the_main_view_shows_stays_near_and_far_from_the_origin() {
    for eye in [EYE, DVec3::new(1e11 + 0.25, 70., -1e11 + 0.5)] {
        let sight = plain(eye);
        assert!(sees(&sight, [0., -2., -150.]), "正前方");
        assert!(sees(&sight, [0., -2., -1500.]), "最高档看得到加载范围之外");
        assert!(!sees(&sight, [0., -2., 150.]), "背后");
        assert!(!sees(&sight, [400., -2., -100.]), "侧面");
        assert!(sees(&sight, [0., -2., 48.]), "背后但会映在反光面里");
    }
}

#[test]
fn a_body_that_only_pokes_into_the_picture_stays() {
    // 精确的画面边缘上：脚底在画面外不到一个身子。
    let edge = 100. * (35f32.to_radians().tan() * 16. / 9.);
    let main = lens(&frame(EYE, Vec3::NEG_Z), SIZE, Vec2::ONE);
    let sight = Sight::new(EYE, main, &[]);
    assert!(sees(&sight, [f64::from(edge) + 1.5, 0., -100.]));
    assert!(sees(&sight, [-f64::from(edge) - 1.5, 0., -100.]));
    assert!(!sees(&sight, [f64::from(edge) + 12., 0., -100.]));
}

#[test]
fn everything_that_reaches_the_shadow_map_stays() {
    let mut dice = Dice(7);
    for sun in [
        Vec3::new(0.4, 0.8, 0.3),
        Vec3::new(0.99, 0.08, 0.1),
        Vec3::new(-0.1, 0.99, 0.1),
    ] {
        let sun = sun.normalize();
        let mut sight = plain(EYE);
        sight.add_shadow(RADIUS, &[sun]);
        assert!(sees(&sight, (sun * 180.).as_dvec3().to_array()), "迎着光");
        assert!(!sees(&sight, [0., -2., 300.]), "背后太远");
        let mut hits = 0;
        for _ in 0..40_000 {
            // 阴影图可能还是照着走一格之前、太阳转一点之前画的。
            let late = shadow_matrix(dice.vec(), sun + dice.vec() * 0.002, RADIUS, 2048);
            let at = dice.vec() * 220.;
            if inside(late, at) {
                hits += 1;
                assert!(sees(&sight, at.as_dvec3().to_array()), "{sun} {at}");
            }
        }
        assert!(hits > 500, "{hits}");
    }
}

#[test]
fn the_light_is_the_one_the_renderer_casts_with() {
    for step in 0..2_000 {
        let sky = DayCycle::new(step as f32 / 2_000.).state();
        // 颜色贵，隔一些才算一次；交接附近每一步都算。
        if step % 50 != 0 && sky.sun_dir[1].abs() > 0.15 {
            continue;
        }
        let main = Daylight::of(&sky).main.dir;
        let near = lights(&sky).iter().any(|l| l.distance(main) < 1e-3);
        assert!(near, "{:?} {main}", sky.sun_dir);
    }
    assert_eq!(lights(&DayCycle::new(0.5).state()).len(), 1);
}

#[test]
fn whatever_the_water_mirrors_stays() {
    let mut dice = Dice(3);
    for (pitch, submerged) in [(-0.5, false), (0.1, false), (0.4, true)] {
        let ahead = Vec3::new(0.3, pitch, -1.).normalize();
        let frame = frame(EYE, ahead);
        let mut sight = Sight::new(EYE, lens(&frame, SIZE, SPARE), &[]);
        sight.water = Some(water(&frame, SIZE, submerged));
        let half = 35f32.to_radians().tan() * ROOM * Vec2::new(16. / 9., 1.);
        let wide = Mat4::perspective_rh(2. * half.y.atan(), half.x / half.y, NEAR, 4000.)
            * Mat4::look_to_rh(Vec3::ZERO, ahead, Vec3::Y);
        let mut hits = 0;
        for _ in 0..40_000 {
            let at = dice.vec() * Vec3::new(300., 80., 300.);
            // 水面离镜头的高度差；生物和镜头在水面同一侧才有倒影。
            let level = dice.roll().abs() * if submerged { 20. } else { -60. };
            let same = (at.y > level) != submerged;
            let mirrored = Vec3::new(at.x, 2. * level - at.y, at.z);
            if same && inside(wide, mirrored) {
                hits += 1;
                assert!(sees(&sight, at.as_dvec3().to_array()), "{at} {level}");
            }
        }
        assert!(hits > 500, "{hits}");
    }
    // 高处的生物在画面上方之外，倒影却在画面里。
    let mut sight = plain(EYE);
    assert!(!sees(&sight, [0., 90., -100.]));
    sight.water = Some(water(&frame(EYE, Vec3::NEG_Z), SIZE, false));
    assert!(sees(&sight, [0., 90., -100.]));
    for pitch in [-0.3, 0., 0.3] {
        sight.water = Some(water(&frame(EYE, Vec3::new(0., pitch, -1.)), SIZE, false));
        assert!(!sees(&sight, [0., 0., 150.]), "背后的不在倒影里");
        assert!(!sees(&sight, [300., 0., -100.]), "侧面的也不在");
    }
}

#[test]
fn what_a_monitor_shows_stays_while_its_screen_is_near() {
    let far = 100_000_000_000;
    for x in [0, far] {
        let screen = |z| Monitor {
            cell: [x, 70, z],
            face: 2,
            tile: [0, 0, 1, 1],
            camera: [x + 900, 80, 40],
            look: 1,
            range: 32,
            live: true,
        };
        let eye = DVec3::new(x as f64, 71., 10.);
        let main = lens(&frame(eye, Vec3::NEG_Z), SIZE, SPARE);
        let watched = beast(1, DVec3::new(x as f64 + 920., 78., 40.));
        let behind = beast(2, DVec3::new(x as f64 + 880., 78., 40.));
        let beyond = beast(3, DVec3::new(x as f64 + 960., 78., 40.));
        let on = Sight::new(eye, main, &[screen(0), screen(1)]);
        assert_eq!(on.looks.len(), 2, "同一个探头只算一次");
        assert!(on.needs(&watched, false));
        assert!(!on.needs(&behind, false) && !on.needs(&beyond, false));
        let dark = Monitor {
            live: false,
            ..screen(0)
        };
        for off in [dark, screen(-60)] {
            assert!(!Sight::new(eye, main, &[off]).needs(&watched, false));
        }
    }
}

#[test]
fn the_list_holds_still_and_poses_match_a_full_update() {
    let herd: Vec<_> = (0..400)
        .map(|i| {
            let at = DVec3::new(f64::from(i % 20), 0., f64::from(i / 20)) * 20.;
            beast(i as u64, EYE + at - DVec3::new(190., 2., 190.))
        })
        .collect();
    let (mut keep, mut all, mut culled) =
        (Keep::default(), Animator::default(), Animator::default());
    let (mut changes, mut last) = (0, Vec::new());
    for turn in 0..90 {
        let to = (turn as f32).to_radians();
        let main = lens(
            &frame(EYE, Vec3::new(to.sin(), 0., -to.cos())),
            SIZE,
            Vec2::ONE,
        );
        let sight = Sight::new(EYE, main, &[]);
        let mut now = herd.clone();
        now.iter_mut()
            .for_each(|a| a.pos[0] += f64::from(turn) * 0.02);
        let full = all.update(0.016, &now, None);
        let (kept, poses) = keep.pick(&sight, &now, culled.update(0.016, &now, None));
        let ids: Vec<_> = kept.iter().map(|a| a.id).collect();
        for (a, pose) in now.iter().zip(&full) {
            match ids.iter().position(|id| *id == a.id) {
                Some(k) => assert_eq!((&kept[k], &poses[k]), (a, pose)),
                None => assert!(!sight.needs(a, false)),
            }
        }
        assert!(ids.len() < 280, "{}", ids.len());
        changes += usize::from(ids != last);
        last = ids;
    }
    assert!(changes < 30, "转 90 度换了 {changes} 次名单");
}

#[test]
#[cfg(feature = "factory")]
fn every_model_fits_in_the_reach_taken_for_it() {
    let (models, _) = crate::voxel_pack::models();
    let game = crate::test_game::blank(&models);
    let kinds = game.actor_kind_table().names().iter().enumerate();
    let mut actors: Vec<_> = kinds.map(|(i, _)| beast(i as u64, DVec3::ZERO)).collect();
    for (a, kind) in actors.iter_mut().zip(game.actor_kind_table().names()) {
        // 造型不看碰撞箱，按最小的碰撞箱也要装得下。
        (a.kind_name, a.half_width, a.height) = (kind.clone(), 0.1, 0.3);
        a.tilt = [0.7, 0.3];
    }
    let draws = game.actor_draws(&actors);
    assert!(draws.iter().filter(|d| d.creature.is_some()).count() > 50);
    for d in draws {
        let name = d.actor.kind_name.clone();
        for m in actor_meshes(&[d], 1) {
            let corner = Vec3::from(m.key.map(|k| k as f32 * 16.));
            let points = m.opaque.vertices.iter().map(|v| corner + Vec3::from(v.pos));
            let most = points.map(Vec3::length).fold(0., f32::max);
            assert!(most < BODY, "{name} {most}");
        }
    }
}

/// 照抄的几个数要和渲染器里的一致。
#[test]
fn copied_numbers_match_the_renderer() {
    let movers = include_str!("../../../../graphics/src/voxel/movers.rs");
    assert!(movers.contains("const REACH: f32 = 48.;"));
    let turned = include_str!("../../../../graphics/src/voxel/water/turned.rs");
    assert!(turned.contains("const ROOM: Vec2 = Vec2::new(1.15, 1.35);"));
    let cache = include_str!("../../../../graphics/src/voxel/shadow_cache.rs");
    assert!(cache.contains("const HYSTERESIS_BLOCKS: f32 = 1.0;"));
    let Ok(gpu) = Renderer::offscreen([320, 180], false) else {
        return;
    };
    let mut dice = Dice(5);
    for fov in [0., 20., 50., 75., 120., 140.] {
        let mut frame = frame(EYE, dice.vec());
        (frame.fov, frame.far) = (fov, 2. * FAR);
        let (theirs, ours) = (gpu.frustum(&frame), lens(&frame, [320, 180], Vec2::ONE));
        for _ in 0..5_000 {
            let at = dice.vec() * 200.;
            let hit = |f: &Frustum, r: f32| f.intersects_aabb((at - r).into(), (at + r).into());
            assert!(!hit(&theirs, 0.) || hit(&ours, 0.1), "{fov} {at}");
            assert!(!hit(&ours, 0.) || hit(&theirs, 0.1), "{fov} {at}");
        }
    }
}
