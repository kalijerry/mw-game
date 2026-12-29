//! 敌舰接线集成测试：三种蓝图下水浮稳、炮塔装配、自定义难度、清理与存档读回不丢不重。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, EnemyShipSpec,
    NewWorldSpec, ENEMY_BLUEPRINT_IDS,
};
use mw_world::{ChunkPos, Coord};
use std::path::Path;
use std::sync::Arc;

fn open(dir: &Path) -> Arc<AuthorityService> {
    let grants = AuthorityGrants::for_owner(&[9; 32], "enemy", [ChunkPos::new(0, 0, 0)].into())
        .expect("grants");
    AuthorityService::open(AuthorityConfig::from_saved(dir, grants)).expect("open")
}

fn fill_sea(service: &AuthorityService, half_x: Coord, half_z: Coord, water_y: Coord) {
    service
        .stage(move |scene| {
            for x in -half_x..=half_x {
                for z in -half_z..=half_z {
                    scene.put([x, water_y - 4, z], "stone")?;
                    for y in (water_y - 3)..=water_y {
                        scene.put([x, y, z], "water")?;
                    }
                }
            }
            Ok(())
        })
        .expect("fill sea");
}

#[test]
fn all_blueprints_spawn_float_dry_and_scrap_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(11)
    };
    create_world_with(dir.path(), &spec).expect("world");
    let service = open(dir.path());
    let water_y: Coord = 66;
    fill_sea(&service, 36, 18, water_y);

    let spawned = service
        .stage(move |scene| {
            let mut ids = Vec::new();
            for (i, bp) in ENEMY_BLUEPRINT_IDS.iter().enumerate() {
                let x = -22 + i as Coord * 22;
                ids.push(scene.spawn_enemy_ship([x, water_y, 0], bp, 0, 100 + i as u64)?);
            }
            scene.beats(40)?;
            let views = scene.enemy_ships()?;
            Ok((ids, views))
        })
        .expect("spawn all blueprints");

    assert_eq!(spawned.1.len(), 3, "三种蓝图都要在场：{:?}", spawned.1);
    for (view, bp) in spawned.1.iter().zip(ENEMY_BLUEPRINT_IDS.iter()) {
        assert_eq!(view.blueprint, *bp);
        assert!(!view.abandoned, "{bp} 开场不应弃船");
        assert!(view.flooding < 0.05, "{bp} 开场不应进水：{view:?}");
        assert_eq!(view.mobility, 1.0, "{bp} 开场动力应完好：{view:?}");
        assert!(
            view.ammo.iter().sum::<u64>() > 0,
            "{bp} 应配备弹药：{view:?}"
        );
    }

    // 仅清理西侧一艘，另外两艘保留。
    let removed = service
        .stage(|scene| {
            let gone = scene.scrap_enemy_ships([-34, -20], [-11, 20])?;
            let left = scene.enemy_ships()?;
            Ok((gone, left))
        })
        .expect("scrap one");
    assert_eq!(removed.0, 1);
    assert_eq!(removed.1.len(), 2);

    // 全部清场后无残留。
    let cleared = service
        .stage(|scene| {
            let gone = scene.scrap_enemy_ships([-60, -40], [60, 40])?;
            let left = scene.enemy_ships()?;
            Ok((gone, left))
        })
        .expect("scrap rest");
    assert_eq!(cleared.0, 2);
    assert!(cleared.1.is_empty());
    service.close();
}

#[test]
fn enemy_ships_persist_across_save_and_reload_without_loss_or_duplication() {
    let dir = tempfile::tempdir().unwrap();
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(23)
    };
    create_world_with(dir.path(), &spec).expect("world");
    let water_y: Coord = 66;
    let service = open(dir.path());
    fill_sea(&service, 28, 16, water_y);

    let before = service
        .stage(move |scene| {
            let mut custom = EnemyShipSpec::new("iron_gunboat", 1, 777);
            custom.skill = Some(2);
            custom.style = Some(0);
            custom.tier = Some(2);
            let k1 = scene.spawn_enemy_ship_with([-12, water_y, 0], custom)?;
            let k2 = scene.spawn_enemy_ship([12, water_y, 0], "patrol_sloop", 2, 888)?;
            assert!(scene
                .spawn_enemy_ship([0, water_y, 0], "unknown_hull", 0, 1)
                .is_err());
            scene.beats(20)?;
            Ok((k1, k2, scene.enemy_ships()?))
        })
        .expect("stage before save");
    assert_eq!(before.2.len(), 2);
    service.save_at_boundary(dir.path()).expect("save");
    service.close();

    let reopened = open(dir.path());
    let after = reopened
        .stage(|scene| {
            scene.beats(10)?;
            scene.enemy_ships()
        })
        .expect("reopen");
    assert_eq!(after.len(), 2, "读档后敌舰数量不应丢也不应重：{after:?}");
    for (old, new) in before.2.iter().zip(after.iter()) {
        assert_eq!(old.key, new.key);
        assert_eq!(old.blueprint, new.blueprint);
        assert_eq!(old.tier, new.tier);
        assert_eq!(old.ammo, new.ammo);
        assert_eq!(old.phase, new.phase);
        assert_eq!(old.abandoned, new.abandoned);
        assert!(
            (old.pos[0] - new.pos[0]).abs() < 2.0 && (old.pos[2] - new.pos[2]).abs() < 2.0,
            "读档后敌舰位置偏移过大：{old:?} -> {new:?}"
        );
    }
    let gone = reopened
        .stage(|scene| scene.scrap_enemy_ships([-50, -50], [50, 50]))
        .expect("scrap after reload");
    assert_eq!(gone, 2);
    reopened.save_at_boundary(dir.path()).expect("save cleared");
    reopened.close();

    let final_open = open(dir.path());
    let left = final_open
        .stage(|scene| scene.enemy_ships())
        .expect("check empty");
    assert!(left.is_empty(), "清场后存盘重开不应复活敌舰：{left:?}");
    final_open.close();
}
