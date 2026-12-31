//! 核对移动灯的上传布局、输入过滤和同区块的选灯上限。
use super::*;

fn source() -> LocalLight {
    LocalLight {
        id: 1,
        at: DVec3::ZERO,
        color: Vec3::ONE,
        intensity: 1.,
        range: 5.,
        beam: Beam::Point,
    }
}

#[test]
fn rejects_broken_cones_and_non_finite_energy() {
    let lamp = source();
    let invalid = [
        LocalLight { range: 0., ..lamp },
        LocalLight {
            intensity: f32::INFINITY,
            ..lamp
        },
        LocalLight {
            color: Vec3::NAN,
            ..lamp
        },
        LocalLight {
            beam: Beam::Spot {
                direction: Vec3::ZERO,
                inner: 0.1,
                outer: 0.3,
            },
            ..lamp
        },
        LocalLight {
            beam: Beam::Spot {
                direction: Vec3::X,
                inner: 0.5,
                outer: 0.3,
            },
            ..lamp
        },
    ];
    for bad in invalid {
        assert!(bad.pack(Vec3::ZERO).is_none());
    }
    assert!(lamp.pack(Vec3::NAN).is_none());
}

#[test]
fn cells_keep_strongest_eight_without_spilling_into_neighbours() {
    assert!(bins::Builder::new(Vec3::ZERO).finish().is_none());
    let mut bins = bins::Builder::new(Vec3::ZERO);
    for id in 1..=256 {
        let light = LocalLight {
            intensity: id as f32 / 4.,
            ..source()
        };
        bins.offer(light.pack(Vec3::splat(8.)).unwrap(), id);
    }
    let (area, table) = bins.finish().unwrap();
    assert_eq!(area, [-64., -64., -64., 128.]);
    assert_eq!(table.sources[0].power[0], 64.);
    let cell = 4 + 8 * (4 + 8 * 4);
    assert_eq!(table.cells[cell / 2], [255 | (4 << 8), 512, 0, 0]);
    // 灯在区块正中，细分后中心附近八个小格都能看到最强的一组灯。
    let sub = 1 + 4 * (1 + 4);
    assert_eq!(&table.fine[sub / 2][2..], &[0x04030201, 0x08070605]);
    assert_eq!(table.cells.iter().filter(|p| **p != [0; 4]).count(), 1);
}

#[test]
fn air_only_uses_projected_spots_and_intersecting_smoke() {
    use crate::voxel::pack::Tier;
    use glam::Mat4;

    let spot = |direction| LocalLight {
        beam: Beam::Spot {
            direction,
            inner: 0.1,
            outer: 0.2,
        },
        ..source()
    };
    let eye = Vec3::new(1000., 12., -900.);
    let proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_2, 1., 0.1, 100.);
    let mut base = Table::zeroed();
    base.sources[0] = source().pack(eye).unwrap();
    base.sources[1] = spot(Vec3::Z).pack(eye).unwrap();
    assert!(base
        .prepare_beams(Tier::Top, eye, proj, std::iter::empty())
        .is_none());
    base.sources[2..7].fill(spot(Vec3::NEG_Z).pack(eye).unwrap());
    let smoke = [
        ((eye - Vec3::X).extend(0.2).to_array(), 1.),
        ((eye - Vec3::Z).extend(0.4).to_array(), 0.25),
        ((eye - 6. * Vec3::Z).extend(0.4).to_array(), 1.),
    ];
    // 轻量画法没有光柱。
    for tier in [Tier::Low, Tier::Medium] {
        let mut table = base;
        assert!(table
            .prepare_beams(tier, eye, proj, smoke.into_iter())
            .is_none());
        assert_eq!(table.beams, [0; 4]);
    }
    for (tier, ids) in [(Tier::High, [3, 4, 5, 0]), (Tier::Top, [3, 4, 5, 6])] {
        let mut table = base;
        let region = table
            .prepare_beams(tier, eye, proj, smoke.into_iter())
            .unwrap();
        assert_eq!(region.pixels(100, 100), [39, 39, 22, 22]);
        assert_eq!(table.beams, ids);
        assert_eq!(table.smoke[0], [0., 0., -1., 0.2]);
        assert_eq!(table.smoke[1], [0.; 4]);
    }
}
