//! 跨维度行舱航段途中保存与崩溃重启：货物只归属一处，不丢不重（#1781 场景 4）。

use anyhow::{Context, Result};
use mw_mod_containers::Containers;
use mw_network::{
    authority::{AuthorityConfig, AuthorityService},
    identity::Identity,
};
use mw_save::{DirStore, StateStore};
use mw_voyage::station::Station;
use mw_world::Registry;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[allow(dead_code)]
mod voyage_support;
use voyage_support::{grants, items, make_save, plan_ids, voyage_record, AT, CHEST};

/// 读回本土箱子里的钨矿数量与远外域站点账目。
fn inspect_cargo(dir: &Path) -> Result<(u32, Station)> {
    let reg = Arc::new(items()?);
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    let mut store = DirStore::open_readonly(dir, &blocks)?;
    let chests =
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .context("chests domain")?;
    let all = Containers::decode(&chests, reg.clone()).map_err(anyhow::Error::msg)?;
    let chest = all.get(CHEST).context("home chest")?;
    let ore = chest.count_of(reg.id("ore_tungsten").context("ore_tungsten")?.0);
    let record = store
        .read_state("authority-voyage")?
        .context("authority-voyage")?;
    // 编码格式：rev(8) + clock(8) + count(1) + len(1) + "base:far" + bytes_len(4) + Station。
    let start = 17 + 1 + "base:far".len();
    let len = u32::from_le_bytes(record[start..start + 4].try_into()?) as usize;
    let far = Station::decode(&record[start + 4..start + 4 + len]).map_err(anyhow::Error::msg)?;
    Ok((ore, far))
}

fn open_service(dir: &Path) -> Result<Arc<AuthorityService>> {
    let mut cfg = AuthorityConfig::new(dir, grants()?);
    cfg.packs = plan_ids();
    AuthorityService::open(cfg)
}

#[tokio::test]
async fn cross_dim_pod_save_mid_flight_conserves_cargo_without_loss_or_dup() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, true)?;
    let _id = Identity::load_or_create(&home.path().join("id"))?;

    // 覆盖预置账目：一舱 300 份钨矿在途（第 720s 到达），开服时钟 717s，下一班仍在 480s 后。
    {
        let mut blocks = Registry::new();
        mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
        let mut store = DirStore::open(&dir, &blocks)?;
        store.begin_batch();
        store.write_state("authority-voyage", &voyage_record(AT, 717_000))?;
        mw_save::ChunkStore::flush(&mut store)?;
    }

    // 第一段：航行途中强制边界保存并直接模拟进程崩溃。
    let auth = open_service(&dir)?;
    auth.save_at_boundary(&dir)?;
    drop(auth);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (ore_mid, far_mid) = inspect_cargo(&dir)?;
    assert_eq!(ore_mid, 0, "在途期间本土箱子不能提前入库");
    assert_eq!(far_mid.freight.pods.len(), 1, "在途货舱不能丢失");
    assert_eq!(
        ore_mid + far_mid.freight.in_transit(),
        300,
        "途中存档守恒：不丢不重"
    );
    let hold_mid = far_mid.freight.hold;

    // 第二段：重启后推进时钟直到货舱到达，期间任意时刻均满足守恒。
    let auth = open_service(&dir)?;
    auth.spawn_ticker(Duration::from_millis(50));
    let deadline = Instant::now() + Duration::from_secs(12);
    let (ore_done, far_done) = loop {
        auth.save_at_boundary(&dir)?;
        let (ore, far) = inspect_cargo(&dir)?;
        let transit = far.freight.in_transit();
        assert_eq!(
            ore + transit,
            300,
            "到货前后货物只归属一处：ore={ore}, transit={transit}"
        );
        assert!(far.freight.hold >= hold_mid, "钻机存货不得无故减少");
        if ore == 300 && transit == 0 {
            break (ore, far);
        }
        assert!(
            Instant::now() < deadline,
            "货舱超时未到达：{ore}, {transit}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    assert!(far_done.freight.pods.is_empty());
    drop(auth);
    tokio::time::sleep(Duration::from_millis(200)).await;

    // 第三段：到达后再次崩溃重启并继续推进，不能重复入库。
    let auth = open_service(&dir)?;
    auth.spawn_ticker(Duration::from_millis(50));
    tokio::time::sleep(Duration::from_millis(600)).await;
    auth.save_at_boundary(&dir)?;
    drop(auth);

    let (ore_final, far_final) = inspect_cargo(&dir)?;
    assert_eq!(ore_final, 300, "重启后不能重复入库");
    assert_eq!(far_final.freight.in_transit(), 0);
    assert!(far_final.freight.pods.is_empty());
    assert_eq!(ore_done, ore_final);
    Ok(())
}
