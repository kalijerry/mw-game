//! 多名玩家超额争抢同一箱货时服务器中断：重启后库存与回执一致（#1781 场景 5）。

use anyhow::Result;
use mw_items::ItemStack;
use mw_mod_containers::{Chest, Containers, CHEST_SLOTS};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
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
use support::chests::{held, items, make_save, stored, CHEST};
use support::{stored_count, POS};

const TICKETS: [[u8; 32]; 2] = [[51; 32], [52; 32]];
const PLAYERS: [u64; 2] = [17, 18];

struct Up {
    auth: Arc<AuthorityService>,
    clients: [LiveClient; 2],
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in TICKETS.iter().zip(PLAYERS) {
        grants.grant(hash_ticket(ticket), PlayerId(player), 1, POS)?;
    }
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let clients = TICKETS.map(|ticket| {
        LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), ticket)
    });
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        clients,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.clients);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// 预置 5 个圆石的箱子，两名玩家各取 4 个会触发真实争抢。
fn five_cobble() -> Containers {
    let reg = items();
    let mut cells = vec![None; CHEST_SLOTS];
    cells[0] = Some(ItemStack::new(reg.id("cobble").unwrap(), 5));
    let mut all = Containers::new(reg.clone());
    all.insert(CHEST, Chest::from_slots(cells, reg));
    all
}

fn take(count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos: CHEST,
        kind: 0,
        slot: 0,
        count,
        expect_rev: 0,
    }
}

#[tokio::test]
async fn contested_concurrent_takers_disconnect_preserve_stock_and_receipts() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&five_cobble()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let [a, b] = &up.clients;
    let cmd = take(4);
    let (res_a, res_b) = tokio::join!(
        a.submit_command(Mode::Tcp, OpId(1), &cmd),
        b.submit_command(Mode::Quic, OpId(1), &cmd),
    );
    let outcomes = [res_a.map(|r| r.1).ok(), res_b.map(|r| r.1).ok()];
    let winners = outcomes.iter().filter(|o| o.is_some()).count();
    assert_eq!(
        winners, 1,
        "5 个圆石被两人各取 4 个只能有一人成功：{outcomes:?}"
    );
    // 不做边界存档，直接中断服务（仅依赖交接日志）。
    crash(up).await;

    // 连续重启两次并用原号重发：成功者回执恒定，失败者仍被拒，合计始终为 5。
    let mut expected_bags = None;
    for _ in 0..2 {
        let up = start(&dir, &id).await?;
        let [a, b] = &up.clients;
        let retry_a = a
            .submit_command(Mode::Tcp, OpId(1), &cmd)
            .await
            .map(|r| r.1)
            .ok();
        let retry_b = b
            .submit_command(Mode::Quic, OpId(1), &cmd)
            .await
            .map(|r| r.1)
            .ok();
        assert_eq!([retry_a, retry_b], outcomes, "重发回执必须与中断前一致");

        up.auth.save_at_boundary(&dir)?;
        let bags = [
            stored_count(&dir, &blocks, PLAYERS[0], "base:cobble")?,
            stored_count(&dir, &blocks, PLAYERS[1], "base:cobble")?,
        ];
        let left = held(&stored(&dir, &blocks)?, CHEST, "cobble").unwrap_or(0);
        assert_eq!(bags[0] + bags[1] + left, 5, "{bags:?} 剩 {left}");
        assert!(bags == [4, 0] || bags == [0, 4], "实际背包：{bags:?}");
        assert_eq!(left, 1);
        assert_eq!(*expected_bags.get_or_insert(bags), bags);
        crash(up).await;
    }
    Ok(())
}
