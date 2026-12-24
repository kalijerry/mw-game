//! 从 `live_factory` 拆出：`an_unfinished_controller_answers_with_its_build_list`、`an_upgrade_keeps_the_stock_and_survives_replay`。

use super::*;

/// 联机查没搭完的控制器，服务端回搭建清单。
#[tokio::test]
pub(super) async fn an_unfinished_controller_answers_with_its_build_list() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    let (_, snap) = up.client.fetch_machine(Mode::Tcp, KILN).await?;
    let sheet = mw_factory_host::PlanSheet::decode(&snap.data.expect("控制器有清单"), |_| {
        Some(mw_world::AIR)
    })
    .map_err(|e| anyhow::anyhow!(e))?;
    assert!(sheet.need.iter().any(|&(_, n)| n > 0), "还缺方块");
    assert!(sheet
        .cells
        .iter()
        .any(|c| c.0 == mw_world::BlockPos::new(4, 1, 1)));
    up.handle.abort();
    Ok(())
}

/// 换档：背包里的二档机换下一档机，库存留在机器里；崩溃重放后仍然如此。
#[tokio::test]
pub(super) async fn an_upgrade_keeps_the_stock_and_survives_replay() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    for (op, line) in [(1, "/give copper_ore 4"), (2, "/give crusher_t2 1")] {
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), line)
            .await?;
    }
    insert(&up, 3, 4, 0).await?;
    let upgrade = |item: &str| AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 7,
        item: item.into(),
        count: 1,
        expect_rev: 0,
    };
    // 不是更高档的同种机器：拒绝。
    let wrong = upgrade("crusher");
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(4), &wrong)
        .await
        .is_err());
    let cmd = upgrade("crusher_t2");
    let (_, first) = up.client.submit_command(Mode::Tcp, OpId(5), &cmd).await?;
    settle(&up);
    assert_eq!(ore(&window(&up).await?.1), 4, "库存跟到新机器");
    // 背包里的二档机用掉了，再换一次只能被拒。
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(6), &cmd)
        .await
        .is_err());
    crash(up).await;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    assert_eq!(ore(&window(&up).await?.1), 4, "重放后库存还在");
    let (_, again) = up.client.submit_command(Mode::Tcp, OpId(5), &cmd).await?;
    assert_eq!(again, first, "原号重试得到原回执");
    up.handle.abort();
    Ok(())
}
