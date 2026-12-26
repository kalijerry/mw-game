//! 雨雪下落的画面检查。

use super::*;
use mw_scene::voxel::rain::Precipitation;

/// 各档都画雨；关掉效果、雨停或整片有遮挡时，画面和没下雨一样。
#[test]
fn rain_falls_only_under_open_sky() {
    for pack in [
        ShaderPack::builtin(),
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
    ] {
        let Some(mut r) = open(&pack) else { return };
        let look = Vec3::new(0., -0.5, 0.8);
        let mut fall = |amount: f32, roof: bool, effects: Effects, kind: Precipitation| {
            let mut cover = RainCover::default();
            cover.refresh(
                [8., 10., -5.],
                1,
                |[_, y, _]| Some(!roof && y >= 1),
                |_| 0.,
                |_, _| kind,
            );
            r.voxels().expect("区块").0.set_rain(amount, &cover, 0.);
            shot(&mut r, effects, 0.42, look)
        };
        let snow = fall(1., false, Effects::ALL, Precipitation::Snow);
        let none = fall(1., false, Effects::ALL, Precipitation::None);
        let mut rain = |amount, roof, effects| fall(amount, roof, effects, Precipitation::Rain);
        let dry = rain(0., false, Effects::ALL);
        let wet = rain(1., false, Effects::ALL);
        assert!(wet != dry, "{:?} 没画出雨", pack.tier);
        assert!(snow != dry && snow != wet, "{:?} 没画出雪", pack.tier);
        assert!(none == dry, "干燥地区不该落东西");
        assert!(dry == rain(1., true, Effects::ALL), "屋顶下漏雨");
        assert!(dry == rain(1., false, Effects::ALL.without(Effects::RAIN)));
        assert!(dry == rain(0., false, Effects::ALL), "雨停后还有雨丝");
    }
}

/// 相机在第 10 格。水在下方时与同高的实底池比较，水在上方时雨雪和水花都不应落进室内。
#[test]
fn a_thin_layer_stops_rain_and_snow_from_both_views() {
    let Some(mut r) = open(&ShaderPack::builtin_low()) else {
        eprintln!("无离屏设备，跳过薄水层画面检查");
        return;
    };
    let mut draw = |kind, water, solid: bool| {
        let mut cover = RainCover::default();
        cover.refresh(
            [8., 10., -5.],
            4,
            |[_, y, _]| Some(y > 0 && if solid { y > water } else { y != water }),
            |[_, y, _]| if y == water + 1 { 0.225 } else { 0. },
            |_, _| kind,
        );
        r.voxels().unwrap().0.set_rain(1., &cover, 10.);
        shot(&mut r, Effects::ALL, 0.42, Vec3::new(0., -0.5, 0.8))
    };
    let dry = draw(Precipitation::None, 5, true);
    for kind in [Precipitation::Rain, Precipitation::Snow] {
        let above = draw(kind, 5, false);
        let inside = draw(kind, 21, false);
        assert!(above != dry, "{kind:?} 水面上方应有降水");
        assert!(above == draw(kind, 5, true), "{kind:?} 水层下透出降水");
        assert!(inside == dry, "{kind:?} 室内有降水或水花");
        if let Some(folder) = std::env::var_os("MW_RAIN_SHOTS") {
            let folder = std::path::PathBuf::from(folder);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("{kind:?}-above.png")), above).unwrap();
            std::fs::write(folder.join(format!("{kind:?}-inside.png")), inside).unwrap();
        }
    }
    eprintln!("薄水层上方和室内的雨雪画面对照通过");
}
