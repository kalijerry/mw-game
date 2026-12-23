//! 指令指定别的玩家：房主给、传、换模式，对方那边生效并收到结果；没权限的人不行。

use anyhow::{Context, Result};
use mw_network::{
    authority::{
        accounts_api::{FileAccounts, Kind, Policy, Request},
        create_world, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient, PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::BlockPos;
use std::{collections::BTreeSet, sync::Arc};

struct Player {
    client: LiveClient,
    id: PlayerId,
    op: u64,
    lease: u64,
}

impl Player {
    async fn run(&mut self, line: &str) -> Result<String> {
        self.op += 1;
        let (_, receipt) = self
            .client
            .submit_server_command(Mode::Tcp, OpId(self.op), line)
            .await?;
        Ok(receipt.message)
    }

    async fn ok(&mut self, line: &str) -> String {
        self.run(line)
            .await
            .unwrap_or_else(|e| panic!("{line}: {e:#}"))
    }

    /// 只续租约，回服务端认的脚底位置。
    async fn feet(&mut self) -> Result<[f64; 3]> {
        let beat = PlayerMove {
            lease: self.lease,
            sequence: PlayerMove::KEEPALIVE,
            pose: None,
        };
        let (_, seen) = self.client.update_presence(Mode::Tcp, beat).await?;
        Ok(seen.pose.feet)
    }

    async fn join(&mut self) -> Result<()> {
        let (_, spawn) = self
            .client
            .update_presence(Mode::Tcp, PlayerMove::default())
            .await?;
        self.lease = spawn.lease;
        let first = PlayerMove {
            lease: spawn.lease,
            sequence: 1,
            pose: Some(spawn.pose),
        };
        self.client.update_presence(Mode::Tcp, first).await?;
        Ok(())
    }

    async fn inventory(&self) -> Result<(u64, bool)> {
        let got = self.client.fetch_inventory(Mode::Tcp).await?.1;
        Ok((got.revision, got.creative))
    }

    /// 只发给这名玩家的系统消息。
    async fn told(&self) -> Result<Vec<String>> {
        let (_, batch) = self.client.fetch_chat(Mode::Tcp, 0, 64).await?;
        Ok(batch.messages.into_iter().map(|m| m.text).collect())
    }
}

#[tokio::test]
async fn the_host_can_act_on_another_player() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    let [x, y, z] = create_world(&save, 7)?;
    let floor = BlockPos::new(x, y, z);
    let spawn: BTreeSet<_> = [-16, 0, 16]
        .into_iter()
        .flat_map(|dx| [-16, 0, 16].map(move |dz| (dx, dz)))
        .flat_map(|(dx, dz)| [-1, 0, 2, 16].map(move |dy| floor.offset([dx, dy, dz]).chunk()))
        .collect();
    let accounts = FileAccounts::open(home.path().join("accounts"), Policy::default())?;
    let mut grants = AuthorityGrants::new();
    grants.open_to(Arc::new(accounts), spawn, [])?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&save, grants.clone()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let (addr, pin) = (server.local_addr(), id.fingerprint());
    let task = tokio::spawn(server.run());
    let anonymous = LiveClient::new(addr, Trust::Pinned(pin.clone()), [1; 32]);
    let mut made = Vec::new();
    for name in ["host", "guest"] {
        let request = Request {
            kind: Kind::Register,
            name,
            password: "secret-1",
            invite: "",
        };
        let session = anonymous.authenticate(Mode::Tcp, &request).await??;
        made.push(Player {
            client: LiveClient::new(addr, Trust::Pinned(pin.clone()), session.token),
            id: PlayerId(session.player),
            op: 0,
            lease: 0,
        });
    }
    let mut guest = made.pop().context("guest")?;
    let mut host = made.pop().context("host")?;
    grants.set_host(host.id, true);
    host.join().await?;
    guest.join().await?;
    assert!(guest.run("/give host base:stone").await.is_err());
    assert!(host.run("/give nobody base:stone").await.is_err());

    // 名字不分大小写；东西进对方背包，对方收到结果。
    let before = guest.inventory().await?.0;
    let mine = host.inventory().await?.0;
    let said = host.ok("/give Guest base:stone 5").await;
    assert_eq!(said, "gave base:stone x5 -> guest");
    assert!(guest.inventory().await?.0 > before);
    assert_eq!(host.inventory().await?.0, mine);
    assert!(guest
        .told()
        .await?
        .contains(&"gave base:stone x5".to_owned()));
    assert!(!host
        .told()
        .await?
        .contains(&"gave base:stone x5".to_owned()));

    host.ok("/gamemode creative guest").await;
    assert!(guest.inventory().await?.1);
    assert!(!host.inventory().await?.1);
    assert!(guest
        .told()
        .await?
        .contains(&"/gamemode creative".to_owned()));
    host.ok("/gamemode survival @a").await;
    assert!(!guest.inventory().await?.1);

    // 传对方、传到对方身边。
    let start = host.feet().await?;
    let up = format!("{} {} {}", start[0], start[1] + 6.0, start[2]);
    host.ok(&format!("/tp guest {up}")).await;
    assert_eq!(guest.feet().await?[1], start[1] + 6.0);
    assert_eq!(host.feet().await?[1], start[1]);
    host.ok("/tp host guest").await;
    assert_eq!(host.feet().await?[1], start[1] + 6.0);
    host.ok(&format!("/tp {up}")).await;
    host.ok("/tp @a @s").await;
    assert_eq!(guest.feet().await?, host.feet().await?);

    // 对方在别的维度：拉回来要先换维度。
    let far = host.ok("/dim far").await;
    assert_eq!(far, "switched to base:far");
    host.client.fetch_spawn(Mode::Tcp).await?;
    host.join().await?;
    let here = host.feet().await?;
    assert_eq!(
        host.ok("/tp guest host").await,
        "teleported to host -> guest"
    );
    // 对方换了维度：重新握手取新作用域，入场后站在发令人身边。
    guest.client.fetch_spawn(Mode::Tcp).await?;
    guest.join().await?;
    assert_eq!(guest.feet().await?, here);
    assert!(host.run("/tp nobody").await.is_err());

    host.ok("/kill guest").await;
    task.abort();
    Ok(())
}
