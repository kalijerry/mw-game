//! 轻量版和空岛版的硅板配方要把煤或木炭放进熔炉原料格；完整版没有这条配方，原料格不收。
//! 按建世界时选的版本开服，走联机命令。

use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_mod_containers::Containers;
use mw_network::{
    authority::{
        create_world_with, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
        CommandPerm, NewWorldSpec,
    },
    identity::Identity,
    Mode,
};
use mw_packs::Edition;
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, Registry};
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::give;
use support::life::start_with;

/// 只用来读熔炉回复的物品表，列的是这里会进熔炉的物品。
fn items() -> Arc<ItemRegistry> {
    let keys = ["sand", "coal", "charcoal", "glass", "vault_silicon"];
    let rows = keys.map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material"}}"#));
    let json = format!(r#"{{"items":[{}]}}"#, rows.join(","));
    Arc::new(ItemRegistry::from_json(&json).expect("物品表"))
}

fn container(at: [Coord; 3], slot: u16, count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos: at,
        kind: 1,
        slot,
        count,
        expect_rev: 0,
    }
}

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

/// 建一个该版本的世界，在出生点旁放下熔炉：背包格 0 熔炉、1 沙子、2 `input`、3 煤
/// （`input` 就是煤时并在格 2）。
async fn up(edition: Edition, input: &str) -> Result<(tempfile::TempDir, Up, [Coord; 3])> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let spec = NewWorldSpec {
        edition,
        preset: "flat".to_owned(),
        ..NewWorldSpec::new(7)
    };
    let spawn = create_world_with(&dir, &spec)?;
    // 授权玩家的出生区块要在盘上，新世界里还没有；放一个空的，熔炉不靠地形。
    let chunk = ChunkPos::new(0, spawn[1].div_euclid(16), 0);
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(chunk, &Chunk::default());
    store.flush()?;
    drop(store);
    let tune = |cfg: &mut AuthorityConfig| {
        *cfg = AuthorityConfig::from_saved(&dir, cfg.grants.clone());
        cfg.tick_ms = 1000;
    };
    // 授权给出生点所在的区块。
    let mut allowed = AuthorityGrants::new();
    let player = PlayerId(support::life::P);
    allowed.grant(hash_ticket(&support::life::A), player, 1, chunk)?;
    allowed.grant_commands(player, [CommandPerm::Give]);
    let u = start_with(&dir, &id, allowed, tune).await?.0;
    for (op, item, n) in [
        (1, "furnace", 1),
        (2, "sand", 4),
        (3, input, 2),
        (4, "coal", 2),
    ] {
        give(&u.client, op, item, n)
            .await
            .map_err(|e| e.context(format!("give {item} {edition:?}")))?;
    }
    let at = [spawn[0] + 2, spawn[1], spawn[2]];
    let place = AuthorityCommand::PlaceBlock {
        pos: at,
        block: "base:furnace".into(),
    };
    u.client
        .submit_command(Mode::Tcp, OpId(1), &place)
        .await
        .map_err(|e| e.context(format!("place {at:?} spawn {spawn:?} {edition:?}")))?;
    Ok((home, u, at))
}

#[tokio::test]
async fn light_and_sky_burn_silicon_with_coal_or_charcoal_in_the_input() -> Result<()> {
    for edition in [Edition::Light, Edition::Sky] {
        for input in ["coal", "charcoal"] {
            let (_home, u, at) = up(edition, input).await?;
            let c = &u.client;
            // 沙子进原料格 0，煤或木炭进原料格 1，另放一份煤当燃料。
            let fuel = if input == "coal" { 2 } else { 3 };
            for (op, bag, slot, n) in [(10, 1, 0, 2), (12, 2, 1, 1), (14, fuel, 2, 1)] {
                c.submit_command(Mode::Tcp, OpId(op), &select(bag)).await?;
                let put = container(at, slot, n);
                c.submit_command(Mode::Tcp, OpId(op + 1), &put).await?;
            }
            let items = items();
            let mut made = false;
            for _ in 0..30 {
                u.auth.tick()?;
                let (_, snap) = c.fetch_container(Mode::Tcp, at).await?;
                let mut all = Containers::new(items.clone());
                all.decode_furnaces(&snap.data.expect("熔炉还在"))
                    .map_err(anyhow::Error::msg)?;
                let out = all.get(at).expect("熔炉").slots()[3];
                made = out.is_some_and(|s| items.get(s.item).key == "vault_silicon");
                if made {
                    break;
                }
            }
            assert!(made, "{edition:?} 用 {input} 烧不出硅板");
            u.handle.abort();
        }
    }
    Ok(())
}

#[tokio::test]
async fn full_edition_refuses_coal_in_the_input() -> Result<()> {
    let (_home, u, at) = up(Edition::Full, "coal").await?;
    u.client
        .submit_command(Mode::Tcp, OpId(10), &select(2))
        .await?;
    let put = container(at, 1, 1);
    assert!(u
        .client
        .submit_command(Mode::Tcp, OpId(11), &put)
        .await
        .is_err());
    u.handle.abort();
    Ok(())
}
