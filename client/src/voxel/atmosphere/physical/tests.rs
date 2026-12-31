use super::*;

fn sun(degrees: f32) -> [Body; 1] {
    let a = degrees.to_radians();
    [Body {
        dir: Vec3::new(a.cos(), a.sin(), 0.),
        light: Vec3::ONE,
    }]
}

#[test]
fn scattering_never_makes_light() {
    let air = PhysicalAir::shared();
    let bodies = sun(90.);
    let n = 512;
    for k in [0.35, 1.3] {
        let sky: Vec3 = sphere(n)
            .filter(|d| d.y > 0.)
            .map(|d| air.sky(0., d, &bodies, 32, k) * d.y)
            .sum::<Vec3>()
            * (4. / n as f32);
        let total = sky + air.through(GROUND, 1., k);
        assert!(total.max_element() < 1.1, "{k}: {total}");
        assert!(total.min_element() > 0.7, "{k}: {total}");
    }
}

#[test]
fn noon_sky_is_blue_and_sunset_light_is_red() {
    let air = PhysicalAir::shared();
    for k in [0.35, 1.3] {
        let up = air.sky(0.2, Vec3::Y, &sun(60.), 32, k);
        assert!(up.z > up.y && up.y > up.x, "{up}");
        let high = air.through(GROUND, 1., k);
        let low = air.through(GROUND, 0.02, k);
        assert!(high.min_element() > 0.6, "{high}");
        assert!(low.x > 2. * low.y && low.y > 2. * low.z, "{low}");
    }
}

#[test]
fn sky_fades_smoothly_after_sunset() {
    let air = PhysicalAir::shared();
    let mut last = f32::MAX;
    for step in 0..=40 {
        let c = air.sky(0.2, Vec3::Y, &sun(20. - step as f32), 32, 1.);
        assert!(c.is_finite() && c.min_element() >= 0., "{step} {c}");
        assert!(c.y < last && c.y > 0., "{step}");
        last = c.y;
    }
    assert!(last < 1e-3);
}

#[test]
fn more_dust_makes_a_whiter_horizon() {
    let air = PhysicalAir::shared();
    let side = Vec3::new(0., 0.02, 1.).normalize();
    let blueness = |k: f32| {
        let c = air.sky(0.2, side, &sun(45.), 40, k);
        c.z / c.x
    };
    assert!(
        blueness(1.3) < blueness(0.35),
        "{} {}",
        blueness(1.3),
        blueness(0.35)
    );
}

#[test]
fn dust_phase_keeps_all_the_light() {
    let n = 100_000;
    let sum: f32 = (0..n)
        .map(|i| dust_phase((i as f32 + 0.5) / n as f32 * 2. - 1.))
        .sum();
    let whole = sum * (2. / n as f32) * 2. * PI;
    assert!((whole - 1.).abs() < 1e-3, "{whole}");
}
