//! 命令回执被淘汰后：重发同一操作号返回“需要重新同步”，命令不会再次执行。
use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::{LedgerConfig, OpId};

mod support;
use support::{create_save, make_grants, TICKET};

#[tokio::test]
async fn evicted_command_receipt_never_reexecutes_the_command() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut cfg = AuthorityConfig::new(&save_dir, make_grants()?);
    // 每玩家只放得下约一条命令回执（回执 28 字节，条目开销 48 字节）。
    cfg.receipts = LedgerConfig {
        per_player: 100,
        total: usize::MAX,
        entry_overhead: 48,
    };
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    tokio::spawn(server.run());
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    let place = |x| AuthorityCommand::PlaceBlock {
        pos: [x, 3, 4],
        block: "base:stone".into(),
    };
    client
        .submit_command(Mode::Quic, OpId(1), &place(1))
        .await?;
    client
        .submit_command(Mode::Quic, OpId(2), &place(2))
        .await?;
    assert_eq!(auth.placements()?, 2);
    for mode in [Mode::Quic, Mode::Tcp] {
        let error = client
            .submit_command(mode, OpId(1), &place(1))
            .await
            .expect_err("被淘汰的操作号不能重放");
        assert_eq!(RequestError::of(&error), Some(RequestError::ResyncRequired));
    }
    assert_eq!(auth.placements()?, 2, "没有重新执行");
    // 未被淘汰的回执仍原样重放。
    client.submit_command(Mode::Tcp, OpId(2), &place(2)).await?;
    assert_eq!(auth.placements()?, 2);
    Ok(())
}
