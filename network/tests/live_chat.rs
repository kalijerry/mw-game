//! 两个独立加密连接验证消息投递、拒绝不写入、旧实例拒绝及丢回执后的原号重试。
#[allow(dead_code)]
mod support;
use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, ChatStatus, LiveClient,
        PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::PlayerId;
use std::fmt::Write;
use support::{create_save, TICKET};

#[tokio::test]
async fn two_clients_chat_and_operators_write_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_save(&save)?;
    let mut access = String::from(
        "revision 1\nallow 7 setblock\nallow 7 tp\nallow 7 time\nallow 7 weather\nallow 7 give\n",
    );
    let ticket2 = [19; 32];
    for (id, ticket) in [(7, TICKET), (8, ticket2)] {
        for b in hash_ticket(&ticket) {
            write!(access, "{b:02x}")?;
        }
        writeln!(access, " {id} 1 0 0 0")?;
    }
    let path = home.path().join("access");
    std::fs::write(&path, access)?;
    let grants = AuthorityGrants::from_access_file(&path)?.1;
    let auth = AuthorityService::open(AuthorityConfig::new(save, grants))?;
    let identity = Identity::load_or_create(&home.path().join("id"))?;
    let s = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &identity)
        .await?
        .with_authority(auth.clone());
    let addr = s.local_addr();
    let task = tokio::spawn(s.run());
    let make = |t| LiveClient::new(addr, Trust::Pinned(identity.fingerprint()), t);
    let (a, b) = (make(TICKET), make(ticket2));
    let instance = a.fetch_spawn(Mode::Tcp).await?.instance;
    let reply = b.chat(Mode::Quic, instance, 1, 0, "你好").await?;
    assert_eq!(reply.next, 2);
    assert_eq!(
        a.chat(Mode::Tcp, instance, 0, 0, "").await?.lines,
        reply.lines
    );
    let reply = a.chat(Mode::Tcp, instance, 1, 1, "hello").await?;
    assert_eq!(reply.lines[0].player, PlayerId(7));
    assert_eq!(
        b.chat(Mode::Quic, instance, 0, 1, "").await?.lines,
        reply.lines
    );
    let place = "/setblock 2 3 4 stone";
    for (i, cmd) in [
        place,
        "/tp 4 5 6",
        "/give stone",
        "/time set noon",
        "/weather rain",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            b.chat(Mode::Tcp, instance, i as u64 + 2, 2, cmd)
                .await?
                .status,
            ChatStatus::Denied
        );
    }
    assert_eq!(auth.placements()?, 0);
    for mode in [Mode::Quic, Mode::Tcp] {
        assert_eq!(
            a.chat(mode, instance, 2, 2, place).await?.status,
            ChatStatus::Ok
        );
    }
    assert_eq!(auth.placements()?, 1);
    assert_eq!(
        a.chat(Mode::Tcp, instance, 2, 2, "other").await?.status,
        ChatStatus::Expired
    );
    assert_eq!(
        a.chat(Mode::Tcp, instance, 3, 2, "/give stone")
            .await?
            .status,
        ChatStatus::Unavailable
    );
    let mut old = instance;
    old[0] ^= 1;
    assert!(a.chat(Mode::Tcp, old, 4, 2, place).await.is_err());
    assert_eq!(auth.placements()?, 1);
    let (_, open) = a.update_presence(Mode::Quic, PlayerMove::default()).await?;
    a.update_presence(
        Mode::Quic,
        PlayerMove {
            lease: open.lease,
            sequence: 1,
            pose: Some(open.pose),
        },
    )
    .await?;
    assert_eq!(
        a.chat(Mode::Tcp, instance, 4, 2, "/tp 5 4 5").await?.status,
        ChatStatus::Teleport([5., 4., 5.])
    );
    assert_eq!(a.fetch_spawn(Mode::Tcp).await?.feet, [5., 4., 5.]);
    for (seq, cmd) in [
        (5, "/time set noon"),
        (6, "/time add 2"),
        (6, "/time add 2"),
        (7, "/weather rain"),
        (8, "/time stop"),
    ] {
        assert_eq!(
            a.chat(Mode::Tcp, instance, seq, 2, cmd).await?.status,
            ChatStatus::Ok
        )
    }
    auth.tick()?;
    assert_eq!(
        a.chat(Mode::Quic, instance, 9, 2, "/time query")
            .await?
            .status,
        ChatStatus::Time(14.)
    );
    assert_eq!(
        a.chat(Mode::Tcp, instance, 10, 2, "/weather not-registered")
            .await?
            .status,
        ChatStatus::Invalid
    );
    task.abort();
    Ok(())
}
