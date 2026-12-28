//! 器具模型的几何约定。

use super::*;
use glam::Vec3;

const ALL: [GearKind; 10] = [
    GearKind::Bow,
    GearKind::Crossbow,
    GearKind::Arrow,
    GearKind::Sword,
    GearKind::Pickaxe,
    GearKind::Axe,
    GearKind::Shovel,
    GearKind::Hoe,
    GearKind::Hammer,
    GearKind::Spear,
];

#[test]
fn every_face_looks_outward_and_uses_a_known_image() {
    for kind in ALL {
        for draw in [0., 0.5, 1.] {
            for q in gear(kind, draw).quads {
                let p = q.pos.map(Vec3::from);
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                assert!(n.dot(Vec3::from(q.normal)) > 0., "{kind:?} {q:?}");
                assert!(usize::from(q.image) < GEAR_IMAGES.len());
                assert!(q.uv.iter().flatten().all(|t| (0. ..=1.).contains(t)));
            }
        }
    }
}

#[test]
fn drawing_pulls_the_nock_back_and_shows_the_arrow() {
    let [rest, half, full] = [0., 0.5, 1.].map(|d| gear(GearKind::Bow, d));
    let z = |g: &Gear| g.nock.unwrap()[2];
    assert!(z(&rest) > z(&half) && z(&half) > z(&full));
    assert!(rest.muzzle.is_none() && half.muzzle.is_some());
    assert!(full.quads.len() > rest.quads.len());
}

#[test]
fn a_crossbow_only_carries_a_bolt_once_spanned() {
    assert!(gear(GearKind::Crossbow, 0.9).muzzle.is_none());
    assert!(gear(GearKind::Crossbow, 1.).muzzle.is_some());
}

#[test]
fn item_keys_map_to_shapes() {
    assert_eq!(gear_of("base:bow"), Some((GearKind::Bow, Metal::Flint)));
    assert_eq!(gear_of("iron_pick"), Some((GearKind::Pickaxe, Metal::Iron)));
    assert_eq!(
        gear_of("base:arrow_steel"),
        Some((GearKind::Arrow, Metal::Steel))
    );
    assert_eq!(gear_of("base:mold_sword"), None);
    assert_eq!(gear_of("base:bread"), None);
}
