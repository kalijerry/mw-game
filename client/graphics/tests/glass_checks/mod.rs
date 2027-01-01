//! 双界面折射走水后的透明遍，切换模式和调高反射率无需重新上传网格。
use super::*;
use mw_graphics::voxel::GlassOptics;

fn back(y: f32) -> MeshPart {
    let mut p = sheet(y, ICE, 0);
    p.indices.reverse();
    for v in &mut p.vertices {
        v.normal = 3;
    }
    p
}

#[test]
fn submerged_glass_keeps_the_same_order_after_changing_modes() {
    let Some(mut r) = renderer_of(
        Inside {
            tint: [244, 186, 172],
            cloudy: 0,
        },
        0,
    ) else {
        return;
    };
    let scene = ground(
        1,
        &[
            sheet(6., WATER, flags::LIQUID | flags::FINE_UV),
            sheet(5., ICE, 0),
            back(4.),
            sheet(3., ICE, 0),
            back(2.),
        ],
    );
    let mut view = |mode, reflection, name: &str| {
        r.voxels().unwrap().0.set_glass_optics(GlassOptics {
            mode: Some(mode),
            reflection,
            glass_focus: 0.,
            ice_focus: 0.,
        });
        shot(&mut r, name, &scene, &[]).1
    };
    let plain = view(0, 0.04, "original");
    let full = view(2, 0.04, "dual");
    let mirror = view(1, 1., "silver");
    let again = view(0, 0.04, "back");
    assert!(plain != full, "水面后应看见折射");
    assert!(full != mirror, "切到镜面后透射量应该变化");
    assert!(plain == again, "关掉后应恢复原图");
}

/// 中性底板隔离透射量，避免天空倒影主导偏暗的绿色通道。
#[test]
fn clear_glass_is_nearly_invisible() {
    let mut set = tiles(
        Inside {
            tint: [255; 3],
            cloudy: 0,
        },
        0,
    );
    for pixel in set.layers[3].chunks_exact_mut(4) {
        pixel[..3].fill(200);
    }
    let Some(mut r) = renderer_for(&set) else {
        return;
    };
    let (bare, open) = shot(&mut r, "no glass", &ground(1, &[]), &[]);
    let (clear, seen) = shot(&mut r, "clear glass", &ground(2, &[sheet(4., ICE, 0)]), &[]);
    assert!(open != seen, "玻璃没有画出来");
    for (a, b) in bare.iter().zip(clear) {
        assert!((a - b).abs() < a * 0.15, "{bare:?} {clear:?}");
    }
}

/// 染色仍使用原来的彩色底板。比较同一场景放置玻璃前后的红蓝比和红通道亮度。
#[test]
fn stained_glass_tints_what_is_behind() {
    let Some(mut r) = renderer_of(
        Inside {
            tint: [255, 60, 60],
            cloudy: 0,
        },
        0,
    ) else {
        return;
    };
    let (bare, _) = shot(&mut r, "before red", &ground(1, &[]), &[]);
    let (red, _) = shot(&mut r, "red glass", &ground(2, &[sheet(4., ICE, 0)]), &[]);
    let share = |c: [f32; 3]| c[0] / c[2].max(1.);
    assert!(share(red) > share(bare) * 1.5, "{bare:?} {red:?}");
    assert!(red[0] < bare[0] * 1.15, "{bare:?} {red:?}");
}
