//! 交接日志自动回收、备份保护水位与长期运行恢复压测。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, JournalRetentionConfig, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{give, stored_count, POS};

const A: [u8; 32] = [42; 32];
const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:sand,base:cobble".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), STONE);
    chunk.set(LocalPos::new(1, 0, 1), STONE);
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok(blocks)
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity, retention: JournalRetentionConfig) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::SetBlock]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.journal_retention = retention;
    cfg.rate_limits.cmd_max = 10_000;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), A);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

fn retention_cfg() -> JournalRetentionConfig {
    JournalRetentionConfig {
        auto_prune: true,
        keep_tail_seqs: 0,
        protect_backups: true,
        protected_upto: None,
        segment_cap: Some(4096),
    }
}

async fn run_round(c: &LiveClient, next_op: &mut u64, ops: usize) -> Result<()> {
    for i in 0..ops {
        let op = *next_op;
        *next_op += 1;
        let block = if i % 2 == 0 {
            "base:stone"
        } else {
            "base:sand"
        };
        let cmd = format!("/setblock 3 1 0 {block}");
        c.submit_server_command(Mode::Tcp, OpId(op), &cmd).await?;
    }
    Ok(())
}

async fn block_at(up: &Up, blocks: &Registry, op: u64, at: (u8, u8, u8)) -> Result<BlockId> {
    let (_, _, view) = up
        .client
        .fetch_scene(Mode::Tcp, OpId(op), POS, None, blocks, None)
        .await?;
    Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
}

#[tokio::test]
async fn long_running_rolling_checkpoints_prune_and_bound_disk_and_recovery() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id, retention_cfg()).await?;
    let mut srv_op = 1u64;
    for _ in 0..8 {
        run_round(&up.client, &mut srv_op, 25).await?;
        up.auth.save_at_boundary(&dir)?;
    }
    let after_prune = up.auth.journal_metrics();
    assert!(
        after_prune.pruned_segments > 0,
        "expected sealed segments pruned: {after_prune:?}"
    );
    assert!(after_prune.pruned_bytes > 0, "{after_prune:?}");
    assert!(
        after_prune.sealed_segments <= 2,
        "expected bounded sealed segments after rolling checkpoints: {after_prune:?}"
    );
    assert!(
        after_prune.oldest_seq.is_some_and(|s| s > 1),
        "expected oldest_seq advanced past 1: {after_prune:?}"
    );

    // 未落盘的尾部操作在崩溃重启后完整重放，原操作号重试得到原回执。
    let tail_cmd = AuthorityCommand::Inv {
        kind: 3,
        slot: 2,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    give(&up.client, srv_op, "stone", 4).await?;
    srv_op += 1;
    let (_, sel_receipt) = up
        .client
        .submit_command(Mode::Quic, OpId(101), &tail_cmd)
        .await?;
    run_round(&up.client, &mut srv_op, 8).await?;
    crash(up).await;

    let up = start(&dir, &id, retention_cfg()).await?;
    let recovered = up.auth.journal_metrics();
    assert!(
        recovered.startup_replayed_ops >= 10,
        "expected >= 10 replayed ops, got {recovered:?}"
    );
    assert!(
        recovered.startup_replay_ms < 5_000,
        "startup replay took too long: {recovered:?}"
    );
    let (_, retried) = up
        .client
        .submit_command(Mode::Tcp, OpId(101), &tail_cmd)
        .await?;
    assert_eq!(retried, sel_receipt);
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 4);
    assert_eq!(block_at(&up, &blocks, 900, (3, 1, 0)).await?, SAND);
    up.auth.close();
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn backup_watermark_protects_segments_and_allows_backup_recovery() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id, retention_cfg()).await?;
    let mut srv_op = 1u64;
    // 先落两轮检查点，让不含 authority-journal 域的初始第 1 代自然淘汰出当前/上一代窗口。
    run_round(&up.client, &mut srv_op, 25).await?;
    up.auth.save_at_boundary(&dir)?;
    run_round(&up.client, &mut srv_op, 25).await?;
    up.client
        .submit_server_command(Mode::Tcp, OpId(srv_op), "/setblock 4 1 0 base:stone")
        .await?;
    srv_op += 1;
    up.auth.save_at_boundary(&dir)?;
    let backup_name = up.auth.backup(&dir, 1000, 3)?;
    let at_backup = up.auth.journal_metrics();
    let backup_applied_upto = at_backup.next_seq - 1;

    // 后续多轮写入并存档，但旧备份仍在，保护水位不得越过 backup_applied_upto。
    up.client
        .submit_server_command(Mode::Tcp, OpId(srv_op), "/setblock 4 1 0 base:sand")
        .await?;
    srv_op += 1;
    for _ in 0..5 {
        run_round(&up.client, &mut srv_op, 25).await?;
        up.auth.save_at_boundary(&dir)?;
    }
    let while_backed_up = up.auth.journal_metrics();
    assert_eq!(
        while_backed_up.last_safe_watermark,
        Some(backup_applied_upto),
        "backup must pin watermark: before={at_backup:?} after={while_backed_up:?}"
    );
    assert!(
        while_backed_up.oldest_seq.unwrap() <= backup_applied_upto + 1,
        "backup-era segment must not be pruned: before={at_backup:?} after={while_backed_up:?}"
    );
    crash(up).await;

    // 恢复旧备份后启动：世界回到备份时刻，无数据丢失。
    let pre_name = mw_save::backup::restore_backup(&dir, &backup_name, 2000)?;
    let up = start(&dir, &id, retention_cfg()).await?;
    assert_eq!(block_at(&up, &blocks, 910, (4, 1, 0)).await?, STONE);

    // 移除所有旧备份后继续滚动存档，回收水位应向前推进并释放旧段。
    std::fs::remove_dir_all(dir.join("backups").join(&backup_name))?;
    std::fs::remove_dir_all(dir.join("backups").join(&pre_name))?;
    for _ in 0..5 {
        run_round(&up.client, &mut srv_op, 25).await?;
        up.auth.save_at_boundary(&dir)?;
    }
    let after_release = up.auth.journal_metrics();
    assert!(
        after_release.last_safe_watermark.unwrap() > backup_applied_upto,
        "removing backups must release watermark: before={backup_applied_upto} after={after_release:?}"
    );
    assert!(
        after_release.oldest_seq.unwrap() > backup_applied_upto + 1,
        "expected segments reclaimed after removing backups: before={backup_applied_upto} after={after_release:?}"
    );
    assert!(after_release.pruned_segments > 0, "{after_release:?}");
    up.auth.close();
    up.handle.abort();
    Ok(())
}
