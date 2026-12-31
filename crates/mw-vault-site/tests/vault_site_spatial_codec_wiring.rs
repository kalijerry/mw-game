//! `mw-vault-site` 的站点拓扑、盘架与多网索引、空间封存与编解码接线集成测试。

use mw_coord::from_i64;
use mw_vault::channels::{DeviceKind, LineKind, Verdict};
use mw_vault::media::{Medium, Store};
use mw_vault::register_vault_blocks;
use mw_vault::vault::Stock;
use mw_vault_site::{edge_of, Capsule, Racks, Role, Site, SpatialError, SLOTS};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Face, Registry, World, AIR,
};

fn far_pos(x: i64, y: i64, z: i64) -> BlockPos {
    BlockPos::new(
        from_i64(x).expect("x 在 Coord 范围内"),
        from_i64(y).expect("y 在 Coord 范围内"),
        from_i64(z).expect("z 在 Coord 范围内"),
    )
}

fn make_world_and_registry() -> (World, Registry) {
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1; 6];
    reg.register(stone).unwrap();
    register_vault_blocks(&mut reg).unwrap();
    let mut world = World::new();
    for x in -1..=2 {
        for y in -1..=2 {
            for z in -1..=2 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    (world, reg)
}

#[test]
fn restore_roles_is_order_independent_and_shares_rack_lists_across_endpoints() {
    let entries = vec![
        (BlockPos::new(2, 1, 0), Role::Device(DeviceKind::Works)),
        (BlockPos::new(1, 1, 0), Role::Device(DeviceKind::Rack)),
        (BlockPos::new(0, 1, 0), Role::Device(DeviceKind::Terminal)),
        (BlockPos::new(3, 1, 0), Role::Device(DeviceKind::ExtPort)),
        (BlockPos::new(4, 1, 0), Role::Device(DeviceKind::Signal)),
        (BlockPos::new(0, 0, 0), Role::Line(LineKind::Trunk, 0)),
        (BlockPos::new(1, 0, 0), Role::Line(LineKind::Trunk, 0)),
        (BlockPos::new(2, 0, 0), Role::Line(LineKind::Trunk, 0)),
        (BlockPos::new(3, 0, 0), Role::Line(LineKind::Trunk, 0)),
        (BlockPos::new(4, 0, 0), Role::Line(LineKind::Trunk, 0)),
        (BlockPos::new(5, 0, 0), Role::Core),
        (BlockPos::new(5, 1, 0), Role::Device(DeviceKind::BulkItem)),
    ];
    let mut reversed = entries.clone();
    reversed.reverse();

    let mut a = Site::default();
    let mut b = Site::default();
    a.restore_roles(entries);
    b.restore_roles(reversed);

    let placed_a: Vec<_> = a.placed().collect();
    let placed_b: Vec<_> = b.placed().collect();
    assert_eq!(placed_a, placed_b);
    assert_eq!(a.devices(), b.devices());
    assert_eq!(a.verdicts(), b.verdicts());

    let term = BlockPos::new(0, 1, 0);
    let works = BlockPos::new(2, 1, 0);
    let port = BlockPos::new(3, 1, 0);
    let signal = BlockPos::new(4, 1, 0);
    let rack = BlockPos::new(1, 1, 0);
    let bulk = BlockPos::new(5, 1, 0);

    let list_term = a.net_of(term).expect("终端应能看到存储位置");
    assert_eq!(list_term.as_ref(), &[rack, bulk]);
    for p in [works, port, signal] {
        let other = a.net_of(p).expect("各类端点应共享同一份名单");
        assert!(std::sync::Arc::ptr_eq(list_term, other));
    }
    assert_eq!(a.racks_for(term), b.racks_for(term));
    assert!(a.online(rack) && a.online(bulk));
}

#[test]
fn shared_rack_synchronizes_stock_across_two_disjoint_networks() {
    let mut site = Site::default();
    let rack = BlockPos::new(1, 0, 0);
    let net_a_line = BlockPos::new(0, 0, 0);
    let term_a = BlockPos::new(0, 1, 0);
    let net_b_line = BlockPos::new(2, 0, 0);
    let term_b = BlockPos::new(2, 1, 0);

    site.set_role(net_a_line, Some(Role::Line(LineKind::Light, 1)));
    site.set_role(term_a, Some(Role::Device(DeviceKind::Terminal)));
    site.set_role(net_b_line, Some(Role::Line(LineKind::Light, 2)));
    site.set_role(term_b, Some(Role::Device(DeviceKind::Terminal)));
    site.set_role(rack, Some(Role::Device(DeviceKind::Rack)));

    let list_a = site.net_of(term_a).unwrap().clone();
    let list_b = site.net_of(term_b).unwrap().clone();
    assert_eq!(list_a.as_ref(), &[rack]);
    assert_eq!(list_b.as_ref(), &[rack]);

    let mut racks = Racks::new();
    let low = Store::disk(Medium::Item, 1).unwrap().with_priority(1);
    let high = Store::disk(Medium::Item, 1).unwrap().with_priority(5);
    assert_eq!(racks.insert_first(rack, low).ok(), Some(0));
    assert_eq!(racks.insert_first(rack, high).ok(), Some(1));

    // 通过 A 网写入，高优先级盘位 1 应优先承接。
    {
        let mut stock_a = racks.net(&list_a).unwrap();
        let dep = stock_a.insert(Medium::Item, 42, 120);
        assert_eq!((dep.stored, dep.rest, dep.reason), (120, 0, None));
    }
    assert_eq!(racks.disk(rack, 1).unwrap().count(42), 120);
    assert_eq!(racks.disk(rack, 0).unwrap().count(42), 0);

    // 同一盘架在 B 网的视图应立即同步看到刚刚写入的库存并完成扣减。
    {
        let mut stock_b = racks.net(&list_b).unwrap();
        assert_eq!(stock_b.total(Medium::Item, 42), 120);
        assert_eq!(stock_b.extract(Medium::Item, 42, 70), 70);
    }
    assert_eq!(racks.net(&list_a).unwrap().total(Medium::Item, 42), 50);

    // 调高盘位 0 优先级后，新写入应转入盘位 0。
    assert!(racks.configure(rack, 0, |d| d.priority = 10));
    assert!(!racks.configure(rack, 7, |d| d.priority = 10));
    let dep = racks.net(&list_b).unwrap().insert(Medium::Item, 99, 30);
    assert_eq!((dep.stored, dep.rest), (30, 0));
    assert_eq!(racks.disk(rack, 0).unwrap().count(99), 30);
    assert_eq!(racks.disks_in(rack), 2);
    assert!(racks.contains(rack));
}

#[test]
fn retarget_and_idle_eviction_preserve_consistency_after_disconnects() {
    let mut racks = Racks::new();
    let mut lists = Vec::new();
    for i in 0..6 {
        let p = BlockPos::new(i * 10, 0, 0);
        let mut d = Store::disk(Medium::Item, 1).unwrap();
        d.insert(7, (i as u64) + 1);
        racks.insert(p, 0, d).unwrap();
        let list: mw_vault_site::RackList = [p].into();
        let got = racks.net(&list).unwrap().total(Medium::Item, 7);
        assert_eq!(got, (i as u64) + 1);
        lists.push(list);
    }
    // 全部断开以触发超过 IDLE_KEPT 的闲置索引回收，再重新打开核对数据仍在盘架上。
    racks.retarget(std::iter::empty());
    for (i, list) in lists.iter().enumerate() {
        let got = racks.net(list).unwrap().total(Medium::Item, 7);
        assert_eq!(got, (i as u64) + 1);
    }
    let last = racks.eject_last(lists[0][0]).expect("应弹出最后一张盘");
    assert_eq!(last.count(7), 1);
    assert_eq!(racks.net(&lists[0]).unwrap().total(Medium::Item, 7), 0);
    assert!(racks.contains(lists[0][0]));
    assert!(racks.take_all(lists[0][0]).is_empty());
    assert!(!racks.contains(lists[0][0]));
    assert_eq!(SLOTS, 8);
}

#[test]
fn repaint_preserves_cuts_and_far_coord_topology_works() {
    let reg = Registry::new();
    let mut site = Site::new(&reg);
    let a = far_pos((1 << 31) + 4096, 64, -99_900_000_000);
    let b = a.offset([1, 0, 0]);
    let term = a.offset([0, 1, 0]);
    let rack = b.offset([0, 1, 0]);

    site.set_role(a, Some(Role::Line(LineKind::Light, 0)));
    site.set_role(b, Some(Role::Line(LineKind::Light, 0)));
    site.set_role(term, Some(Role::Device(DeviceKind::Terminal)));
    site.set_role(rack, Some(Role::Device(DeviceKind::Rack)));
    assert_eq!(site.racks_for(term), &[rack]);
    assert_eq!(site.toggle_cut(a, Face::PosX), Some(true));
    assert_eq!(site.racks_for(term), &[] as &[BlockPos]);

    // 换色不清除断面，但改成控制核会清除断面。
    site.set_role(a, Some(Role::Line(LineKind::Trunk, 3)));
    assert_ne!(site.cut_mask(a), 0);
    assert_eq!(site.racks_for(term), &[] as &[BlockPos]);
    site.set_role(a, Some(Role::Core));
    assert_eq!(site.cut_mask(a), 0);
    assert_eq!(
        site.verdicts().get(&term),
        Some(&Verdict::Online { hops: 1 })
    );
    assert_eq!(site.racks_for(term), &[rack]);

    let rev = site.revision();
    site.set_sources(std::collections::BTreeMap::new());
    assert_eq!(site.revision(), rev);
}

#[test]
fn capsule_codec_rejects_all_malformed_inputs() {
    let cap = Capsule {
        edge: edge_of(1).unwrap(),
        names: vec!["base:stone".into(), "base:vault_rack".into()],
        cells: {
            let mut c = vec![0u16; 64];
            c[0] = 1;
            c[63] = 2;
            c
        },
    };
    let good = cap.to_bytes();
    assert_eq!(Capsule::from_bytes(&good), Ok(cap.clone()));

    // 空字节、截断头部、错误版本。
    assert!(Capsule::from_bytes(&[]).is_err());
    assert!(Capsule::from_bytes(&[1]).is_err());
    let mut bad_ver = good.clone();
    bad_ver[0] = 2;
    assert!(Capsule::from_bytes(&bad_ver).is_err());

    // 非法 UTF-8 名称。
    let mut bad_utf8 = vec![1, 4];
    bad_utf8.extend_from_slice(&1u16.to_le_bytes());
    bad_utf8.extend_from_slice(&2u16.to_le_bytes());
    bad_utf8.extend_from_slice(&[0xff, 0xfe]);
    assert!(Capsule::from_bytes(&bad_utf8).is_err());

    // 游程长度为 0。
    let mut zero_run = vec![1, 4];
    zero_run.extend_from_slice(&0u16.to_le_bytes());
    zero_run.extend_from_slice(&0u32.to_le_bytes());
    zero_run.extend_from_slice(&0u16.to_le_bytes());
    assert!(Capsule::from_bytes(&zero_run).is_err());

    // 游程总格数越界。
    let mut overflow_run = vec![1, 4];
    overflow_run.extend_from_slice(&0u16.to_le_bytes());
    overflow_run.extend_from_slice(&65u32.to_le_bytes());
    overflow_run.extend_from_slice(&0u16.to_le_bytes());
    assert!(Capsule::from_bytes(&overflow_run).is_err());

    // 索引超出名称表范围。
    let mut bad_palette = vec![1, 4];
    bad_palette.extend_from_slice(&1u16.to_le_bytes());
    bad_palette.extend_from_slice(&1u16.to_le_bytes());
    bad_palette.extend_from_slice(b"a");
    bad_palette.extend_from_slice(&64u32.to_le_bytes());
    bad_palette.extend_from_slice(&2u16.to_le_bytes());
    assert!(Capsule::from_bytes(&bad_palette).is_err());
}

#[test]
fn capsule_seal_codec_unseal_wires_into_site_and_far_coord_plans() {
    let (mut world, reg) = make_world_and_registry();
    let line = reg.lookup("base:vault_line_light").unwrap();
    let term = reg.lookup("base:vault_term").unwrap();
    let rack = reg.lookup("base:vault_rack").unwrap();
    let origin = BlockPos::new(1, 1, 1);

    world.set_block(origin, line);
    world.set_block(origin.offset([1, 0, 0]), line);
    world.set_block(origin.offset([0, 1, 0]), term);
    world.set_block(origin.offset([1, 1, 0]), rack);

    let cap = Capsule::seal(&mut world, &reg, origin, 1, &|_| false).unwrap();
    assert_eq!(cap.blocks(), 4);
    assert_eq!(world.block(origin), Some(AIR));

    let bytes = cap.to_bytes();
    let decoded = Capsule::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, cap);

    let target = BlockPos::new(18, 2, 18);
    assert_eq!(decoded.unseal(&mut world, &reg, target), Ok(0));

    let mut site = Site::new(&reg);
    let events = world.drain_events();
    site.apply(&world, &events);
    let new_term = target.offset([0, 1, 0]);
    let new_rack = target.offset([1, 1, 0]);
    assert!(site.online(new_term));
    assert_eq!(site.racks_for(new_term), &[new_rack]);

    // 64 位远坐标下 plan_seal / plan_unseal 应精确定位错误且不截断坐标。
    let far = far_pos(-99_900_000_000, 128, (1 << 31) + 1024);
    let stone_at = far.offset([2, 1, 3]);
    let name_at = |p: BlockPos| Some((p == stone_at).then(|| "base:stone".to_string()));
    let (far_cap, taken) =
        Capsule::plan_seal(far, 1, &name_at, &|name| name == "base:stone").unwrap();
    assert_eq!(taken, vec![stone_at]);
    assert_eq!(far_cap.blocks(), 1);

    let dst = far_pos((1 << 31) + 2048, 256, -99_900_000_000);
    let occupied = dst.offset([2, 1, 3]);
    let err = far_cap.plan_unseal(dst, &|p| Some((p == occupied).then(|| "base:stone".into())));
    assert_eq!(err, Err(SpatialError::Occupied(occupied)));
}
