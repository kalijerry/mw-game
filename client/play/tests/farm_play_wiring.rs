//! `mw-play` 农耕接线测试：目录/来源表、远坐标 64 位 `Coord` 联机农活、准星 `FarmCard` 解码与畸形拒收、
//! `FarmSystem` 种植/成长/杂交/收获/取货、拒收与游戏时间步长无关确定性。
#![cfg(feature = "farm")]

use mw_items::{source::Way, ItemStack, PlayerInv};
use mw_mod_farm::host::{self as fh, FarmCard, PlotState, FIELD_CROPS};
use mw_mod_farm::{FarmModule, FarmSystem, Pos, FARM_ID};
use mw_play::{default_items, source_book, Mode, PackConfig, RemoteCmd, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_runtime::System;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{
    coord, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, LocalPos, Registry, AIR,
};
use std::sync::Arc;

const SEED: u64 = 20_261_230;
const FAR_X: Coord = coord(1_000_000_000);
const FAR_Z: Coord = coord(-1_000_000_000);
const BASE_Y: Coord = coord(16);
const STAGE_MS: u64 = 60_000;
const MATURE_MS: u64 = STAGE_MS * 4;
const FAR_A: [Coord; 3] = [1_000_000_000_000, 64, -900_000_000_000];
const FAR_B: [Coord; 3] = [-1_000_000_000_000, 64, 900_000_000_000];
const FAR_EDGE: [Coord; 3] = [Coord::MAX, -3, Coord::MIN];

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("test must install remote chunks")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn open_far() -> VoxelGame {
    let mut cfg = StreamConfig::default();
    (cfg.threads, cfg.radius_h, cfg.radius_v) = (1, 1, 1);
    let src = Arc::new(Pending);
    let pcfg = PackConfig::default();
    let mut g = VoxelGame::open_remote(&Models::default(), src, glam::Vec3::ZERO, cfg, pcfg)
        .expect("open_remote");
    let sx = (FAR_X + 2) as f64 + 0.5;
    let sz = (FAR_Z + 4) as f64 + 0.5;
    g.apply_remote_spawn([sx, BASE_Y as f64, sz]);
    let stone = g.registry().lookup("base:stone").unwrap();
    let o = BlockPos::new(FAR_X, BASE_Y, FAR_Z).chunk();
    for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        let mut floor = Chunk::default();
        for i in 0..256u16 {
            floor.set(LocalPos::new((i % 16) as u8, 15, (i / 16) as u8), stone);
        }
        g.apply_remote_chunk(ChunkPos::new(o.x + dx, 0, o.z + dz), floor);
        g.apply_remote_chunk(ChunkPos::new(o.x + dx, 1, o.z + dz), Chunk::default());
    }
    let _ = g.frame(&FrameInput::default(), 0.05);
    assert!(g.remote_ready());
    g
}

fn aim(g: &mut VoxelGame, p: BlockPos) {
    let c = glam::DVec3::new(p.x as f64 + 0.5, p.y as f64 + 0.9, p.z as f64 + 0.5);
    let to = (c - g.player().camera().eye).as_vec3();
    g.player_mut().look.yaw = to.x.atan2(-to.z);
    g.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
}

fn pos_s([x, y, z]: [Coord; 3]) -> String {
    format!("{x},{y},{z}")
}

fn cmd(f: &mut FarmSystem, t: u64, s: &str) -> Result<Vec<u8>, String> {
    f.command(t, s.as_bytes())
}

fn new_farm() -> FarmSystem {
    FarmModule::system(SEED).unwrap()
}

#[test]
fn farm_catalog_blocks_and_sources_are_wired() {
    let (items, recipes) = default_items().unwrap();
    let book = source_book(&items, &recipes);
    let mut blocks = Registry::new();
    fh::register_blocks(&mut blocks).unwrap();
    let keys = [
        fh::WOODEN_HOE,
        fh::WATERING_CAN,
        fh::COMPOST,
        fh::SOIL_PROBE,
        fh::CROP_STICK,
    ];
    for k in keys {
        assert!(items.id(k).is_some(), "{k}");
    }
    let blks = [fh::FARMLAND_BLOCK, fh::CROP_STICK_BLOCK];
    for b in blks {
        assert!(blocks.lookup(b).is_some(), "{b}");
    }
    for c in &FIELD_CROPS {
        assert!(items.id(c.seed).is_some() && items.id(c.produce).is_some());
        assert!(c.blocks.iter().all(|n| blocks.lookup(n).is_some()));
        let ok = |s: &mw_items::source::Source| {
            s.way == Way::Farm && s.needs.iter().any(|n| n == c.seed)
        };
        assert!(book.of(c.produce).iter().any(ok));
    }
}

#[test]
fn remote_hoe_seed_sweep_and_blocked_plant_wiring_at_far_coord() {
    let mut g = open_far();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let blk = |n| g.registry().lookup(n).unwrap();
    let dirt = blk("base:dirt");
    let stone = blk("base:stone");
    let farm = blk(fh::FARMLAND_BLOCK);
    let comp = blk("base:composter");
    let mname = FIELD_CROPS[0].blocks[FIELD_CROPS[0].blocks.len() - 1];
    let mature = blk(mname);
    let t = BlockPos::new(FAR_X + 2, BASE_Y - 1, FAR_Z + 2);
    let at = [t.x, t.y, t.z];
    for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        assert!(g.set_block(t.offset([dx, 0, dz]), dirt).is_some());
        assert!(g.set_block(t.offset([dx, 1, dz]), AIR).is_some());
    }
    let btn = FrameInput {
        use_pressed: true,
        ..Default::default()
    };
    let mut sneak = btn;
    sneak.movement.sneak = true;
    aim(&mut g, t);
    let hoe = items.id(fh::WOODEN_HOE).unwrap();
    let seed = items.id(fh::SEED_WHEAT).unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    s.inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
    let _ = g.frame_with(&btn, 0.05, &mut s);
    assert_eq!(g.remote_use_cmds(), [RemoteCmd::ToolUse { pos: at }]);
    let _ = g.frame_with(&sneak, 0.05, &mut s);
    let (mut n_use, mut n_swp) = (0usize, 0usize);
    for c in g.remote_use_cmds() {
        match c {
            RemoteCmd::ToolUse { pos } if pos == at => n_use += 1,
            RemoteCmd::FarmSweep { .. } => n_swp += 1,
            _ => {}
        }
    }
    assert_eq!((n_use, n_swp), (1, 8));
    assert!(g.set_block(t, farm).is_some());
    s.inv.inv.set(0, Some(ItemStack::new(seed, 1)));
    let _ = g.frame_with(&btn, 0.05, &mut s);
    assert_eq!(g.remote_use_cmds(), [RemoteCmd::ToolUse { pos: at }]);
    assert!(g.set_block(t.offset([0, 1, 0]), stone).is_some());
    let _ = g.frame_with(&btn, 0.05, &mut s);
    let cmds = g.remote_use_cmds();
    assert!(!cmds.contains(&RemoteCmd::ToolUse { pos: at }));
    assert!(g.set_block(t.offset([0, 1, 0]), AIR).is_some());
    assert!(g.set_block(t, mature).is_some());
    s.inv.inv.set(0, None);
    let _ = g.frame_with(&btn, 0.05, &mut s);
    assert_eq!(g.remote_use_cmds(), [RemoteCmd::ToolUse { pos: at }]);
    assert!(g.set_block(t, comp).is_some());
    s.inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
    let _ = g.frame_with(&btn, 0.05, &mut s);
    assert_eq!(g.remote_use_cmds(), [RemoteCmd::FarmSweep { pos: at }]);
}

#[cfg(feature = "factory")]
#[test]
fn remote_farm_card_query_decode_and_bad_payload_rejection() {
    let mut g = open_far();
    let t = BlockPos::new(FAR_X + 2, BASE_Y - 1, FAR_Z + 2);
    let farm = g.registry().lookup(fh::FARMLAND_BLOCK).unwrap();
    assert!(g.set_block(t, farm).is_some());
    aim(&mut g, t);
    let out = g.frame(&FrameInput::default(), 0.05);
    let base = g.look_info(out.target, true).unwrap().lines.len();
    assert_eq!(g.take_looked_machine(), Some(t));
    assert_eq!(g.take_looked_machine(), None);
    let cell = mw_mod_farm::CellView {
        nutrient: 720,
        state: Some(PlotState::Mature),
        stage: 4,
    };
    let card = FarmCard {
        cell,
        crop: Some(&FIELD_CROPS[0]),
        traits: None,
    };
    let enc = card.encode();
    assert!(FarmCard::is_farm_card(&enc) && FarmCard::decode(&enc).is_some());
    g.install_looked_machine(t, Some(&enc));
    assert!(g.look_info(out.target, true).unwrap().lines.len() > base);
    let bad_len: &[u8] = b"MWFC\x01\x02";
    let bad_st: &[u8] = b"MWFC\x00\x00\x00\x00\x00\x63\x00\x00\x00\x00\x00\x00";
    let bad_utf: &[u8] = b"MWFC\x00\x00\x00\x00\x00\x07\x00\x00\x00\x00\x00\x00\xff\xfe";
    for bad in [bad_len, bad_st, bad_utf] {
        assert!(FarmCard::decode(bad).is_none());
        g.install_looked_machine(t, Some(bad));
        assert_eq!(g.look_info(out.target, true).unwrap().lines.len(), base);
    }
}

#[test]
fn farm_system_lifecycle_rejections_and_step_determinism() {
    let (mut f, a, b, edge) = (new_farm(), pos_s(FAR_A), pos_s(FAR_B), pos_s(FAR_EDGE));
    assert_eq!(f.name(), FARM_ID);
    assert!(f.command(0, &[0xFF, 0xFE]).is_err());
    let bads = [
        "unknown_op",
        "till 1,2",
        "till bad",
        "weather 5 1 on",
        "weather 2 3 on",
        "weather 2 1 maybe",
        "controller 5",
        "take base:produce_wheat 1",
    ];
    for bad in bads {
        assert!(cmd(&mut f, 0, bad).is_err(), "{bad}");
    }
    let plant_a = format!("plant {a} base:crop_wheat");
    assert!(cmd(&mut f, 0, &format!("untill {a}")).is_err());
    cmd(&mut f, 0, "weather 2 1 on").unwrap();
    cmd(&mut f, 0, &format!("till {a}")).unwrap();
    assert!(cmd(&mut f, 0, &format!("till {a}")).is_err());
    assert!(cmd(&mut f, 0, &format!("{plant_a} 99 1 1")).is_err());
    assert!(cmd(&mut f, 0, &format!("plant {a} base:crop_unknown")).is_err());
    cmd(&mut f, 100, &plant_a).unwrap();
    assert!(cmd(&mut f, 100 + STAGE_MS, &format!("harvest {a}")).is_err());
    assert!(cmd(&mut f, 100, &format!("cross {a}")).is_err());
    assert!(cmd(&mut f, 99, "weather 2 1 on").is_err());

    let saved = f.save();
    assert!(f.restore(99, &saved).is_err());
    assert!(f.restore(f.version(), &[]).is_err());
    assert!(f.restore(f.version(), &saved[..saved.len() - 1]).is_err());
    let mut r = new_farm().restore(f.version(), &saved).unwrap();
    assert_eq!(r.snapshot(), f.snapshot());
    let done = 100 + MATURE_MS;
    cmd(&mut r, done, "weather 2 1 on").unwrap();
    cmd(&mut r, done, &format!("harvest {a}")).unwrap();
    let n = *r.snapshot().outputs.get("base:produce_wheat").unwrap();
    assert!(n >= 1);
    cmd(&mut r, done, &format!("take base:produce_wheat {n}")).unwrap();
    assert!(!r.snapshot().outputs.contains_key("base:produce_wheat"));

    let (mut whole, mut split) = (new_farm(), new_farm());
    for s in [&mut whole, &mut split] {
        cmd(s, 0, "weather 2 1 on").unwrap();
        for p in [&a, &b, &edge] {
            cmd(s, 0, &format!("till {p}")).unwrap();
            cmd(s, 0, &format!("plant {p} base:crop_wheat")).unwrap();
        }
    }
    cmd(&mut whole, MATURE_MS, "weather 2 1 on").unwrap();
    for step in 1..=24u64 {
        cmd(&mut split, MATURE_MS * step / 24, "weather 2 1 on").unwrap();
    }
    assert_eq!(whole.snapshot(), split.snapshot());
    let p = |[x, y, z]: [Coord; 3]| Pos::new(x, y, z);
    assert!(p(FAR_A) != p(FAR_B) && p(FAR_A) != p(FAR_EDGE));
}
