use super::surface::*;
use mw_scene::voxel::glow::{Glow, Soaks};

const OPAQUE: Glow = Glow {
    translucency: 0.,
    emission: 1.,
    soaks: Soaks::No,
    inside: None,
};

/// 4×4 的图，`pixel` 给出每个像素的材质。
fn four(pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    (0..16).flat_map(|i| pixel(i % 4, i / 4)).collect()
}

fn texel(level: &[u8], i: usize) -> [u8; 4] {
    level[i * 4..i * 4 + 4].try_into().unwrap()
}

#[test]
fn a_tile_without_a_map_is_flat_rough_and_marked() {
    let s = Surface::new(None, 1, 1, OPAQUE);
    assert_eq!(s, Surface::default());
    let made = mips(&s, &[255; 16], 4);
    assert_eq!((made.material.len(), made.detail.len()), (3, 3));
    for level in &made.material {
        assert_eq!(texel(level, 0), [230, 0, 0, 0]);
    }
    for level in &made.detail {
        assert_eq!(texel(level, 0), [128, 128, 0, 255]);
    }
}

#[test]
fn a_groove_tilts_its_neighbours_and_is_darker() {
    // 第 1 列是凹槽。
    let map = four(|x, _| [0, 0, 0, if x == 1 { 127 } else { 255 }]);
    let made = mips(&Surface::new(Some(map), 1, 1, OPAQUE), &[255; 16], 4);
    let d = &made.detail[0];
    assert!(texel(d, 0)[0] > 140, "左边的像素朝右下方的槽倾斜");
    assert!(texel(d, 2)[0] < 116, "右边的像素朝左倾斜");
    assert_eq!(texel(d, 1)[..2], [128, 128], "槽底是平的");
    assert!(texel(d, 1)[3] < 255 && texel(d, 0)[3] == 255);
}

#[test]
fn bumps_become_roughness_with_distance() {
    // 竖条纹，抹光的金属：远处法线互相抵消，只能变粗糙。
    let map = four(|x, _| [230, 255, 0, if x % 4 < 2 { 255 } else { 128 }]);
    let made = mips(&Surface::new(Some(map), 1, 1, OPAQUE), &[255; 16], 4);
    let near = texel(&made.material[0], 0)[0];
    let far = texel(&made.material[2], 0)[0];
    assert!(far > near + 40, "{near} {far}");
    assert_eq!(texel(&made.detail[2], 0)[..2], [128, 128]);
    let flat = four(|_, _| [230, 255, 0, 255]);
    let made = mips(&Surface::new(Some(flat), 1, 1, OPAQUE), &[255; 16], 4);
    assert_eq!(
        texel(&made.material[0], 0),
        texel(&made.material[2], 0),
        "平的不变"
    );
}

#[test]
fn clear_texels_do_not_count() {
    let cover: Vec<u8> = (0..16).map(|i| if i % 4 < 2 { 255 } else { 0 }).collect();
    let map = four(|x, _| if x < 2 { [255, 255, 0, 255] } else { [0; 4] });
    let made = mips(&Surface::new(Some(map), 1, 1, OPAQUE), &cover, 4);
    assert_eq!(
        texel(&made.detail[0], 1)[..2],
        [128, 128],
        "透明的邻居不算台阶"
    );
    assert_eq!(texel(&made.material[2], 0)[1], 255);
}

#[test]
fn enlarged_tiles_keep_one_normal_per_drawn_pixel() {
    // 2×2 的图放大一倍，坡度应与原尺寸相同。
    let small: Vec<u8> = [255u8, 128, 255, 128]
        .iter()
        .flat_map(|&h| [0, 0, 0, h])
        .collect();
    let big = four(|x, _| [0, 0, 0, if x < 2 { 255 } else { 128 }]);
    let one = mips(&Surface::new(Some(small), 1, 1, OPAQUE), &[255; 4], 2);
    let two = mips(&Surface::new(Some(big), 2, 1, OPAQUE), &[255; 16], 4);
    let slopes = |made: &SurfaceMips, i| texel(&made.detail[0], i)[..2].to_vec();
    assert_eq!(slopes(&one, 0), slopes(&two, 0));
    assert_eq!(slopes(&two, 0), slopes(&two, 1));
    // 细节层记着在哪一级走：那一级的高度正好是原来的小图。
    let level = texel(&two.detail[0], 0)[2] & 7;
    assert_eq!((texel(&one.detail[0], 0)[2] & 7, level), (0, 1));
    for i in 0..4 {
        assert_eq!(texel(&one.material[0], i)[3], texel(&two.material[1], i)[3]);
    }
}

#[test]
fn emission_keeps_dim_screens_and_bright_lamps_apart() {
    let glow = |emission| Glow {
        translucency: 0.5,
        emission,
        soaks: Soaks::No,
        inside: None,
    };
    let lit = |e| {
        let map = four(|_, _| [0, 0, 255, 255]);
        let made = mips(&Surface::new(Some(map), 1, 1, glow(e)), &[255; 16], 4);
        let v = f32::from(texel(&made.material[0], 0)[2]) / 255.;
        assert_eq!(texel(&made.detail[0], 0)[2], 128);
        v * v * 64.
    };
    for e in [0.35, 1., 8., 64.] {
        assert!((lit(e) / e - 1.).abs() < 0.06, "{e} {}", lit(e));
    }
}

#[test]
fn soaking_does_not_change_light_through_or_the_drawn_level() {
    let packed = |soaks| {
        let glow = Glow {
            translucency: 0.5,
            emission: 0.,
            soaks,
            inside: None,
        };
        let made = mips(&Surface::new(None, 1, 1, glow), &[255; 16], 4);
        texel(&made.detail[0], 0)[2]
    };
    assert_eq!(packed(Soaks::Turf), packed(Soaks::No) | 8);
    assert_eq!(packed(Soaks::No) >> 4, 8);
}

#[test]
fn emission_only_tells_surfaces_with_glowing_texels_apart() {
    let made = |glowing: u8, emission| {
        let glow = Glow {
            translucency: 0.,
            emission,
            soaks: Soaks::No,
            inside: None,
        };
        let map = four(|x, y| [90, 0, if (x, y) == (0, 0) { glowing } else { 0 }, 255]);
        Surface::new(Some(map), 1, 1, glow)
    };
    // 不发光的图不管哪种方块用，都是同一层。
    assert_eq!(made(0, 0.35), made(0, 1.));
    assert_ne!(made(200, 0.35), made(200, 1.));
}

#[test]
fn soaking_ground_records_its_kind_where_metal_would_be() {
    let kind = |map: Option<Vec<u8>>, soaks| {
        let glow = Glow {
            soaks,
            ..Glow::default()
        };
        let made = mips(&Surface::new(map, 1, 1, glow), &[255; 16], 4);
        let all: Vec<_> = made.material.iter().map(|m| texel(m, 0)[1]).collect();
        assert!(all.iter().all(|&v| v == all[0]), "{all:?}");
        all[0]
    };
    for map in [None, Some(four(|_, _| [90, 0, 0, 255]))] {
        assert_eq!(kind(map.clone(), Soaks::Sand), 0);
        assert_eq!(kind(map.clone(), Soaks::Cloth), 128);
        assert_eq!(kind(map, Soaks::Turf), 255);
    }
}

#[test]
fn continuous_art_is_marked_only_where_one_texel_is_one_pixel() {
    let mark = |texel_size: u32, fine: bool| {
        let map = [0, 0, 0, 255].repeat(16);
        let mut s = Surface::new(Some(map), texel_size, 1, OPAQUE);
        s.fine = fine;
        texel(&mips(&s, &[255; 16], 4).detail[0], 0)[2] & 7
    };
    assert_eq!((mark(1, false), mark(1, true)), (0, 6));
    assert_eq!((mark(2, false), mark(2, true)), (1, 1));
}

#[test]
fn alternating_heights_keep_their_spread_after_the_first_reduction() {
    // 一像素斜纹：每个点的左右同高，上下同高，中心差分得出的法线全朝外。
    let ridges = four(|x, y| [230, 255, 0, [200, 232][((x + y) % 2) as usize]]);
    let made = mips(&Surface::new(Some(ridges), 1, 1, OPAQUE), &[255; 16], 4);
    assert_eq!(texel(&made.material[0], 0), [25, 255, 0, 200]);
    // 每个方向被抹掉的坡度为 (32 / 255) × 0.14 / (2 × 1/4)。
    // 两方向平方和开四次方，感知粗糙度约为 57/255；往后不再重复补偿。
    for level in 1..=2 {
        assert_eq!(texel(&made.material[level], 0), [57, 255, 0, 216]);
        assert_eq!(texel(&made.detail[level], 0)[..2], [128, 128]);
    }
}

#[test]
fn ridges_use_the_drawn_width_and_leave_enlarged_pixels_sharp() {
    let stripes = |step: u32, blocks| {
        let map = four(|x, _| [230, 0, 0, [200, 232][(x / step % 2) as usize]]);
        let s = Surface::new(Some(map), step, blocks, OPAQUE);
        let made = mips(&s, &[255; 16], 4);
        made.material.iter().map(|m| m[0]).collect::<Vec<_>>()
    };
    // 原图放大两倍，或原图横跨两格，画上去的一笔同样宽。
    assert_eq!(stripes(1, 1), [25, 48, 48]);
    assert_eq!(stripes(1, 2), [25, 34, 34]);
    assert_eq!(stripes(2, 1), [25, 25, 34]);
}

#[test]
fn a_sharp_step_is_not_an_alternating_ridge() {
    // 台阶落在缩小区域的正中。两点法线相同，台阶两侧都是平的。
    let map = four(|x, _| [230, 255, 0, if x == 1 || x == 2 { 232 } else { 200 }]);
    let made = mips(&Surface::new(Some(map), 1, 1, OPAQUE), &[255; 16], 4);
    assert_eq!(made.material[1][0], 25);
    assert_ne!(made.detail[1][0], 128);
    assert!(made.material[2][0] > 25);
}

#[test]
fn a_metal_or_cutout_boundary_is_not_a_polished_ridge() {
    let edge = |metal, alpha| {
        let map = four(|x, _| {
            if x.is_multiple_of(2) {
                [230, 255, 255, 200]
            } else {
                [230, metal, 0, 232]
            }
        });
        let cover = [255, alpha].repeat(8);
        let s = Surface::new(Some(map), 1, 1, OPAQUE);
        texel(&mips(&s, &cover, 4).material[2], 0)
    };
    // 满亮遮罩的发光字节是 32，覆盖一半后的线性亮度重新开方得到 23。
    assert_eq!(edge(255, 255), [48, 255, 23, 216]);
    assert_eq!(edge(0, 255), [25, 128, 23, 216]);
    assert_eq!(edge(255, 0), [25, 255, 32, 200]);
    assert_eq!(edge(255, 128)[0], 25);
}

#[test]
fn steep_ridges_are_bounded_and_skip_wettable_or_clear_surfaces() {
    let rough = |soaks, inside| {
        let map = four(|_, y| [255, 0, 0, if y.is_multiple_of(2) { 1 } else { 255 }]);
        let surface = Surface::new(
            Some(map),
            1,
            1,
            Glow {
                soaks,
                inside,
                ..OPAQUE
            },
        );
        mips(&surface, &[255; 16], 4).material[1][0]
    };
    // 即使相邻高度差接近整张图的范围，也只补到 0.01 的四次方根。
    assert_eq!(rough(Soaks::No, None), 81);
    assert_eq!(rough(Soaks::Turf, None), 0);
    assert_eq!(
        rough(
            Soaks::No,
            Some(mw_scene::voxel::glow::Inside {
                tint: [255; 3],
                cloudy: 0
            })
        ),
        0
    );
}

#[test]
fn resolved_diagonal_slopes_do_not_count_twice() {
    let rough = |heights: [u8; 4]| {
        let map = four(|x, y| [230, 255, 0, heights[((x + y) % 4) as usize]]);
        let made = mips(&Surface::new(Some(map), 1, 1, OPAQUE), &[255; 16], 4);
        made.material[1]
            .chunks_exact(4)
            .map(|t| t[0])
            .collect::<Vec<_>>()
    };
    // 奇数行斜纹同时抬高 12，隔一个点的高度差不变，法线仍相同。
    // 第二张的逐点坡度反号，但整片已有的法线方差更大，不能再加一遍。
    assert_eq!(rough([200, 200, 160, 190]), rough([200, 212, 160, 202]));
}
