//! 不推进游戏时间，反复读同一个窗口。只有提交新操作才改变库存和修订。

use super::*;
use mw_packs::SitePage;

async fn machine_host(
    home: &Path,
    machine: &str,
    packs: Vec<mw_runtime::PackManifest>,
) -> Result<Up> {
    let dir = home.join("save");
    make_save_for(&dir, packs.clone(), machine)?;
    let id = Identity::load_or_create(&home.join("id"))?;
    let up = start_with(&dir, &id, packs).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    Ok(up)
}

/// 仓库操作台也是机器，打开时优先返回仓库页，不包在普通机器窗口里。
#[tokio::test]
async fn warehouse_desk_prefers_the_warehouse_page() -> Result<()> {
    let home = tempfile::tempdir()?;
    let up = machine_host(home.path(), "base:warehouse_desk_t4", plan_ids()).await?;
    let (_, first) = up.client.fetch_machine(Mode::Tcp, MACHINE).await?;
    let (_, again) = up.client.fetch_machine(Mode::Tcp, MACHINE).await?;
    assert_eq!(again, first);
    let page = SitePage::decode(&first.data.expect("操作台有页面")).map_err(anyhow::Error::msg)?;
    assert_eq!(page.kind, "bay");
    assert!(page.actions.iter().any(|a| a.key == "print_warehouse"));
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn ordinary_machine_reads_leave_input_for_the_next_command() -> Result<()> {
    let home = tempfile::tempdir()?;
    let up = machine_host(home.path(), "base:crusher", plan_ids()).await?;
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), "/give copper_ore 7")
        .await?;
    let first = insert(&up, 2, 4, 0).await?;
    let before = window(&up).await?;
    assert!(before.1.page.is_empty());
    assert_eq!(ore(&before.1), 4);
    assert_eq!(window(&up).await?, before);
    assert_eq!(insert(&up, 2, 4, 0).await?, first);
    assert_eq!(window(&up).await?, before);
    insert(&up, 3, 3, before.0).await?;
    assert_eq!(ore(&window(&up).await?.1), 7);
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn warp_gate_reads_preserve_the_special_page_and_unspent_fuel() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut packs = plan_ids();
    packs.push(mw_packs::builtin().get("endgame").unwrap().manifest);
    let up = machine_host(home.path(), "base:warp_gate_core", packs).await?;
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), "/give star_core_fuel 3")
        .await?;
    let (_, empty) = window(&up).await?;
    let page = SitePage::decode(&empty.page).map_err(anyhow::Error::msg)?;
    assert_eq!(page.kind, "warp_gate");
    assert!(empty.inputs.is_empty());
    let cmd = AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 0,
        item: "star_core_fuel".into(),
        count: 3,
        expect_rev: empty.rev,
    };
    let submit = || up.client.submit_command(Mode::Tcp, OpId(2), &cmd);
    let (_, receipt) = submit().await?;
    let loaded = window(&up).await?;
    assert_eq!(loaded.0, empty.rev + 1);
    assert_eq!(loaded.1.inputs, [("star_core_fuel".to_owned(), 3)]);
    // 没有推进游戏时间，原页面应逐字节保留，只在末尾多一个取回按钮。
    let mut expected = empty.page;
    expected.extend_from_slice(b"a\tdraw:star_core_fuel:3\n");
    assert_eq!(loaded.1.page, expected);
    assert_eq!(window(&up).await?, loaded);
    assert_eq!(submit().await?.1, receipt);
    assert_eq!(window(&up).await?, loaded);
    up.handle.abort();
    Ok(())
}
