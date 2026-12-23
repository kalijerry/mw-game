//! 联机布局预设卡：二级机械臂上记配方，套给另一台臂。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_items::{Catalog, ItemRegistry};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_packs::BlockStage;
use mw_runtime::{resolve_packs, ModuleSet, WorldConfig, ENGINE_VERSION};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::{give, POS};

const TICKET: [u8; 32] = [57; 32];
/// 两台二级臂。
const FROM: [Coord; 3] = [1, 1, 0];
const TO: [Coord; 3] = [2, 1, 0];

/// 带全部内置包方块的存档，两台臂放在 `FROM`、`TO`。
fn make_save(dir: &Path) -> Result<()> {
    let plan = resolve_packs(ENGINE_VERSION, &mw_packs::builtin().manifests())
        .map_err(|e| anyhow!("{e:?}"))?;
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    for stage in [
        BlockStage::Foundation,
        BlockStage::Structures,
        BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    let arm = blocks.lookup("base:infusion_arm_t2").context("arm")?;
    for at in [FROM, TO] {
        chunk.set(LocalPos::new(at[0] as u8, at[1] as u8, at[2] as u8), arm);
    }
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .map_err(|e| anyhow!("{e:?}"))?
        .save(&mut store)
        .map_err(|e| anyhow!("{e:?}"))?;
    store.flush()?;
    Ok(())
}

/// 和开服时一样的物品表：基础物品、全部内置包，再接各包的后置物品。
fn items() -> Result<ItemRegistry> {
    let plan = resolve_packs(ENGINE_VERSION, &mw_packs::builtin().manifests())
        .map_err(|e| anyhow!("{e:?}"))?;
    let base = || -> Result<Catalog> {
        let mut catalog = Catalog::default();
        mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
        mw_packs::builtin()
            .append_items(&plan, &mut catalog)
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(catalog)
    };
    let known = base()?.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut catalog = base()?;
    mw_packs::builtin()
        .append_late_items(&plan, &mut catalog, &known)
        .map_err(|e| anyhow!("{e:?}"))?;
    mw_voyage::blocks::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    Ok(catalog.build().map_err(|e| anyhow!("{e:?}"))?.0)
}

#[tokio::test]
async fn a_recipe_is_copied_from_one_arm_to_another() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut config = AuthorityConfig::new(&dir, grants);
    config.packs = mw_packs::builtin().manifests();
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    give(&c, 1, "infusion_layout_card", 1)
        .await
        .context("card")?;
    c.fetch_spawn(Mode::Tcp).await?;
    auth.tick()?;
    let next = AuthorityCommand::Factory {
        pos: FROM,
        kind: 6,
        item: "site:arm_next".into(),
        count: 1,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(2), &next)
        .await
        .context("next")?;
    auth.tick()?;
    let click = |pos| AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    for (op, pos) in [(3, FROM), (4, TO)] {
        c.submit_command(Mode::Tcp, OpId(op), &click(pos))
            .await
            .with_context(|| format!("click {op}"))?;
        auth.tick()?;
    }
    // 第二台臂现在选着同一种配方：再点一次把卡擦掉，说明套上了。
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let card = items.id("infusion_layout_card").context("card item")?;
    assert_eq!(items.get(card).max_stack, 1);
    let data = |inv: &mw_items::Inventory| {
        inv.slots()
            .iter()
            .flatten()
            .find(|s| s.item == card)
            .and_then(|s| items.entry(*s, "arm.recipe"))
    };
    assert_eq!(data(&inv.inv), Some(b"resonance_crystal".to_vec()));
    c.submit_command(Mode::Tcp, OpId(5), &click(TO))
        .await
        .context("clear")?;
    auth.tick()?;
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    assert_eq!(data(&inv.inv), None);
    Ok(())
}
