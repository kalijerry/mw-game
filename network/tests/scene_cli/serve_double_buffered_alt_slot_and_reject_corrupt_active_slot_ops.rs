//! 从 `scene_cli` 拆出：`serve_double_buffered_alt_slot_and_reject_corrupt_active_slot`、`corrupt_base_drops_domain_and_chunk_file_are_rejected_unchanged`、`player_a_ticket_cannot_read_player_b_authorized_chunk`。

use super::*;

#[tokio::test]
pub(super) async fn serve_double_buffered_alt_slot_and_reject_corrupt_active_slot() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let blocks = save(dir.path(), false)?;
    let mut store = DirStore::open(dir.path().join("save"), &blocks)?;
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world.load(&mut store).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 3,
            expected_revision: 2,
            payload: b"spawn -250 2000 3000 0 0 0 9 3 0".to_vec(),
        })
        .unwrap();
    // 第二次保存将活跃槽位切换至 slot 1（state.base-drops_alt.mws）。
    world.save(&mut store).unwrap();
    let alt_path = dir.path().join("save/state.base-drops_alt.mws");
    let slot0_path = dir.path().join("save/state.base-drops.mws");
    ensure!(alt_path.try_exists()?, "expected alt slot file");
    // 损坏非活跃的 slot 0 不得影响发布活跃的 slot 1。
    fs::write(&slot0_path, b"stale-corrupt")?;

    let mut running = Running(server(dir.path()).stdout(Stdio::piped()).spawn()?);
    let mut ready = String::new();
    BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(parts.len() == 5 && parts[0] == "READY", "{ready}");
    let client = Client::new(parts[1].parse()?, Trust::Pinned(parts[4].into()), TICKET);
    let (_, _, scene) = client.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(scene.scene().entities.len(), 2);
    drop(running);

    // 损坏活跃的 slot 1 必须拒绝发布，且不得改动源存档。
    fs::write(&alt_path, b"corrupt-active")?;
    let out = server(dir.path()).output()?;
    assert!(!out.status.success());
    assert_eq!(fs::read(&alt_path)?, b"corrupt-active");
    Ok(())
}

#[test]
fn corrupt_base_drops_domain_and_chunk_file_are_rejected_unchanged() -> Result<()> {
    for (legacy, rel) in [
        (false, "save/state.base-drops.mws"),
        (false, "save/r.-1.0.0.mwr"),
    ] {
        let dir = tempfile::tempdir()?;
        save(dir.path(), legacy)?;
        let target = dir.path().join(rel);
        ensure!(target.try_exists()?, "missing {rel}");
        fs::write(&target, b"broken-file")?;
        let out = server(dir.path()).output()?;
        assert!(!out.status.success(), "{rel}");
        assert_eq!(fs::read(&target)?, b"broken-file", "{rel}");
    }
    Ok(())
}

#[tokio::test]
pub(super) async fn player_a_ticket_cannot_read_player_b_authorized_chunk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let blocks = save(dir.path(), false)?;
    let ticket_b = [91u8; 32];
    let hex = |t: &[u8; 32]| {
        digest(&SHA256, t)
            .as_ref()
            .iter()
            .fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            })
    };
    let pos_b = ChunkPos::new(0, 0, 0);
    fs::write(
        dir.path().join("access"),
        format!(
            "revision 7\n{} 3 11 -1 0 0\n{} 4 12 0 0 0\n",
            hex(&TICKET),
            hex(&ticket_b)
        ),
    )?;
    let mut running = Running(server(dir.path()).stdout(Stdio::piped()).spawn()?);
    let mut ready = String::new();
    BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(parts.len() == 5 && parts[0] == "READY", "{ready}");
    let (addr, trust) = (parts[1].parse()?, Trust::Pinned(parts[4].into()));
    let client_a = Client::new(addr, trust.clone(), TICKET);
    let client_b = Client::new(addr, trust, ticket_b);
    assert!(client_a
        .fetch(Mode::Tcp, OpId(1), POS, None, &blocks)
        .await
        .is_ok());
    assert!(client_b
        .fetch(Mode::Tcp, OpId(1), pos_b, None, &blocks)
        .await
        .is_ok());
    assert!(client_a
        .fetch(Mode::Tcp, OpId(2), pos_b, None, &blocks)
        .await
        .is_err());
    assert!(client_b
        .fetch(Mode::Tcp, OpId(2), POS, None, &blocks)
        .await
        .is_err());
    Ok(())
}
