//! 从 `stellar_alloy_reflection` 拆出：`region_mean`、`setup`、`offscreen_lamps_reflect_brightly_on_stellar_alloy_wall` 等。

use super::*;

pub(super) fn region_mean(px: &[u8], x0: u32, x1: u32, y0: u32, y1: u32) -> f64 {
    let mut sum = 0.0;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * SIZE[0] + x) * 4) as usize;
            sum += 0.2126 * f64::from(px[i])
                + 0.7152 * f64::from(px[i + 1])
                + 0.0722 * f64::from(px[i + 2]);
            count += 1;
        }
    }
    sum / count.max(1) as f64
}

pub(super) fn setup(behind_lamps: bool, flat_alloy: bool) -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.enable_voxels(&load_tiles(flat_alloy), &ShaderPack::builtin_top())
        .expect("enable");
    r.time_of_day = 0.45;
    let (mesh, cells, mats) = build_scene(behind_lamps);
    let (v, dev) = r.voxels().expect("voxels");
    v.upload(dev, &[mesh]);
    let mut grid = r.grid_writer().expect("grid");
    grid.set_materials(mats);
    grid.set([0; 3], &cells);
    Some(r)
}

#[test]
fn offscreen_lamps_reflect_brightly_on_stellar_alloy_wall() {
    let (Some(mut dark), Some(mut lit)) = (setup(false, false), setup(true, false)) else {
        return;
    };
    let (eye, fwd) = (Vec3::new(7.5, 3.2, 4.0), Vec3::new(0.0, -0.05, 1.0));
    let dark_mean = region_mean(&render_rgb(&mut dark, eye, fwd), 125, 195, 70, 108);
    let lit_mean = region_mean(&render_rgb(&mut lit, eye, fwd), 125, 195, 70, 108);
    assert!(
        lit_mean > dark_mean + 20.0,
        "offscreen lamps crushed in alloy reflection: dark={dark_mean:.2} lit={lit_mean:.2}"
    );
}

#[test]
fn alloy_floor_reflection_matches_flat_surface_without_striping_or_blotches() {
    // 保留原来的涂漆网格对照。桌面端按材质图绿色通道的均值换算，
    // 合金的每个像素都是 255，网格中对应满金属度 15。
    for metal in [0, 15] {
        check_alloy_floor(metal);
    }
}

fn check_alloy_floor(metal: u8) {
    let (Some(mut r), Some(mut ref_r)) = (setup(false, false), setup(false, true)) else {
        return;
    };
    for gpu in [&mut r, &mut ref_r] {
        let mut materials = build_scene(false).2;
        materials[usize::from(ALLOY)].metal = metal;
        gpu.grid_writer().unwrap().set_materials(materials);
    }
    let (eye, fwd) = (Vec3::new(7.5, 3.2, 4.0), Vec3::new(0.0, -0.05, 1.0));
    let (px, ref_px) = (
        render_rgb(&mut r, eye, fwd),
        render_rgb(&mut ref_r, eye, fwd),
    );
    // Row-by-row floor reflection must track a uniform alloy reference without barcode tearing.
    let max_row_diff = (132..164)
        .map(|y| {
            (region_mean(&px, 130, 190, y, y + 1) - region_mean(&ref_px, 130, 190, y, y + 1)).abs()
        })
        .fold(0.0f64, f64::max);
    assert!(
        max_row_diff < 12.0,
        "合金地板与均匀参照的最大行亮度差为 {max_row_diff:.2}，网格金属度 {metal}"
    );
    let _ = render_rgb(&mut r, eye, Vec3::new(0.45, -0.05, 0.89));
    let back_px = render_rgb(&mut r, eye, fwd);
    let (before, after) = (
        region_mean(&px, 110, 210, 60, 108),
        region_mean(&back_px, 110, 210, 60, 108),
    );
    assert!(
        (before - after).abs() < 8.0 && after > 30.0,
        "转回视角后合金墙亮度不稳，网格金属度 {metal}，之前 {before:.2}，之后 {after:.2}"
    );
}

/// 太阳照着的合金地面映在合金墙上：按它映着天空算，不像刷了漆那样自己受光、亮成一块。
#[test]
fn sunlit_alloy_is_not_a_bright_patch_in_its_neighbour() {
    let Some(mut r) = setup(false, false) else {
        return;
    };
    let mut seen = |metal| {
        let mut materials = build_scene(false).2;
        materials[usize::from(ALLOY)].metal = metal;
        r.grid_writer().expect("grid").set_materials(materials);
        let (eye, fwd) = (Vec3::new(7.5, 5.5, 8.0), Vec3::new(0.0, -0.4, 1.0));
        region_mean(&render_rgb(&mut r, eye, fwd), 110, 210, 100, 140)
    };
    let (painted, metal) = (seen(0), seen(15));
    assert!(metal < painted - 20.0, "刷漆 {painted:.2}，金属 {metal:.2}");
}
