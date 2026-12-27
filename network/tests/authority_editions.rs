//! 版本随存档走：轻量版建出来、重开都在清单里，完整版世界不多任何记录。

use anyhow::Result;
use mw_network::authority::{
    create_world_with, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
    NewWorldSpec,
};
use mw_packs::Edition;
use mw_save::{ChunkStore, DirStore};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, Registry};
use std::path::Path;

fn edition_of(dir: &Path) -> Result<Edition> {
    let mut grants = AuthorityGrants::new();
    let ticket = hash_ticket(&[5; 32]);
    grants.grant(ticket, PlayerId(1), 1, ChunkPos::new(0, 0, 0))?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))?;
    let edition = Edition::of_packs(auth.requirements().required.iter().map(|p| p.id.as_str()));
    auth.save_at_boundary(dir)?;
    Ok(edition)
}

#[test]
fn the_edition_chosen_at_creation_survives_reopening() -> Result<()> {
    for edition in Edition::ALL {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("world");
        let spec = NewWorldSpec {
            edition,
            preset: "flat".to_owned(),
            ..NewWorldSpec::new(7)
        };
        create_world_with(&dir, &spec)?;
        // 授权玩家的出生区块要在盘上，新世界里还没有。
        let mut store = DirStore::open(&dir, &Registry::new())?;
        store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
        store.flush()?;
        drop(store);
        assert_eq!(edition_of(&dir)?, edition, "第一次打开");
        assert_eq!(edition_of(&dir)?, edition, "存档后重开");
    }
    Ok(())
}

#[test]
fn light_needs_the_industry_packs() {
    let tmp = tempfile::tempdir().unwrap();
    let spec = NewWorldSpec {
        edition: Edition::Light,
        packs: Some(Vec::new()),
        ..NewWorldSpec::new(7)
    };
    assert!(create_world_with(&tmp.path().join("world"), &spec).is_err());
}

#[test]
fn a_sky_world_always_uses_the_island_preset() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        edition: Edition::Sky,
        ..NewWorldSpec::new(7)
    };
    assert_eq!(create_world_with(&dir, &spec)?, [0, 64, 0]);
    let meta = mw_save::read_world_meta(&dir)?;
    assert_eq!(meta.records["generator.preset"], "skyblock");
    Ok(())
}
