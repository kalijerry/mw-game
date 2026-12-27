//! 直接观察配饰末端网格，验证转身、重新接近、远坐标和角色离场。

use super::*;

fn pendant() -> FigureDraw {
    let json = json!({"models":{"pendant":{
        "style":"ranger","name":"试摆","replace":true,
        "joints":[{"name":"chain","parent":"torso","pivot":[0,40,0],
            "keys":[[0,0,0,0],[1,0,0,12],[2,0,0,0]],
            "spring":{"tip":[0,20,0],"frequency":3,"damping":0.6,"limit":30}}],
        "parts":[{"name":"tip","parent":"chain","from":[-1,19,-1],"to":[1,21,1],
            "texture":"glove"}]
    }}});
    let mut book = FigureBook::default();
    assert!(book.add_wardrobe(&json.to_string()).is_empty());
    wearing(&book, "pendant", 9, DVec3::ZERO)
}

fn tip(d: &mut Dresser, draw: &FigureDraw, budget: DrapeBudget, dt: f32) -> Vec3 {
    d.set_budget(budget);
    let (mut meshes, _) = d.meshes(std::slice::from_ref(draw), 1, 1, dt);
    let m = meshes.remove(0);
    let vertices = &m.opaque.vertices;
    assert_eq!(vertices.len(), 24);
    let center = vertices.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 24.;
    let at = draw.person.feet - DVec3::from(m.origin());
    let delta = center - at.as_vec3() - Vec3::Y;
    assert!((delta.length() - 0.5).abs() < 0.0001);
    delta
}

#[test]
fn camera_fades_without_stale_impulse_or_phase_reset() {
    let mut rows = String::from("origin,hz,peak_swing,peak_step,return_error\n");
    for base in [0., 68_719_476_736., -68_719_476_736.] {
        for hz in [30, 60, 120] {
            let mut draw = pendant();
            let mut live = Dresser::default();
            let mut fixed = Dresser::default();
            let mut full = Dresser::default();
            let dt = 1. / hz as f32;
            let mut prev = None;
            let mut peak = 0_f32;
            let mut peak_step = 0_f32;
            let mut error = 0_f32;
            for i in 0..2 * hz {
                let t = f64::from(i) / f64::from(hz);
                draw.person.feet.x = base + 0.7 * (7. * t).sin();
                let behind = (hz / 2..hz).contains(&i);
                let far = (hz * 3 / 2..hz * 7 / 4).contains(&i);
                let eye = DVec3::new(base, 1., if far { 50. } else { 6. });
                let forward = if behind { Vec3::Z } else { Vec3::NEG_Z };
                let budget = camera(eye, forward);
                let pos = tip(&mut live, &draw, budget, dt);
                let rigid = tip(&mut fixed, &draw, DrapeBudget::Fixed, dt);
                let moving = tip(&mut full, &draw, DrapeBudget::Full, dt);
                if i < hz / 2 {
                    assert_eq!(pos, moving);
                    peak = peak.max(pos.distance(rigid));
                }
                if i == hz - 1 || i == hz * 7 / 4 - 1 {
                    assert_eq!(live.drape_stats().springs, 0);
                    assert_eq!(live.drape_stats().bytes, fixed.drape_stats().bytes);
                    assert_eq!(pos, rigid);
                }
                if i == hz || i == hz * 7 / 4 {
                    // 当前曲线姿势就是唤醒的第一帧，不把离开时的速度带回来。
                    assert_eq!(live.drape_stats().springs, 1);
                    error = error.max(pos.distance(rigid));
                    assert!(error < 0.00001);
                    assert!(tip(&mut live, &draw, budget, 0.).abs_diff_eq(pos, 0.00001));
                }
                if let Some(last) = prev {
                    peak_step = peak_step.max(pos.distance(last));
                    assert!(peak_step < 6. * dt, "{hz} Hz，第 {i} 帧跳变");
                }
                prev = Some(pos);
            }
            assert!(peak > 0.04);
            writeln!(rows, "{base},{hz},{peak},{peak_step},{error}").unwrap();
        }
    }
    if let Some(path) = std::env::var_os("MW_DRAPE_REPORT") {
        let trace = std::path::PathBuf::from(path).with_extension("return.csv");
        std::fs::write(trace, rows).unwrap();
    }
}

#[test]
fn middle_distance_damps_swing_and_projection_still_gets_mesh() {
    let mut draw = pendant();
    let mut states = std::array::from_fn::<_, 3, _>(|_| Dresser::default());
    let mut tips = [Vec3::ZERO; 3];
    for x in [0., 0.25] {
        draw.person.feet.x = x;
        for (i, depth) in [6., 22., 36.].into_iter().enumerate() {
            let eye = DVec3::new(x, 1., depth);
            tips[i] = tip(&mut states[i], &draw, camera(eye, Vec3::NEG_Z), DT);
        }
    }
    let far = tips[2];
    assert!(tips[0].distance(far) > tips[1].distance(far));
    assert!(tips[1].distance(far) > 0.01);
    let (seen, shadow) = states[2].meshes(&[draw], 0, 3, DT);
    assert!(seen.is_empty());
    assert_eq!(shadow[0].opaque.vertices.len(), 24);
    assert_eq!(states[2].drape_stats().springs, 0);
}
