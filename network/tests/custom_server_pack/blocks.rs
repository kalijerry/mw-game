//! 使用方块、挖掘回调与内容登记。

use super::probe::{probe, BLOCK, GEM};
use super::{make_save, scene, start, DIG, USE};
use anyhow::{Context, Result};
use mw_network::Mode;
use mw_save::DirStore;
use mw_session::OpId;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Registry};

#[tokio::test]
async fn use_block_receives_the_cell_and_can_reject() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let block = blocks.lookup(BLOCK).context("block")?;
    let (packs, seen) = probe();
    let (_auth, c) = start(home.path(), packs).await?;

    seen.lock().unwrap().reject = true;
    assert!(c.submit_command(Mode::Tcp, OpId(1), &USE).await.is_err());
    assert_eq!(scene(&c, 10, &blocks).await?, (block, vec![]));

    // 手里拿着包里的物品右键。
    c.submit_server_command(Mode::Tcp, OpId(3), "/give probe:gem 1")
        .await?;
    seen.lock().unwrap().reject = false;
    c.submit_command(Mode::Tcp, OpId(2), &USE).await?;
    let got = scene(&c, 11, &blocks).await?;
    assert_eq!(got, (block, vec![(GEM.to_owned(), 2)]));
    let cell = BlockPos::new(1, 1, 0);
    let call = (cell, 2, Some(BLOCK.to_owned()));
    assert_eq!(seen.lock().unwrap().used, [call.clone(), call]);
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 16).await?;
    let said: Vec<&str> = chat.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(said, ["probe says no", "probe used"]);
    Ok(())
}

#[tokio::test]
async fn break_replaces_default_drops_and_rejection_keeps_the_block() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let block = blocks.lookup(BLOCK).context("block")?;
    let (packs, seen) = probe();
    let (auth, c) = start(home.path(), packs).await?;

    seen.lock().unwrap().reject = true;
    assert!(c.submit_command(Mode::Tcp, OpId(1), &DIG).await.is_err());
    assert_eq!(scene(&c, 10, &blocks).await?, (block, vec![]));

    seen.lock().unwrap().reject = false;
    c.submit_command(Mode::Tcp, OpId(2), &DIG).await?;
    let got = scene(&c, 11, &blocks).await?;
    assert_eq!(got, (BlockId(0), vec![(GEM.to_owned(), 1)]));
    let call = (BlockPos::new(1, 1, 0), BLOCK.to_owned());
    assert_eq!(seen.lock().unwrap().broken, [call.clone(), call]);
    auth.save_at_boundary(&home.path().join("save"))?;
    Ok(())
}

#[tokio::test]
async fn pack_content_is_appended_and_absent_without_the_pack() -> Result<()> {
    for with in [true, false] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        make_save(&dir, &["base:stone"])?;
        let packs = if with { probe().0 } else { Default::default() };
        let (auth, c) = start(home.path(), packs).await?;
        let given = c
            .submit_server_command(Mode::Tcp, OpId(1), "/give probe:gem 1")
            .await;
        let summoned = c
            .submit_server_command(Mode::Tcp, OpId(2), "/summon base:probe_critter 2.5 1 2.5")
            .await;
        let known = summoned
            .as_ref()
            .is_ok_and(|(_, r)| r.message.starts_with("summoned"));
        assert_eq!(known, with, "{summoned:?}");
        assert_eq!(auth.requirements().ordered_ids().contains(&"probe"), with);
        auth.save_at_boundary(&dir)?;
        let mut stone = Registry::new();
        stone
            .register(BlockDef::solid("base:stone", 1))
            .map_err(anyhow::Error::msg)?;
        let store = DirStore::open_readonly(&dir, &stone)?;
        let added = store.missing_blocks().iter().any(|n| n == BLOCK);
        assert_eq!(added, with, "{:?}", store.missing_blocks());
        let applied = given
            .as_ref()
            .is_ok_and(|(_, r)| r.message.starts_with("gave"));
        assert_eq!(applied, with, "{given:?}");
    }
    Ok(())
}
