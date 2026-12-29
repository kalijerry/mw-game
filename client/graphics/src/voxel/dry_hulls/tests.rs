use super::*;
use glam::DQuat;

/// 和着色器同样的查法。
fn dry((b, chosen): &(Head, Vec<Arc<DryHull>>), world: glam::Vec3) -> bool {
    let bits = rows(chosen);
    b.all[..b.count[0] as usize].iter().any(|h| {
        let p = Mat4::from_cols_array(&h.into).transform_point3(world);
        let [x, y, z, first] = h.size;
        let inside = p.min_element() >= 0. && p.cmplt(glam::UVec3::new(x, y, z).as_vec3()).all();
        let c = p.as_uvec3();
        let bit = c.x + x * (c.y + y * c.z);
        inside && bits[(first + (bit >> 5)) as usize] >> (bit & 31) & 1 != 0
    })
}

fn at(x: f64, cells: &[[i32; 3]]) -> PlacedHull {
    PlacedHull {
        place: Placement {
            at: DVec3::new(x, 60., 8.),
            turn: DQuat::from_rotation_x(0.4),
        },
        hull: Arc::new(DryHull::new(cells).unwrap()),
    }
}

#[test]
fn the_block_fits_every_card_and_says_what_the_hull_says() {
    assert!(std::mem::size_of::<Head>() <= 16 << 10);
    let origin = DVec3::new(8192., 0., 0.);
    let cells = [[-3, 0, 2], [5, 1, 2], [-3, 2, 40]];
    let hulls = [at(8200., &cells), at(8300., &[[0, 0, 0]])];
    let b = pack(&hulls, DVec3::new(8290., 60., 0.), origin);
    assert_eq!(b.0.count[0], 2);
    for h in &hulls {
        for (x, y, z) in [(-3, 0, 2), (5, 1, 2), (-3, 2, 40), (0, 0, 0), (1, 1, 1)] {
            let inside = DVec3::new(f64::from(x), f64::from(y), f64::from(z)) + 0.5;
            let world = h.place.at + h.place.turn * inside;
            let said = hulls.iter().any(|h| h.contains(world));
            assert_eq!(dry(&b, (world - origin).as_vec3()), said, "{x} {y} {z}");
        }
    }
}

#[test]
fn the_nearest_hulls_win_and_a_huge_one_does_not_push_out_the_rest() {
    let huge = at(0., &[[0; 3], [511, 255, 255]]);
    let mut hulls = vec![huge];
    hulls.extend((1..=6).map(|i| at(f64::from(i) * 50., &[[0; 3]])));
    let b = pack(&hulls, DVec3::ZERO, DVec3::ZERO);
    assert_eq!(b.0.count[0] as usize, 6);
    let middle = |h: &PlacedHull| (h.place.at + h.place.turn * DVec3::splat(0.5)).as_vec3();
    assert!(dry(&b, middle(&hulls[1])));
    assert!(dry(&b, middle(&hulls[6])));
    assert!(!dry(&b, middle(&hulls[0])), "装不下的那艘不算");
}

/// 放得下几艘十万格船壳那么大的干舱：以前一艘都装不下。
#[test]
fn several_big_holds_fit_at_once() {
    let hold = |x: f64| at(x, &[[0; 3], [37, 13, 847]]);
    let hulls: Vec<_> = (0..MOST).map(|i| hold(i as f64 * 100.)).collect();
    let b = pack(&hulls, DVec3::ZERO, DVec3::ZERO);
    assert_eq!(b.0.count[0] as usize, MOST);
    for h in &hulls {
        let p = h.place.at + h.place.turn * DVec3::new(37.5, 13.5, 847.5);
        assert!(dry(&b, p.as_vec3()));
    }
}
