//! 斜射擦过钢板一角也要停在钢板，不能越过它拆掉后方的木板。
use mw_gun_deck::{hull_damage, CraftHull};
use mw_gunnery::{Pose, ShellImpact, ShellKind};
use mw_space_store::Space;
use mw_world::{BlockId, BlockPos, Coord};

#[test]
fn oblique_ap_meets_the_thin_corner_of_a_plate_from_either_side() {
    for sign in [-1, 1] {
        let mut wall = Space::default();
        let first = BlockPos::new(0, 0, 0);
        let plate = BlockPos::new(Coord::from(sign), 0, 0);
        for p in [first, plate, plate.offset([0, 0, 1])] {
            wall.set(p, BlockId(1));
        }
        let hull = CraftHull::new(1, &wall, first, Pose::REST, 0);
        // 在 z = 0.23 进入木板，z = 0.98 进入钢板，行进 1/30 格即穿过板角。
        let impact = ShellImpact {
            kind: ShellKind::Ap,
            ray_origin: [if sign > 0 { -0.008 } else { 1.008 }, 0.5, 0.224],
            ray_dir: [sign as f32 * 0.8, 0., 0.6],
            penetration: 2.4,
            impulse_mag: 70.,
            blast_radius: 0.,
            contact_duration_s: 0.012,
        };
        let hit = hull_damage(&hull, [0; 3], impact, |cell| hull.cell(cell) == plate);
        assert_eq!(hit.debris, [[0; 3]]);
        let (at, load) = hit.plate.expect("斜射漏过了钢板");
        assert_eq!(at, [sign, 0, 0]);
        assert!((load.penetration - 1.95).abs() < 1e-5);
        assert_eq!(load.ray_dir, impact.ray_dir);
    }
}
