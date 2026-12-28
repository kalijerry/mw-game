//! 炼矿炉和烤食炉：放下即是炉子，各收各的料、快一倍，重启后炉型不丢。

use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::{Burn, Containers};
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
use support::chests::{items, make_save_placed};
use support::{give, POS};

const A: [u8; 32] = [41; 32];
/// 放下熔炉的位置：触达内的空地。
const AT: [Coord; 3] = [4, 1, 0];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    // 每刻按 1 秒游戏时间推进，熔炼几刻就能走完。
    cfg.tick_ms = 1000;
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

fn container(kind: u8, slot: u16, count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos: AT,
        kind,
        slot,
        count,
        expect_rev: 0,
    }
}

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

/// 四格内容（物品名、件数）与燃烧状态。
type Look = (Vec<Option<(String, u32)>>, Burn);

async fn look(c: &LiveClient, mode: Mode) -> Result<Option<Look>> {
    let (_, snap) = c.fetch_container(mode, AT).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let reg = items();
    let mut all = Containers::new(reg.clone());
    all.decode_furnaces(&bytes).map_err(anyhow::Error::msg)?;
    assert_eq!(all.len(), 1, "回复只含查询的那一座熔炉");
    let furnace = all.get(AT).expect("熔炉在查询的坐标");
    let slots = furnace
        .slots()
        .iter()
        .map(|s| s.map(|s| (reg.get(s.item).key.clone(), s.count)))
        .collect();
    Ok(Some((slots, furnace.burn().cloned().unwrap())))
}

/// 放下 `block`，煤进燃料格、两份 `food` 进输入格；返回点火后那一刻的炉内情况。
async fn cook(up: &Up, block: &str, food: &str) -> Result<Look> {
    let c = &up.client;
    give(c, 1, block, 1).await?;
    give(c, 2, "coal", 2).await?;
    give(c, 3, food, 3).await?;
    let place = AuthorityCommand::PlaceBlock {
        pos: AT,
        block: format!("base:{block}"),
    };
    c.submit_command(Mode::Tcp, OpId(4), &place).await?;
    for (op, cmd) in [select(1), container(1, 2, 1), select(2), container(1, 0, 2)]
        .iter()
        .enumerate()
    {
        c.submit_command(Mode::Tcp, OpId(10 + op as u64), cmd)
            .await?;
    }
    up.auth.tick()?;
    Ok(look(c, Mode::Tcp).await?.expect("放下即建炉"))
}

/// 同一份料在普通熔炉里要多少毫秒。
fn standard_ms(food: &str) -> u64 {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let id = items.id(food).unwrap();
    let time = recipes.at_station("furnace").find_map(|r| match &r.kind {
        mw_items::Kind::Process {
            inputs, time_ms, ..
        } => (inputs.len() == 1 && inputs[0].item == id).then_some(*time_ms),
        _ => None,
    });
    u64::from(time.expect("普通熔炉认这份料"))
}

async fn check(block: &str, food: &str) -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    // 存档的方块表里要有这两种炉子；摆在远处，不参与测试。
    let spare = [
        ([9, 1, 9], "base:blast_furnace"),
        ([9, 1, 8], "base:smoker"),
    ];
    make_save_placed(&dir, None, &[], &spare)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    let (_, burn) = cook(&up, block, food).await?;
    assert_eq!(burn.duration_ms, standard_ms(food) / 2, "{block} 快一倍");
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;

    let up = start(&dir, &id).await?;
    let mut seen = None;
    for _ in 0..3 {
        up.auth.tick()?;
        let (slots, burn) = look(&up.client, Mode::Tcp).await?.expect("重开后还在");
        if slots[0].is_some() {
            seen = Some(burn.duration_ms);
        }
    }
    assert!(
        seen.is_none_or(|ms| ms == standard_ms(food) / 2),
        "重开后仍快一倍"
    );
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_blast_furnace_smelts_ore_twice_as_fast() -> Result<()> {
    check("blast_furnace", "iron_ore").await
}

#[tokio::test]
async fn a_smoker_cooks_raw_food_twice_as_fast() -> Result<()> {
    check("smoker", "raw_fish").await
}
