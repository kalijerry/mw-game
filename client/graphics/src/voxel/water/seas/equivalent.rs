//! 对照直接求和，检查分量、边界以及着色器读到的每个字节。
use super::*;

fn reference(open: &Open, eye: [f32; 2]) -> SeaMap {
    let corner = eye.map(|v| (v / 16.).floor() as i32 - EDGE as i32 / 2);
    let mut map = SeaMap::zeroed();
    map.corner = [corner[0] as f32, corner[1] as f32, 0., 0.];
    let sample = |x: usize, z: usize| {
        let place = [corner[0] + x as i32, corner[1] + z as i32];
        let key = place.map(|v| v - AROUND as i32);
        open.columns.get(&key).map_or([0.; 6], |column| {
            let [a, b, c, d] = column.tones;
            [1., column.open.clamp(0., 256.) / 256., a, b, c, d]
        })
    };
    let sum = |parts: &[Sums; SPAN]| -> Sums {
        std::array::from_fn(|k| parts.iter().map(|p| p[k]).sum())
    };
    for (z, row) in map.cells.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let rows = std::array::from_fn(|j| sum(&std::array::from_fn(|i| sample(x + i, z + j))));
            let [columns, wet, tones @ ..] = sum(&rows);
            let sea = if columns < 0.5 {
                1.
            } else {
                seaward([columns, wet])
            };
            let water = tones.iter().sum::<f32>().max(1e-3);
            let [_, a, b, c] = tones.map(|t| t / water);
            *cell = [sea, a, b, c].map(|v| (v * 255.).round() as u8);
        }
    }
    map
}

#[test]
fn sparse_and_large_maps_match_direct_sums_byte_for_byte() {
    let mut open = Open::default();
    let mut seas = Seas::new();
    let mut check = |open: &Open, eye| {
        seas.follow(open, eye, false);
        let expected = reference(open, eye);
        assert!(bytemuck::bytes_of(&expected) == bytemuck::bytes_of(seas.map.as_ref()));
    };
    for x in -36..=36 {
        for z in -36..=36 {
            let seed: i32 = 71 * x + 19 * z;
            if seed.rem_euclid(5) == 0 {
                let water = seed.rem_euclid(937) as f32 / 3.;
                let tones = [water / 3., water / 6., water / 7., water / 9.];
                open.add([x, 0, z], (water, tones));
            }
        }
    }
    let eye = [-0.25, 12.5];
    assert!(open.columns.capacity() <= 2 * WIDE * WIDE);
    check(&open, eye);
    open.columns.reserve(3 * WIDE * WIDE);
    assert!(open.columns.capacity() > 2 * WIDE * WIDE);
    for x in -36..=36 {
        for z in -36..=36 {
            open.add([x, 1, z], (120.1, [11.2, 37., 71.9, 0.]));
        }
    }
    let full = (256., [0., 0., 256., 0.]);
    open.add([0; 3], full);
    check(&open, eye);
    check(&open, [511., -518.]);
    open.remove([0; 3], full);
    check(&open, eye);
}

#[test]
fn uploads_follow_columns_changes_and_profile_switches() {
    let mut open = Open::default();
    let mut seas = Seas::new();
    assert!(seas.follow(&open, [1., 1.], false));
    assert!(!seas.follow(&open, [15., 1.], false));
    assert!(seas.follow(&open, [15., 1.], true));
    assert!(!seas.follow(&open, [15., 2.], true));
    assert!(seas.follow(&open, [16., 2.], true));
    open.add([0; 3], (256., [256., 0., 0., 0.]));
    assert!(seas.follow(&open, [16., 2.], true));
    assert!(!seas.follow(&open, [16., 2.], true));
}
