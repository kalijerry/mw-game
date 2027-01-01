//! `mw-showcase` 纯 CPU 接线与契约集成测试：
//! 覆盖报告判定、高 64 位 [`Coord`] 坐标保真、样板厂房目录一致性、
//! 静态场景常量以及本地服务器布景入口的错误边界。

use mw_showcase::{
    campus, nuclear, park_named, running_hall, sky_towers, vista, world, ZoneReport,
};
use mw_world::{coord, BlockPos, Coord};
use mw_worldgen::FLAT_PRESET;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// 临时目录守卫：无论测试通过或 panic 都清理目录。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("mw-showcase-wiring-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn zone_report_default_and_failed_prefix_rules() {
    let empty = ZoneReport::default();
    assert!(empty.id.is_empty());
    assert!(empty.title.is_empty());
    assert_eq!(empty.center, [coord(0), coord(0), coord(0)]);
    assert!(!empty.failed());

    let ok_only = ZoneReport {
        id: "demo".into(),
        center: [coord(16), coord(64), coord(-32)],
        title: "ok report".into(),
        lines: vec!["ok unit a".into(), " FAIL leading space".into()],
    };
    assert!(!ok_only.failed());

    let with_fail = ZoneReport {
        lines: vec!["ok unit a".into(), "FAIL unit b".into()],
        ..ok_only.clone()
    };
    assert!(with_fail.failed());
    assert_eq!(with_fail.center, ok_only.center);
}

#[test]
fn zone_report_preserves_high_64bit_coords() {
    let far_pos: Coord = 1_i64 << 40;
    let far_neg: Coord = -(1_i64 << 40);
    let centers: [[Coord; 3]; 3] = [
        [far_pos, coord(64), far_neg],
        [Coord::MAX, coord(0), Coord::MIN],
        [far_neg + 17, far_pos - 3, coord(-200)],
    ];

    for center in centers {
        let report = ZoneReport {
            id: "far".into(),
            center,
            title: "high coord".into(),
            lines: vec!["ok".into()],
        };
        let cloned = report.clone();
        assert_eq!(cloned.center, center);
        assert!(format!("{cloned:?}").contains(&center[0].to_string()));
        assert!(!cloned.failed());
    }
}

#[test]
fn running_hall_catalog_is_unique_and_fully_wired() {
    assert_eq!(running_hall::ALL.len(), 16);

    let mut ids = BTreeSet::new();
    let mut origins = BTreeSet::new();
    for sample in running_hall::ALL {
        assert!(!sample.id.is_empty());
        assert!(ids.insert(sample.id), "重复的样板厂房标识：{}", sample.id);
        assert!(!sample.name.is_empty(), "{}", sample.id);
        assert!(!sample.title.is_empty(), "{}", sample.id);
        assert!(!sample.product.1.is_empty(), "{}", sample.id);
        assert!(sample.warm_ms > 0, "{}", sample.id);

        // 图纸可解析且标识一致。
        let print = sample.print();
        assert_eq!(print.id, sample.print, "{}", sample.id);
        assert!(
            origins.insert((sample.origin.x, sample.origin.y, sample.origin.z)),
            "样板厂房 {} 与其他样板共用原点 {:?}",
            sample.id,
            sample.origin
        );

        // 供料和液体条目非空且数量为正。
        for &(_, key, amount) in sample.goods {
            assert!(!key.is_empty(), "{}", sample.id);
            assert!(amount > 0, "{} good {key}", sample.id);
        }
        for &(_, key, ml) in sample.fluids {
            assert!(!key.is_empty(), "{}", sample.id);
            assert!(ml > 0, "{} fluid {key}", sample.id);
        }

        // 停放载具图纸必须存在。
        for &(_, vehicle) in sample.parked {
            assert!(
                mw_vehicle_plan::plan(vehicle).is_some(),
                "{} 缺少载具图纸 {vehicle}",
                sample.id
            );
        }

        // 至少一条机位，且每条非空行包含标签与 6 个有限数值参数。
        let views: Vec<&str> = sample
            .views
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert!(!views.is_empty(), "{} 缺少机位", sample.id);
        for line in views {
            let parts: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(parts.len(), 7, "{} 机位格式错误：{line}", sample.id);
            assert!(!parts[0].is_empty(), "{}", sample.id);
            for raw in &parts[1..] {
                let v: f64 = raw
                    .parse()
                    .unwrap_or_else(|_| panic!("{} 机位数值无法解析：{line}", sample.id));
                assert!(v.is_finite(), "{} 机位出现非有限值：{line}", sample.id);
            }
        }
    }
}

#[test]
fn static_scene_constants_match_expected_layout() {
    assert_eq!(
        nuclear::CENTER,
        BlockPos::new(coord(0), coord(64), coord(-200))
    );
    assert_eq!(sky_towers::VIEW_CHUNKS, 21);
    assert_eq!(campus::VIEWS_FILE, "campus-views.txt");
}

#[test]
fn build_named_rejects_unknown_ids_without_creating_dirs() {
    let temp = TempDir::new("bad-names");
    let out = temp.path();

    let campus_err = campus::build_named("no_such_campus", out).unwrap_err();
    assert!(campus_err.contains("no_such_campus"), "{campus_err}");
    assert!(campus_err.contains("nuclear"), "{campus_err}");
    for sample in running_hall::ALL {
        assert!(
            campus_err.contains(sample.id),
            "错误提示缺少厂房 {}：{campus_err}",
            sample.id
        );
    }
    assert!(!out.exists(), "未知厂区不应创建输出目录");

    let vista_err = vista::build_named("no_such_vista", out).unwrap_err();
    assert!(vista_err.contains("no_such_vista"), "{vista_err}");
    assert!(!out.exists(), "未知景观不应创建输出目录");

    // `campus-` 前缀应转发给 `campus::build_named`。
    let routed_err = vista::build_named("campus-no_such_campus", out).unwrap_err();
    assert_eq!(routed_err, campus_err);
    assert!(!out.exists(), "转发的未知厂区不应创建输出目录");
}

#[test]
fn scene_wiring_rejects_bad_slug_unaligned_shift_and_unknown_vehicle() {
    let temp = TempDir::new("scene-errors");
    let result = world::create(temp.path(), FLAT_PRESET, |scene| {
        let bad_slug = campus::stage(scene, "no_such_campus").unwrap_err();
        let bad_slug_again = campus::stage(scene, "no_such_campus").unwrap_err();
        assert_eq!(bad_slug.to_string(), bad_slug_again.to_string());

        let unaligned_campus = campus::stage_at(scene, "silicon", [1, 0]).unwrap_err();
        assert!(
            unaligned_campus.to_string().contains("整区块"),
            "{unaligned_campus}"
        );

        let unaligned_towers = sky_towers::stage_at(scene, [0, 3]).unwrap_err();
        assert!(
            unaligned_towers.to_string().contains("整区块"),
            "{unaligned_towers}"
        );

        let bad_vehicle = park_named(
            scene,
            BlockPos::new(coord(0), coord(64), coord(0)),
            "no_such_vehicle",
        )
        .unwrap_err();
        assert!(
            bad_vehicle.to_string().contains("no_such_vehicle"),
            "{bad_vehicle}"
        );
        Ok(())
    });
    result.unwrap();
}
