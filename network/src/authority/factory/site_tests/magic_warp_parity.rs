//! 魔法失稳停机、输出保护、稳谐恢复与存读档的单机/独立服务端对拍测试（#4375）。

use super::super::domain_tests::{registry_of, whole_plan};
use super::super::*;
use super::magic_victory_parity::{revs, snap_with, solo_send};
use super::TERMINAL;
use crate::authority::pack_wire;
use mw_packs::{
    describe_site, magic_warp_view, pack_sites, translate_intent, SitePage, SiteValue,
    MAGIC_VICTORY_ID,
};
use mw_runtime::{RawCmd, World, WorldConfig};
use mw_save::{ChunkStore as _, DirStore};

fn submit_both(host: &mut FactoryHost, solo: &mut World, op: &mut u64, text: &str) -> bool {
    let s_res = host.system_command(MAGIC_VICTORY_ID, 1, text);
    *op += 1;
    let c_res = solo.submit(RawCmd {
        player: 1,
        op: *op,
        expected_revision: solo.revision(MAGIC_VICTORY_ID).unwrap(),
        target: MAGIC_VICTORY_ID.into(),
        payload: text.as_bytes().to_vec(),
    });
    assert_eq!(s_res.is_ok(), c_res.is_ok(), "mismatch for {text}");
    s_res.is_ok()
}

#[test]
fn warp_guard_halt_stabilize_and_reload_match_standalone_world() {
    let p = whole_plan();
    let mut reg = registry_of(&p);
    let snap = snap_with(&mut reg, "base:infusion_table_t1");
    let pos = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let coord = format!("{} {} {}", pos[0], pos[1], pos[2]);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("factory");
    host.step(&snap, &revs(), 0).unwrap();

    let mut solo = pack_sites().modules.build(WorldConfig::default()).unwrap();
    solo_send(
        &mut solo,
        1,
        mw_packs::TABLE_ID,
        &format!("place {coord} 1"),
    );
    host.state_mut()
        .sites
        .as_mut()
        .unwrap()
        .command(mw_packs::TABLE_ID, "store", TERMINAL, "quartz 1")
        .unwrap();
    solo_send(
        &mut solo,
        2,
        mw_packs::TABLE_ID,
        &format!("store {coord} quartz 1"),
    );

    let mut op = 2u64;
    let bad = format!("warp_craft {coord} 5 0 2");
    assert!(!submit_both(&mut host, &mut solo, &mut op, &bad));
    assert_eq!(host.magic_warp_view(pos).unwrap().counter, 0);
    let warn = format!("warp_craft {coord} 20 1 0");
    assert!(submit_both(&mut host, &mut solo, &mut op, &warn));
    assert_eq!(host.magic_warp_view(pos), magic_warp_view(&solo, pos));
    assert!(submit_both(&mut host, &mut solo, &mut op, &warn));
    let finish = format!("warp_finish {coord} 3 1 1");
    assert!(submit_both(&mut host, &mut solo, &mut op, &finish));
    assert_eq!(host.magic_warp_view(pos).unwrap().counter, 42);
    assert_eq!(host.magic_warp_view(pos), magic_warp_view(&solo, pos));

    let srv_page = SitePage::decode(&host.window_data(pos).unwrap()).unwrap();
    let solo_page = describe_site(&solo, pos).unwrap();
    assert_eq!(srv_page.rows, solo_page.rows);
    assert_eq!(srv_page.rows[0].1, SiteValue::Key("stalled".into()));
    assert!(!srv_page
        .actions
        .iter()
        .any(|a| a.key.starts_with("infuse_")));
    assert!(srv_page.actions.iter().any(|a| a.key == "table_clear"));

    store.begin_batch();
    host.save(&mut store).unwrap();
    store.flush().unwrap();
    drop((host, store));

    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("reopen");
    host.step(&snap, &revs(), 0).unwrap();
    let reloaded_warp = host.magic_warp_view(pos).unwrap();
    assert_eq!(reloaded_warp.counter, 42);
    assert!(!reloaded_warp.can_start);
    let reloaded_page = SitePage::decode(&host.window_data(pos).unwrap()).unwrap();
    assert_eq!(reloaded_page.rows[0].1, SiteValue::Key("stalled".into()));

    let arg = format!("0 {coord}");
    let (target, text) = translate_intent(MAGIC_VICTORY_ID, "stabilize", &arg, |_| {
        Some("stabilizer_brick".into())
    })
    .unwrap();
    host.system_command(target, 1, &text).unwrap();
    op += 1;
    solo_send(&mut solo, op, target, &text);
    assert_eq!(host.magic_warp_view(pos).unwrap().counter, 0);
    assert!(host.magic_warp_view(pos).unwrap().can_start);
    assert_eq!(host.magic_warp_view(pos), magic_warp_view(&solo, pos));
    let restored_page = SitePage::decode(&host.window_data(pos).unwrap()).unwrap();
    assert!(restored_page
        .actions
        .iter()
        .any(|a| a.key == "infuse_resonance_crystal"));
}
