//! 通用检查：有专用页面的方块，单独放下后右键要开到自己的页面，不能被通用机器窗口挡住。

use super::domain_tests::{registry_of, whole_plan};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_factory_host::MachineWindow;
use mw_packs::SitePage;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn every_block_with_its_own_page_opens_it() {
    let plan = whole_plan();
    let reg = registry_of(&plan);
    let items = Arc::new(pack_wire::build(&plan).unwrap().0);
    // 各朝向是同一台设备，只查不带后缀的那个。
    let names: Vec<String> = (1..reg.len() as u32)
        .filter_map(|id| Some(reg.def(mw_world::BlockId(id))?.name.clone()))
        .filter(|n| n.matches(':').count() == 1 && mw_packs::has_site_page(n))
        .collect();
    assert!(!names.is_empty());
    let pos = BlockPos::new(8, 8, 8);
    // 一次摆一台，省得相邻的设备互相成形。
    let dir = tempfile::tempdir().unwrap();
    let mut blocked = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let mut store =
            DirStore::create(dir.path().join(i.to_string()), &reg, Default::default()).unwrap();
        let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
            .unwrap()
            .unwrap();
        let mut chests = ChestHost::new(items.clone());
        let mut chunk = Chunk::filled(AIR);
        chunk.set(pos.local(), reg.lookup(name).unwrap());
        let snap = TerrainSnapshot {
            log: Default::default(),
            placements: 1,
            chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
        };
        let revs = BTreeMap::from([([0, 0, 0], 1)]);
        host.step_chests(&snap, &revs, 0, &mut chests.containers)
            .unwrap();
        // 没成形的控制器不开页面，不算。
        let Some(bytes) = host.window_for([8, 8, 8], |_| true) else {
            continue;
        };
        let machine_only = MachineWindow::decode(&bytes).is_ok_and(|w| w.page.is_empty());
        if machine_only && SitePage::decode(&bytes).is_err() {
            blocked.push(name);
        }
    }
    assert!(
        blocked.is_empty(),
        "专用页面被通用机器窗口挡住：{blocked:?}"
    );
}
