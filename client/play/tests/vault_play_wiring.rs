//! 客户端玩法层库网接线集成测试：
//! 覆盖远端终端筛选排序与异常行过滤、工艺卡/盘架/巨库/端口/记忆卡与提示接线、
//! `VaultNet` 存取与容量/离线/缺料/断开面拒收、`VaultOp` 编解码健壮性，
//! 以及 64 位 `Coord` 远坐标确定性。
#![cfg(feature = "vault")]

use mw_items::{DataId, ItemRegistry, ItemStack};
use mw_play::{default_blocks, default_items, PackConfig, VaultFilter, VoxelGame};
use mw_stream::StreamConfig;
use mw_vault_host::{
    decode_status, disk_for, encode_status, Medium, RemoteCard, RemoteDisk, VaultNet, VaultOp,
    MAX_MOVE_QTY, MAX_ORDER_QTY, MEMORY_ITEM, PORT_CARD_SLOTS,
};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, Face, World, AIR};
use std::sync::Arc;

const FAR_X: Coord = 1_000_000_003;
const FAR_Z: Coord = -1_000_000_005;
const DEEP_X: Coord = 3_000_000_000;
const DEEP_Z: Coord = -4_000_000_000;
const FAR: BlockPos = BlockPos::new(FAR_X, 64, FAR_Z);
const DEEP: BlockPos = BlockPos::new(DEEP_X, 120, DEEP_Z);

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_remote() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let (models, src) = (Default::default(), Arc::new(Empty));
    VoxelGame::open_remote(&models, src, glam::Vec3::ZERO, cfg, PackConfig::default()).unwrap()
}

fn set_remote_blocks(game: &mut VoxelGame, anchor: BlockPos, blocks: &[(BlockPos, &str)]) {
    let (mut chunk, reg) = (Chunk::default(), game.registry());
    for &(pos, name) in blocks {
        assert_eq!(pos.chunk(), anchor.chunk());
        chunk.set(pos.local(), reg.lookup(name).unwrap());
    }
    game.apply_remote_chunk(anchor.chunk(), chunk);
}

fn st(items: &ItemRegistry, key: &str) -> ItemStack {
    ItemStack::new(items.id(key).unwrap(), 1)
}

fn vf(items: bool, fluids: bool, desc: bool, search: &str) -> VaultFilter {
    VaultFilter {
        items,
        fluids,
        by_count: true,
        descending: desc,
        search: search.into(),
    }
}

type Site = (
    mw_world::Registry,
    ItemRegistry,
    World,
    VaultNet,
    [BlockPos; 4],
);

fn build_site(base: BlockPos) -> Site {
    let blocks = default_blocks().unwrap();
    let (items, _) = default_items().unwrap();
    let (mut world, mut net) = (World::new(), VaultNet::new(&blocks));
    world.insert_chunk(base.chunk(), Chunk::filled(AIR));
    world.drain_events();
    let line = BlockPos::new(base.x + 1, base.y, base.z);
    let term = BlockPos::new(base.x + 1, base.y + 1, base.z);
    let rack = BlockPos::new(base.x + 2, base.y, base.z);
    let parts = [
        (base, "base:vault_hub_core"),
        (line, "base:vault_line_light"),
        (term, "base:vault_term"),
        (rack, "base:vault_rack"),
    ];
    for (pos, name) in parts {
        world.set_block(pos, blocks.lookup(name).unwrap());
    }
    let events = world.drain_events();
    net.apply(&world, &events, &events);
    (blocks, items, world, net, [base, line, term, rack])
}

#[test]
fn remote_vault_terminal_filter_sort_and_malformed_rows() {
    let game = open_remote();
    let rows = [
        ("stone", false, 12, false),
        ("workbench", false, 3, true),
        ("7:water", true, 500, false),
        ("no_such_item_xyz", false, 99, false),
        ("not_a_number:water", true, 50, false),
        ("", true, 10, false),
    ];
    let counts = |f: VaultFilter| -> Vec<u64> {
        game.online_vault_lines(rows, &f)
            .into_iter()
            .map(|r| r.count)
            .collect()
    };
    assert_eq!(counts(vf(true, true, false, "")), [3, 12, 500]);
    assert_eq!(counts(vf(true, true, true, "")), [500, 12, 3]);
    assert_eq!(counts(vf(true, false, false, "")), [3, 12]);
    let fluids = game.online_vault_lines(rows, &vf(false, true, false, ""));
    assert_eq!(fluids.len(), 1);
    assert!(fluids[0].fluid && fluids[0].key == 7 && fluids[0].count == 500);
    assert!(counts(vf(false, false, false, "")).is_empty());

    // 未登记的资源键（含附加标签后缀）会被静默忽略；搜索按登记键匹配。
    let tagged = [("stone#ignored_tag_xyz", false, 5, false)];
    assert!(game
        .online_vault_lines(tagged, &vf(true, false, false, "stone"))
        .is_empty());
    assert!(game
        .online_vault_lines(rows, &vf(true, false, false, "no_match_xyz"))
        .is_empty());
    assert_eq!(
        game.online_vault_lines(rows, &vf(true, false, false, "stone"))
            .len(),
        1
    );
}

#[test]
fn remote_vault_cards_disks_ports_and_bulk_guards_at_far_coord() {
    let mut game = open_remote();
    let at = |dx: Coord| BlockPos::new(FAR.x + dx, FAR.y, FAR.z);
    let p: Vec<_> = (0..9).map(at).collect();
    let [feed, asm, rack, bulk, port_in, port_out, signal, point, stone] = p[..] else {
        unreachable!()
    };
    let placed = [
        (feed, "base:vault_port_feed"),
        (asm, "base:vault_assembler"),
        (rack, "base:vault_rack"),
        (bulk, "base:vault_bulk_core"),
        (port_in, "base:vault_port_in"),
        (port_out, "base:vault_port_out"),
        (signal, "base:vault_port_signal"),
        (point, "base:vault_wireless_point"),
        (stone, "base:stone"),
    ];
    set_remote_blocks(&mut game, FAR, &placed);

    let it = game.items();
    let (pc, ac) = (st(it, "vault_rcard_proc"), st(it, "vault_rcard_asm"));
    let (disk, wrench, mem, plain) = (
        st(it, "vault_disk_1"),
        st(it, "flow_tool"),
        st(it, MEMORY_ITEM),
        st(it, "stone"),
    );
    let mut tagged = st(it, "stone");
    tagged.data = Some(DataId(1));

    assert_eq!(game.online_card_use(feed, Some(pc)), Some(Ok(())));
    assert_eq!(game.online_card_use(asm, Some(ac)), Some(Ok(())));
    assert!(game.online_card_use(feed, Some(ac)).unwrap().is_err());
    assert!(game.online_card_use(asm, Some(pc)).unwrap().is_err());
    assert_eq!(game.online_card_use(stone, Some(plain)), None);

    let card = Some(RemoteCard::default());
    assert_eq!(game.online_card_slot(&[card.clone(), None]).0, Some(1));
    assert_eq!(game.online_card_slot(&[card]).0, None);

    assert!(game.online_rack_takes(rack, Some(disk)));
    assert!(!game.online_rack_takes(rack, Some(plain)));
    assert!(!game.online_rack_takes(stone, Some(plain)));
    let rd = Some(RemoteDisk {
        item: "vault_disk_1".into(),
        used: 10,
        cap: 1024,
        fluid: false,
        priority: 0,
        partition: None,
    });
    assert_eq!(game.online_disk_bay(&[rd.clone(), None]).0, Some(1));
    assert_eq!(game.online_disk_bay(&[rd]).0, None);

    assert_eq!(game.online_bulk_look(bulk, None), Some(false));
    assert_eq!(game.online_bulk_look(bulk, Some(wrench)), Some(true));
    assert_eq!(game.online_bulk_look(bulk, Some(plain)), None);
    assert_eq!(game.online_bulk_look(stone, None), None);
    let lock = |h| game.online_bulk_lock(bulk, h).unwrap().0;
    assert!(lock(None).is_none() && lock(Some(tagged)).is_none());
    assert_eq!(lock(Some(plain)).as_deref(), Some("stone"));
    assert!(game.online_bulk_lock(stone, None).is_none());
    assert!(game.online_card_port(port_in) && game.online_card_port(port_out));
    assert!(game.online_signal_port(signal) && game.online_point(point));
    let (sp, rg) = (st(it, "vault_card_speed"), st(it, "vault_card_range"));
    let (inv, fz) = (st(it, "vault_card_invert"), st(it, "vault_card_fuzzy"));
    assert!(game.fits_card(port_in, Some(sp)) && game.fits_card(port_out, Some(sp)));
    assert!(game.fits_card(point, Some(rg)) && !game.fits_card(port_in, Some(rg)));
    assert!(game.fits_card(port_in, Some(inv)) && !game.fits_card(port_out, Some(inv)));
    assert!(game.fits_card(port_out, Some(fz)) && !game.fits_card(port_in, Some(fz)));
    for tgt in [port_out, signal, bulk] {
        assert!(game.online_memory_use(tgt, Some(mem)).is_some());
    }
    assert_eq!(game.online_memory_use(stone, Some(mem)), None);
    let notes = [
        game.signal_port_notice("", 0, 0),
        game.port_notice(port_out, "", "", false),
        game.bulk_notice(1, "stone", 1_234, 65_536, true),
        game.port_speed_notice(true, PORT_CARD_SLOTS),
        game.port_list_notice(true, 4, false, &[]),
    ];
    assert!(notes.iter().all(|n| !n.is_empty()));
}

#[test]
fn vault_net_store_take_status_codec_and_far_coord_determinism() {
    let run = |base: BlockPos| {
        let (blocks, items, world, mut net, [_hub, line, term, rack]) = build_site(base);
        let stone = items.id("stone").unwrap().0;
        let disk = disk_for("vault_disk_1").unwrap();
        let raw = net.network_mut_for_test();
        raw.racks().insert(rack, 0, disk).unwrap();
        assert_eq!(raw.put(term, Medium::Item, stone, 120), Some(Ok(120)));
        assert_eq!(raw.take(term, Medium::Item, stone, 40, 40), Some(Ok(40)));
        assert_eq!(raw.take(term, Medium::Item, stone, 500, 500), Some(Ok(80)));
        assert!(matches!(
            raw.take(term, Medium::Item, stone, 1, 1),
            Some(Err(_))
        ));
        assert_eq!(raw.put(term, Medium::Item, stone, 80), Some(Ok(80)));
        assert_eq!(raw.stored().disk(rack, 0).unwrap().count(stone), 80);

        assert_eq!(net.offline_reason(term), None);
        let lines = net.status_lines(term, &items, &world, &blocks).unwrap();
        assert_eq!(decode_status(&encode_status(&lines)), Some(lines.clone()));
        assert_eq!(decode_status(b"BAD!hello"), None);
        assert_eq!(decode_status(&[b'M', b'W', b'V', b'S', 0xff]), None);

        // 扳手切断朝向终端的连接面后终端离线，断面编解码往返一致且拒收损坏载荷。
        let raw = net.network_mut_for_test();
        assert!(raw.toggle_cut(line, Face::PosY).is_some());
        let cuts = raw.save_cuts();
        assert_eq!(raw.put(term, Medium::Item, stone, 1), None);
        assert!(raw.load_cuts(&cuts).is_ok());
        assert_eq!(raw.save_cuts(), cuts);
        assert!(raw.load_cuts(&[0xff, 0x00]).is_err());
        assert!(raw.toggle_cut(line, Face::PosY).is_some());
        assert_eq!(raw.put(term, Medium::Item, stone, 5), Some(Ok(5)));
        (
            lines,
            cuts,
            raw.stored().disk(rack, 0).unwrap().count(stone),
        )
    };
    let (near, deep) = (run(FAR), run(DEEP));
    assert_eq!(near.0, deep.0);
    assert_eq!((near.2, deep.2), (85, 85));
    assert!(!near.1.is_empty() && !deep.1.is_empty());
}

#[test]
fn vault_op_wire_codec_roundtrips_and_rejects_malformed_payloads() {
    let item = || "stone".to_owned();
    let order = |qty| VaultOp::OrderStart { item: item(), qty };
    let take = |qty| VaultOp::Take { item: item(), qty };
    let put = |slot, qty| VaultOp::Put {
        slot,
        item: item(),
        qty,
    };
    let keep = |target| VaultOp::Keep {
        item: item(),
        target,
    };
    for op in [
        order(12),
        VaultOp::OrderCancel { id: 42 },
        take(64),
        put(3, 16),
        keep(100),
    ] {
        let mut enc = op.encode();
        assert_eq!(VaultOp::decode(&enc).unwrap(), op);
        assert!(VaultOp::decode(&enc[..enc.len() - 1]).is_err());
        enc.push(0xaa);
        assert!(VaultOp::decode(&enc).is_err());
    }
    assert!(VaultOp::decode(&[]).is_err());
    assert!(VaultOp::decode(&999u32.to_le_bytes()).is_err());
    for bad in [order(0), order(MAX_ORDER_QTY + 1), take(MAX_MOVE_QTY + 1)] {
        assert!(VaultOp::decode(&bad.encode()).is_err());
    }
}
