//! 敌舰打捞在入队和落地之后中断时，开服重放保持同一批物料。

use super::Sector;
use crate::authority::state::AuthorityState;
use crate::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, EnemyShipSpec,
    NewWorldSpec,
};
use anyhow::Result;
use mw_mod_drops::{DropLocation, DropsSnapshot, DROPS_ID};
use mw_space_store::SpaceKey;
use mw_world::ChunkPos;
use std::path::Path;
use std::sync::Arc;

const SECTOR: Sector = (0, 0);

fn open(dir: &Path) -> Result<Arc<AuthorityService>> {
    open_with(dir, [ChunkPos::new(0, 0, 0)])
}

fn open_with(
    dir: &Path,
    chunks: impl IntoIterator<Item = ChunkPos>,
) -> Result<Arc<AuthorityService>> {
    let grants = AuthorityGrants::for_owner(&[9; 32], "打捞测试", chunks.into_iter().collect())?;
    let service = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))?;
    assert!(
        service.recovery_notes().is_empty(),
        "{:?}",
        service.recovery_notes()
    );
    Ok(service)
}

fn wreck_drops(st: &AuthorityState) -> Vec<(u64, String, u32)> {
    let (_, drops) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
    assert_eq!(drops.total_spawned, 15);
    drops
        .drops
        .iter()
        .map(|drop| {
            assert_eq!(drops.location_of(drop.id), DropLocation::overworld());
            let name = &st.catalog.items.names()[drop.item as usize];
            (
                drop.id,
                name.strip_prefix("base:").unwrap_or(name).to_owned(),
                drop.count,
            )
        })
        .collect()
}

#[test]
fn wreck_salvage_replays_once_across_queue_and_release_interruptions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(23)
    };
    create_world_with(dir.path(), &spec)?;

    let service = open(dir.path())?;
    service.stage(|scene| {
        for x in -8..=8 {
            for z in -12..=12 {
                for y in 65..=68 {
                    scene.put([x, y, z], "water")?;
                }
            }
        }
        Ok(())
    })?;
    let key = service.on_sim(|st| {
        let spec = EnemyShipSpec::new("patrol_sloop", 0, 23);
        let key = super::super::spawn_enemy_ship(st, [0, 68, 0], spec, Some(SECTOR))?;
        Ok(SpaceKey(key))
    })?;
    service.save_at_boundary(dir.path())?;

    service.on_sim(move |st| {
        let ship = st.decks.enemies.ships.get_mut(&key).unwrap();
        assert!(!ship.abandoned);
        ship.abandoned = true;
        // 模拟物品表尚不可用，调用正常推进流程入队，但暂不生成掉落。
        let explicit_items = std::mem::replace(&mut st.catalog.explicit_items, false);
        let outcome = st.step_wreck_salvage();
        st.catalog.explicit_items = explicit_items;
        outcome?;
        assert!(st.decks.enemies.pending_salvage.contains_key(&SECTOR));
        Ok(())
    })?;
    service.close();

    let service = open(dir.path())?;
    let released = service.on_sim(move |st| {
        let enemies = &st.decks.enemies;
        assert!(enemies.seen_sectors.contains(&SECTOR));
        assert!(enemies.pending_salvage.contains_key(&SECTOR));
        let ship = &enemies.ships[&key];
        assert!(ship.abandoned);
        assert_eq!(ship.encounter_sector, None);
        let (_, drops) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
        assert_eq!(drops.total_spawned, 0);

        st.step_wreck_salvage()?;
        assert!(st.decks.enemies.pending_salvage.is_empty());
        let drops = wreck_drops(st);
        let items: Vec<_> = drops
            .iter()
            .map(|(_, key, count)| (key.as_str(), *count))
            .collect();
        assert_eq!(
            items,
            [
                ("steel_hull_riveted", 12),
                ("gun_barrel", 2),
                ("gun_loader", 1)
            ]
        );
        Ok(drops)
    })?;
    service.close();

    let service = open(dir.path())?;
    let after_replay = service.on_sim(|st| {
        assert!(st.decks.enemies.pending_salvage.is_empty());
        Ok(wreck_drops(st))
    })?;
    assert_eq!(after_replay, released);
    for _ in 0..3 {
        service.tick()?;
    }
    service.on_sim(move |st| {
        assert!(st.decks.enemies.pending_salvage.is_empty());
        assert_eq!(wreck_drops(st), released);
        Ok(())
    })?;
    service.close();
    Ok(())
}

#[test]
fn naval_pack_wreck_salvage_drops_progression_items_and_records_snapshot() -> Result<()> {
    use mw_packs::naval::{NavalSnapshot, NAVAL_ID};
    let dir = tempfile::tempdir()?;
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::naval(29)
    };
    create_world_with(dir.path(), &spec)?;

    let spawn_chunks = [
        mw_world::BlockPos::new(0, 63, 0).chunk(),
        mw_world::BlockPos::new(0, 64, 0).chunk(),
    ];
    let service = open_with(dir.path(), spawn_chunks)?;
    service.stage(|scene| {
        for x in -8..=8 {
            for z in -12..=12 {
                for y in 65..=68 {
                    scene.put([x, y, z], "water")?;
                }
            }
        }
        Ok(())
    })?;
    let key = service.on_sim(|st| {
        let (_, snap) = st.world.snapshot_of::<NavalSnapshot>(NAVAL_ID).unwrap();
        assert!(snap.starter_placed);
        assert_eq!(snap.sunk_by_tier, [0, 0, 0]);
        assert_eq!(snap.salvaged_wrecks, 0);
        let spec = EnemyShipSpec::new("patrol_sloop", 0, 29);
        let key = super::super::spawn_enemy_ship(st, [0, 68, 0], spec, Some(SECTOR))?;
        Ok(SpaceKey(key))
    })?;
    service.on_sim(move |st| {
        st.quests_for_test(&["naval:salvage"]);
        let ship = st.decks.enemies.ships.get_mut(&key).unwrap();
        ship.abandoned = true;
        st.step_wreck_salvage()?;
        let (_, drops) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
        let items: Vec<_> = drops
            .drops
            .iter()
            .map(|drop| {
                let name = &st.catalog.items.names()[drop.item as usize];
                (
                    name.strip_prefix("base:").unwrap_or(name).to_owned(),
                    drop.count,
                )
            })
            .collect();
        let got: Vec<_> = items.iter().map(|(k, c)| (k.as_str(), *c)).collect();
        assert_eq!(
            got,
            [
                ("salvage_steel", 8),
                ("salvage_breech", 1),
                ("steel_hull_riveted", 12),
                ("gun_barrel", 2),
                ("gun_loader", 1),
            ]
        );
        let (_, snap) = st.world.snapshot_of::<NavalSnapshot>(NAVAL_ID).unwrap();
        assert_eq!(snap.sunk_by_tier, [1, 0, 0]);
        assert_eq!(snap.salvaged_wrecks, 1);
        assert!(st.quest_done_for_test("naval:salvage"));
        Ok(())
    })?;
    service.save_at_boundary(dir.path())?;
    service.close();

    let reopened = open_with(dir.path(), spawn_chunks)?;
    reopened.on_sim(|st| {
        let (_, snap) = st.world.snapshot_of::<NavalSnapshot>(NAVAL_ID).unwrap();
        assert!(snap.starter_placed);
        assert_eq!(snap.sunk_by_tier, [1, 0, 0]);
        assert_eq!(snap.salvaged_wrecks, 1);
        Ok(())
    })?;
    reopened.close();
    Ok(())
}
