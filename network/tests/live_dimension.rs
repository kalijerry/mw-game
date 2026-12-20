//! 联机多维协议：请求与回包携带 `DimensionId` 与 `dim_epoch`。
//! 换维后旧时代的写入不执行且回执可核，旧时代的读被拒，客户端靠“维度已变”消息追上。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandOutcome, CommandPerm, DimScope, LiveClient, PlayerMove, WireDim,
    },
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::LocalPos;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{create_save, POS, TICKET};

const MODE: Mode = Mode::Tcp;

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    admin: LiveClient,
    lagging: LiveClient,
    blocks: mw_world::Registry,
}

async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    let blocks = create_save(&save)?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Admin]);
    let auth = AuthorityService::open(AuthorityConfig::new(&save, grants))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, MODE, &id)
        .await?
        .with_authority(auth.clone())
        .with_sync(auth.sync_service());
    let addr = server.local_addr();
    tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    // 同一玩家的两个连接：`lagging` 模拟换维时仍带旧时代的在途请求。
    let admin = LiveClient::new(addr, trust.clone(), TICKET);
    let lagging = LiveClient::new(addr, trust, TICKET);
    Ok(Rig {
        _home: home,
        auth,
        admin,
        lagging,
        blocks,
    })
}

fn place(x: i32) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: [x, 1, 1],
        block: "base:stone".into(),
    }
}

fn code(err: &anyhow::Error) -> Option<RequestError> {
    RequestError::of(err)
}

#[tokio::test]
async fn entry_announces_the_scope_and_requests_echo_it() -> Result<()> {
    let r = rig().await?;
    let spawn = r.admin.fetch_spawn(MODE).await?;
    assert_eq!(spawn.scope, DimScope::initial());
    assert_eq!(r.admin.scope(), DimScope::initial());
    r.admin.prepare_chunk(MODE, POS).await?;
    let (_, receipt) = r.admin.submit_command(MODE, OpId(1), &place(2)).await?;
    assert_eq!(receipt.placements, 1);
    // 没有更新的时代：“维度已变”消息只会被当成重复丢弃。
    assert_eq!(r.admin.sync_dimension(MODE).await?, None);
    Ok(())
}

#[tokio::test]
async fn stale_epoch_write_is_not_executed_and_the_receipt_proves_it() -> Result<()> {
    let r = rig().await?;
    r.admin.fetch_spawn(MODE).await?;
    r.admin.submit_command(MODE, OpId(1), &place(2)).await?;
    let old = r.admin.scope();

    // 管理员 `/dim` 把玩家换到主维度的新时代。
    let (_, receipt) = r
        .admin
        .submit_server_command(MODE, OpId(1), "/dim base:overworld")
        .await?;
    assert_eq!(
        (receipt.revision, receipt.message.as_str()),
        (2, "dimension base:overworld epoch 2")
    );
    let now = r.admin.sync_dimension(MODE).await?.expect("epoch advanced");
    assert_eq!((now.dim.as_str(), now.epoch), ("base:overworld", 2));
    assert_eq!(r.admin.scope(), now);

    // 带旧时代的写请求：回复 StaleDimension，方块、放置计数都不变。
    let before = r.auth.placements()?;
    let err = r
        .lagging
        .submit_command_in(MODE, OpId(2), &place(3), &old)
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::StaleDimension));
    assert_eq!(r.auth.placements()?, before, "旧时代的写入不得执行");
    let (_, _, view) = r
        .admin
        .fetch_scene(MODE, OpId(1), POS, None, &r.blocks, None)
        .await?;
    assert_ne!(view.scene().chunk.get(LocalPos::new(3, 1, 1)).0, 1);

    // 回执证明未执行：按原作用域核账得到“已确认未执行”。
    let outcome = r
        .admin
        .query_command_in(MODE, OpId(2), &place(3), &old)
        .await?;
    assert_eq!(outcome, CommandOutcome::NotExecuted);
    // 换了时代的同号请求摘要不同：既不重放，也不执行。
    let err = r
        .admin
        .submit_command_in(MODE, OpId(2), &place(3), &now)
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::Rejected));
    assert_eq!(r.auth.placements()?, before);
    assert_eq!(
        r.admin
            .query_command_in(MODE, OpId(2), &place(3), &now)
            .await?,
        CommandOutcome::Unknown
    );
    // 新时代换新操作号正常执行。
    let (_, receipt) = r.admin.submit_command(MODE, OpId(3), &place(3)).await?;
    assert_eq!(receipt.placements, before + 1);
    // 原先在旧时代执行的操作号，按原作用域仍可核到原回执。
    assert!(matches!(
        r.admin
            .query_command_in(MODE, OpId(1), &place(2), &old)
            .await?,
        CommandOutcome::Applied(_)
    ));
    Ok(())
}

#[tokio::test]
async fn stale_reads_are_refused_until_the_client_syncs_the_dimension() -> Result<()> {
    let r = rig().await?;
    r.lagging.fetch_spawn(MODE).await?;
    r.admin
        .submit_server_command(MODE, OpId(1), "/dim base:overworld")
        .await?;
    let blocks = &r.blocks;

    let err = r.lagging.prepare_chunk(MODE, POS).await.unwrap_err();
    assert_eq!(code(&err), Some(RequestError::StaleDimension));
    let err = r
        .lagging
        .fetch_scene(MODE, OpId(1), POS, None, blocks, None)
        .await
        .map(|_| ())
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::StaleDimension));
    let err = r
        .lagging
        .update_presence(MODE, PlayerMove::default())
        .await
        .map(|_| ())
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::StaleDimension));

    let now = r.lagging.sync_dimension(MODE).await?.expect("caught up");
    assert_eq!(now.epoch, 2);
    assert_eq!(
        r.lagging.sync_dimension(MODE).await?,
        None,
        "重复的消息被丢弃"
    );
    r.lagging.prepare_chunk(MODE, POS).await?;
    r.lagging
        .fetch_scene(MODE, OpId(2), POS, None, blocks, None)
        .await?;
    Ok(())
}

#[tokio::test]
async fn unknown_dimensions_are_rejected_and_do_not_advance_the_epoch() -> Result<()> {
    let r = rig().await?;
    r.admin.fetch_spawn(MODE).await?;
    let err = r
        .admin
        .submit_server_command(MODE, OpId(1), "/dim mod_x:far_side")
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::Rejected));
    assert_eq!(r.admin.sync_dimension(MODE).await?, None, "时代没有前进");

    let far = DimScope::new(WireDim::parse("mod_x:far_side").unwrap(), 1);
    let before = r.auth.placements()?;
    let err = r
        .admin
        .submit_command_in(MODE, OpId(1), &place(2), &far)
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::Rejected));
    assert_eq!(r.auth.placements()?, before);
    // 未托管的维度同样不能读。
    let ahead = DimScope::new(WireDim::main(), 9);
    let err = r
        .admin
        .submit_command_in(MODE, OpId(2), &place(2), &ahead)
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some(RequestError::StaleDimension));
    assert_eq!(r.auth.placements()?, before);
    Ok(())
}
