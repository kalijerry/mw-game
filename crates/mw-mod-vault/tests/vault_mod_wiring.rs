//! 模组层库网接线集成测试：大宗存读、桌面终端、无线权限与子网隔离、编解码健壮性及 64 位远坐标确定性。

use mw_mod_vault::{disk_for, Network, VaultModule, VaultSnapshot, VaultSystem, VAULT_ID};
use mw_runtime::{Coord, ModuleSet, RawCmd, System, World, WorldConfig};
use mw_vault::bulk::{self, CELL_CAPACITY};
use mw_vault::media::Medium;
use mw_vault::register_vault_blocks;
use mw_vault::terminal::Terminal;
use mw_world::{BlockPos, BlockRegistry, Face, Registry, WorldEvent, AIR};

const FX: Coord = 3_000_000_000;
const FY: Coord = 500_000_000;
const FZ: Coord = -4_000_000_000;
const OX: Coord = -5_000_000_000;
const OZ: Coord = 6_000_000_000;
const INGOT: u32 = 17;
const GEAR: u32 = 29;

fn submit(w: &mut World, op: u64, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let rev = w.revision(VAULT_ID).unwrap();
    w.submit(RawCmd {
        target: VAULT_ID.into(),
        player,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}

fn u64_le(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes.try_into().expect("u64 长度"))
}

fn place_block(net: &mut Network, map: &mw_world::World, reg: &Registry, pos: BlockPos, k: &str) {
    let new = reg.lookup(k).unwrap();
    net.apply(map, &[WorldEvent::BlockChanged { pos, old: AIR, new }]);
}

fn subnet_cmds(x: Coord, y: Coord, z: Coord) -> [String; 5] {
    [
        format!("place {x} {y} {z} vault_hub_core"),
        format!("place {} {y} {z} vault_line_trunk", x + 1),
        format!("place {} {} {z} vault_term", x + 1, y + 1),
        format!("place {} {y} {z} vault_rack", x + 2),
        format!("disk_add {} {y} {z} item 2 0", x + 2),
    ]
}

fn ticket_cmd(area: u32, x: Coord, y: Coord, z: Coord) -> String {
    let (cx, cy, cz) = (x.div_euclid(16), y.div_euclid(16), z.div_euclid(16));
    format!("ticket_sync {area} {cx} {cy} {cz} 1 1 perm")
}

#[test]
fn bulk_desktop_terminal_and_cuts_codec_roundtrip() {
    let mut blocks = Registry::new();
    register_vault_blocks(&mut blocks).unwrap();
    let map = mw_world::World::new();
    let mut net = Network::new(&blocks);
    let term = BlockPos::new(FX, FY, FZ);
    let line = BlockPos::new(FX + 1, FY, FZ);
    let rack = BlockPos::new(FX + 1, FY, FZ + 1);
    let core = BlockPos::new(FX + 2, FY, FZ);

    for (p, key) in [
        (term, "base:vault_term"),
        (line, "base:vault_line_light"),
        (rack, "base:vault_rack"),
        (core, "base:vault_bulk_core"),
    ] {
        place_block(&mut net, &map, &blocks, p, key);
    }
    for dx in -2..=2 {
        for dz in -2..=2 {
            let cell = BlockPos::new(core.x + dx, core.y + 1, core.z + dz);
            place_block(&mut net, &map, &blocks, cell, "base:vault_bulk_cell");
        }
    }
    assert_eq!(
        net.stored().disk(core, 0).unwrap().limits.total,
        25 * CELL_CAPACITY
    );
    let disk = disk_for("vault_disk_1").unwrap();
    net.racks().insert(rack, 0, disk).unwrap();

    // 大宗锁物品后，经网络存取并通过桌面终端视图统一读取。
    let mut store = net.racks().eject(core, 0).unwrap();
    assert!(bulk::lock(&mut store, Some(INGOT)));
    net.racks().insert(core, 0, store).unwrap();
    assert_eq!(net.put(term, Medium::Item, INGOT, 500), Some(Ok(500)));
    assert_eq!(net.put(term, Medium::Item, GEAR, 12), Some(Ok(12)));

    let view = Terminal::default();
    let list = net.entries(term, &view, &|_, k| format!("k_{k}")).unwrap();
    assert_eq!(list.iter().find(|e| e.key == INGOT).unwrap().count, 500);
    assert_eq!(list.iter().find(|e| e.key == GEAR).unwrap().count, 12);
    assert_eq!(net.stored().disk(core, 0).unwrap().count(INGOT), 500);
    assert_eq!(net.stored().disk(rack, 0).unwrap().count(GEAR), 12);

    // 扳手断开连接面后终端隔离，断面编解码往返保留且拒收损坏载荷。
    assert!(net.toggle_cut(line, Face::NegX).is_some());
    assert!(net.entries(term, &view, &|_, _| String::new()).is_none());
    let cuts = net.save_cuts();
    let mut restored = Network::new(&blocks);
    restored.load_cuts(&cuts).unwrap();
    assert_eq!(restored.save_cuts(), cuts);
    if !cuts.is_empty() {
        assert!(restored.load_cuts(&cuts[..cuts.len() - 1]).is_err());
    }
    assert!(restored.load_cuts(&[0xff, 0x00, 0xaa]).is_err());

    assert!(net.toggle_cut(line, Face::NegX).is_some());
    assert_eq!(net.take(term, Medium::Item, INGOT, 120, 120), Some(Ok(120)));
    assert_eq!(net.stored().disk(core, 0).unwrap().count(INGOT), 380);
}

#[test]
fn wireless_subnet_isolation_and_relay_permission_boundaries() {
    let mut sys = VaultSystem::empty();
    let (tx_a, ty_a) = (FX + 1, FY + 1);
    let (tx_b, ty_b) = (OX + 1, FY + 1);
    for c in subnet_cmds(FX, FY, FZ)
        .into_iter()
        .chain(subnet_cmds(OX, FY, OZ))
        .chain([
            format!("insert 1 {tx_a} {ty_a} {FZ} item {INGOT} 40"),
            format!("ap_add 1 0 {FX} {FY} {FZ} 4 1"),
            format!("wt_bind 1 50 1 0 {FX} {FY} {FZ}"),
            "wt_upgrade 1 50 cross_dim".into(),
            format!("wt_card_add 1 1 {INGOT} 2 {GEAR} 1 500"),
            "acl_set 1 2 7".into(), // VIEW | INSERT | EXTRACT，无 MANAGE
        ])
    {
        sys.command_as(1, 0, c.as_bytes()).unwrap();
    }

    // 绑定在子网 A 的无线终端禁止访问子网 B 终端。
    let far_loc = format!("2 {FX} {FY} {FZ}");
    let term_b = format!("{tx_b} {ty_b} {OZ}");
    for bad in [
        format!("wt_query 1 50 1 {far_loc} {term_b} item {INGOT}"),
        format!("wt_insert 1 50 2 {far_loc} {term_b} item {INGOT} 1"),
        format!("wt_extract 1 50 3 {far_loc} {term_b} item {INGOT} 1"),
        format!("wt_order 1 50 4 {far_loc} {term_b} {GEAR} 1 1 1"),
    ] {
        assert!(sys.command_as(1, 0, bad.as_bytes()).is_err(), "{bad}");
    }

    // 无 MANAGE 权限的玩家（2）不可配置基础设施与中继。
    for bad in [
        "ticket_sync 0 0 0 0 1 1 perm".into(),
        "ticket_clear 0".into(),
        format!("ap_add 2 0 {OX} {FY} {OZ} 2 1"),
        format!("xrelay_add 1 0 2 {FX} {FY} {FZ} {OX} {FY} {OZ} 2 100 1 1"),
        format!("relay_add 2 30 1 10 power tx enhanced 0 {FX} {FY} {FZ} 1 50"),
        "relay_auth 2 10 2".into(),
        "relay_charge 2 10 10".into(),
        format!("wt_card_add 2 2 {INGOT} 1 {GEAR} 1 200"),
    ] {
        assert!(sys.command_as(2, 0, bad.as_bytes()).is_err(), "{bad}");
    }

    // 跨网络同频道号中继必须隔离，未授权玩家被拒。
    for c in [
        ticket_cmd(0, FX, FY, FZ),
        ticket_cmd(2, OX, FY, OZ),
        format!("relay_add 1 21 1 10 power tx enhanced 0 {FX} {FY} {FZ} 1 80"),
        format!("relay_add 1 22 2 10 power rx enhanced 2 {OX} {FY} {OZ} 1 80"),
        format!("relay_add 1 23 1 10 power rx enhanced 2 {OX} {FY} {OZ} 1 80"),
    ] {
        sys.command_as(1, 0, c.as_bytes()).unwrap();
    }
    assert!(sys.command_as(1, 0, b"relay_transfer 1 21 22 50").is_err());
    assert!(sys.command_as(2, 0, b"relay_transfer 2 21 23 50").is_err());
    sys.command_as(1, 0, b"relay_auth 1 21 2").unwrap();
    sys.command_as(1, 0, b"relay_auth 1 23 2").unwrap();
    let xfer = sys.command_as(2, 10, b"relay_transfer 2 21 23 50").unwrap();
    assert_eq!(xfer.len(), 24);
    assert_eq!(u64_le(&xfer[0..8]), 50);

    // 无线查询在子网 A 上正常生效。
    let q_cmd = format!("wt_query 1 50 9 {far_loc} {tx_a} {ty_a} {FZ} item {INGOT}");
    let q = sys.command_as(1, 20, q_cmd.as_bytes()).unwrap();
    assert_eq!(u64_le(&q), 40);
}

#[test]
fn state_codec_roundtrip_and_rejects_corrupt_truncated_and_invalid_payloads() {
    let mut sys = VaultSystem::empty();
    let (tx, ty) = (FX + 1, FY + 1);
    for c in subnet_cmds(FX, FY, FZ).into_iter().chain([
        format!("disk_add {} {FY} {FZ} fluid 1 -2", FX + 2),
        format!("insert 1 {tx} {ty} {FZ} item {INGOT} 15"),
        format!("insert 1 {tx} {ty} {FZ} fluid 3 1200"),
        format!("disk_eject {} {FY} {FZ} 1", FX + 2),
        "acl_set 1 5 3".into(),
        format!("ap_add 1 0 {FX} {FY} {FZ} 4 1"),
        format!("xrelay_add 1 0 2 {FX} {FY} {FZ} {OX} {FY} {OZ} 3 150 1 1,5"),
        format!("wt_bind 1 77 1 0 {FX} {FY} {FZ}"),
        "wt_upgrade 1 77 cross_dim".into(),
        format!("wt_card_add 1 1 {INGOT} 2 {GEAR} 1 500"),
        "ticket_sync 0 0 0 0 1 1 perm".into(),
        format!("relay_add 1 31 1 8 item tx enhanced 0 {FX} {FY} {FZ} 1 20"),
    ]) {
        sys.command_as(1, 100, c.as_bytes()).unwrap();
    }

    let ver = sys.version();
    let saved = sys.save();
    let restored = sys.restore(ver, &saved).expect("完整存档应可无损恢复");
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.snapshot(), sys.snapshot());

    // 版本非法、空载荷、多点截断、尾随多余字节均须拒收。
    assert!(sys.restore(ver + 1, &saved).is_err());
    assert!(sys.restore(0, &saved).is_err());
    assert!(sys.restore(ver, &[]).is_err());
    for len in [1, 12, saved.len() / 4, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(ver, &saved[..len]).is_err(), "len={len}");
    }
    let mut extended = saved.clone();
    extended.push(0x42);
    assert!(sys.restore(ver, &extended).is_err());

    // 破坏脏标记及无线尾段魔数 `WL01` 须拒收。
    let mut bad_dirty = saved.clone();
    bad_dirty[24..28].copy_from_slice(&2u32.to_le_bytes());
    assert!(sys.restore(ver, &bad_dirty).is_err());
    let mut bad_magic = saved.clone();
    let pos = bad_magic.windows(4).position(|w| w == b"WL01").unwrap();
    bad_magic[pos + 3] = b'9';
    assert!(sys.restore(ver, &bad_magic).is_err());

    // 非法命令载荷（非 UTF-8、空、未知、伪造身份）须拒收。
    for bad in [&[0xff, 0xfe][..], b"", b"no_such_vault_cmd"] {
        assert!(sys.command_as(1, 100, bad).is_err());
    }
    assert!(sys.command_as(5, 100, b"acl_set 1 5 31").is_err());
}

#[test]
fn far_coord_wireless_order_is_deterministic_across_steps_and_threads() {
    let run = |threads: usize, steps: &[u64]| {
        let mut mods = ModuleSet::new();
        mods.add(VaultModule);
        let cfg = WorldConfig {
            seed: 2026,
            tick_ms: 50,
            threads,
        };
        let mut w = mods.build(cfg).unwrap();
        let term = format!("{} {} {FZ}", FX + 1, FY + 1);
        let caller = format!("2 {OX} {FY} {OZ}");
        let setup = subnet_cmds(FX, FY, FZ).into_iter().chain([
            format!("insert 1 {term} item {INGOT} 20"),
            format!("ap_add 1 0 {FX} {FY} {FZ} 4 1"),
            format!("wt_card_add 1 1 {INGOT} 2 {GEAR} 1 1000"),
            format!("wt_bind 1 99 1 0 {FX} {FY} {FZ}"),
            "wt_upgrade 1 99 cross_dim".into(),
            ticket_cmd(0, FX, FY, FZ),
            format!("wt_order 1 99 1 {caller} {term} {GEAR} 3 2 1"),
        ]);
        let mut op = 1;
        for c in setup {
            submit(&mut w, op, 1, &c).unwrap();
            op += 1;
        }
        // 越界极端坐标 Coord::MIN / Coord::MAX 必须拒收且不污染世界摘要。
        let before = w.digest();
        for edge in [Coord::MIN, Coord::MAX] {
            let bad = format!("place {edge} 0 0 vault_term");
            assert!(submit(&mut w, op, 1, &bad).is_err());
            op += 1;
        }
        assert_eq!(w.digest(), before);

        for dt in steps {
            w.advance(*dt).unwrap();
        }
        let q = format!("wt_query 1 99 2 {caller} {term} item {GEAR}");
        let left = u64_le(&submit(&mut w, op, 1, &q).unwrap());
        let snap = w.snapshot::<VaultSnapshot>().unwrap().1.clone();
        (w.digest(), left, snap)
    };

    let expected = run(1, &[2_050]);
    assert_eq!(expected.1, 3);
    assert_eq!(run(4, &[50, 150, 800, 1_050]), expected);
}
