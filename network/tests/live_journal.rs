//! 交接日志：崩溃（未到存档边界就丢掉服务）后按序重放，原操作号重试得到原结果，
//! 与回执账本的幂等语义一致。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{create_save, stored_selected, POS};

const TICKET: [u8; 32] = [41; 32];

fn select(slot: u16, expect_rev: u64) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev,
    }
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(save_dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, POS)?;
    grants.grant_commands(PlayerId(9), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(save_dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    Ok(Up {
        auth,
        client,
        handle,
    })
}

/// 模拟崩溃：不做边界存档，直接丢掉服务，等模拟线程退出释放日志。
async fn crash(up: Up) {
    up.handle.abort();
    let Up { auth, client, .. } = up;
    drop(client);
    drop(auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

fn place() -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: [2, 3, 4],
        block: "base:stone".into(),
    }
}

#[tokio::test]
async fn crash_before_boundary_replays_in_order_and_retries_get_original_results() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&save_dir, &id).await?;
    let (_, sel1) = up
        .client
        .submit_command(Mode::Quic, OpId(1), &select(3, 0))
        .await?;
    let (_, placed) = up
        .client
        .submit_command(Mode::Tcp, OpId(2), &place())
        .await?;
    let (_, sel2) = up
        .client
        .submit_command(Mode::Quic, OpId(3), &select(5, sel1.revision))
        .await?;
    // 被拒的请求封存为未执行。
    let bad = AuthorityCommand::Inv {
        kind: 99,
        slot: 0,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    assert!(up
        .client
        .submit_command(Mode::Quic, OpId(4), &bad)
        .await
        .is_err());
    crash(up).await;

    let up = start(&save_dir, &id).await?;
    assert_eq!(
        up.auth.placements()?,
        1,
        "placement redone from the journal"
    );
    // 原号重试：同一回执，不再执行。
    let (_, again1) = up
        .client
        .submit_command(Mode::Tcp, OpId(1), &select(3, 0))
        .await?;
    assert_eq!(again1, sel1);
    let (_, again_place) = up
        .client
        .submit_command(Mode::Quic, OpId(2), &place())
        .await?;
    assert_eq!(again_place, placed);
    let (_, again3) = up
        .client
        .submit_command(Mode::Tcp, OpId(3), &select(5, sel1.revision))
        .await?;
    assert_eq!(again3, sel2);
    assert_eq!(up.auth.placements()?, 1, "retries do not execute twice");
    // 封存的拒绝在重放后仍被拒。
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(4), &bad)
        .await
        .is_err());
    // 新操作在重放后的状态上继续。
    let (_, next) = up
        .client
        .submit_command(Mode::Quic, OpId(5), &select(7, sel2.revision))
        .await?;
    assert!(next.revision > sel2.revision);
    up.auth.save_at_boundary(&save_dir)?;
    assert_eq!(stored_selected(&save_dir, &blocks, 9)?, 7);
    crash(up).await;

    // 边界之后再崩溃：已含的记录不再重放。
    let up = start(&save_dir, &id).await?;
    assert_eq!(up.auth.placements()?, 1);
    let (_, last) = up
        .client
        .submit_command(Mode::Tcp, OpId(5), &select(7, sel2.revision))
        .await?;
    assert_eq!(last, next);
    up.handle.abort();
    Ok(())
}
