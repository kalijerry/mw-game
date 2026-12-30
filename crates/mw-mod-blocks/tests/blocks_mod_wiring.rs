//! 模组层联动集成测试：覆盖右键裁决、盒子与清单一致性、谜题站点编解码拒收、步长无关性与远坐标隔离。

use mw_items::tools_puzzle_vaults_later::sudoku;
use mw_items::tools_utility_blocks_later::Lift;
use mw_mod_blocks::puzzles::site::{Play, Puzzle, ATTEMPTS, LOCKOUT_MS, PADS};
use mw_mod_blocks::puzzles::{state_base, BOARD, LAMP, LAMP_LIT, SOURCE, WIRES};
use mw_mod_blocks::utility::{lift_to, pad_under, soak, BOUNCE_PAD, LIFT_PAD, SPONGE};
use mw_mod_blocks::{
    door_boxes, interact, interactive, is_small, notice, open_blocks, passable, refusal,
    InteractCtx, Kind, UseCtx, MANIFEST, OPENABLES, SHAPED,
};
use mw_runtime::sites::Site;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;

fn circuit_map(a: BlockPos) -> BTreeMap<BlockPos, String> {
    [
        (0, 0, BOARD),
        (1, 0, "vault_board_border"),
        (1, 1, SOURCE),
        (2, 1, WIRES[0]),
        (3, 1, LAMP),
    ]
    .into_iter()
    .map(|(dx, dz, k)| (BlockPos::new(a.x + dx, a.y, a.z + dz), format!("base:{k}")))
    .collect()
}

fn locked_sudoku() -> Puzzle {
    let mut p = Puzzle::place(&["sudoku"]).unwrap();
    p.edit("start", &["13"]).unwrap();
    for _ in 0..ATTEMPTS {
        p.edit("submit", &[]).unwrap();
    }
    assert_eq!((p.attempts(), p.locked_ms()), (0, LOCKOUT_MS));
    p
}

fn ctx(signal: bool, inside: usize, has_pickaxe: bool) -> InteractCtx {
    let open = UseCtx {
        has_key: false,
        signal,
        inside,
    };
    InteractCtx { open, has_pickaxe }
}

#[test]
fn manifest_and_static_tables_are_consistent() {
    assert_eq!(MANIFEST.id, "blocks");
    assert_eq!(MANIFEST.namespaces, &["blocks"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert!(MANIFEST.domains.is_empty());
    assert_eq!(open_blocks().len(), OPENABLES.len());
    let keys: BTreeSet<&str> = SHAPED.iter().map(|s| s.key).collect();
    assert_eq!(keys.len(), SHAPED.len());
    assert!(is_small("button") && is_small("base:carpet_white"));
    assert!(!is_small("base:stone") && !is_small("other:button"));
    let lit = format!("base:{LAMP_LIT}");
    assert_eq!(state_base(&lit), Some(format!("base:{LAMP}")));
    for w in WIRES {
        let base = format!("base:{w}");
        for r in 1..=3 {
            assert_eq!(state_base(&format!("{base}_r{r}")), Some(base.clone()));
        }
        assert_eq!(state_base(&format!("{base}_r0")), None);
        assert_eq!(state_base(&format!("{base}_r4")), None);
    }
    assert_eq!(state_base("base:stone"), None);
    for e in OPENABLES {
        let (c, o) = (format!("base:{}", e.key), format!("base:{}_open", e.key));
        if e.kind == Kind::Curtain {
            assert_eq!((door_boxes(&c), door_boxes(&o)), (None, None));
        } else {
            let (bc, bo) = (door_boxes(&c).unwrap(), door_boxes(&o).unwrap());
            assert!(!bc.is_empty() && !bo.is_empty() && bc != bo, "{}", e.key);
        }
    }
    assert_eq!(door_boxes("base:stone"), None);
    assert_eq!(door_boxes("other:door_wood"), None);
}

#[test]
fn interact_notice_and_refusal_cover_all_branches() {
    let at = BlockPos::new(0, 0, 0);
    let (bare, pick) = (ctx(false, 0, false), ctx(false, 0, true));
    let (sig, busy) = (ctx(true, 0, false), ctx(false, 1, false));
    for k in ["door_steel", "hatch_steel", "fence_gate_steel", "door_bars"] {
        let (name, want) = (format!("base:{k}"), vec![(at, format!("base:{k}_open"))]);
        let f = |_: BlockPos| Some(name.clone());
        assert_eq!(interact(&f, at, bare), None);
        assert_eq!(refusal(&name, bare), Some("需要信号或钥匙才能打开"));
        assert_eq!(interact(&f, at, sig), Some(want));
    }
    let curtain = |_: BlockPos| Some("base:curtain".to_owned());
    let open_c = vec![(at, "base:curtain_open".to_owned())];
    assert_eq!(interact(&curtain, at, busy), Some(open_c));
    let sliding = |_: BlockPos| Some("base:door_sliding_open".to_owned());
    assert_eq!(interact(&sliding, at, busy), None);
    let cracked = |_: BlockPos| Some("base:vault_wall_cracked".to_owned());
    let air = vec![(at, "base:air".to_owned())];
    assert_eq!(interact(&cracked, at, bare), None);
    assert_eq!(notice(&cracked, at, false), None);
    assert_eq!(interact(&cracked, at, pick), Some(air));
    assert_eq!(notice(&cracked, at, true), Some("裂纹表面被凿开了"));

    let wet_pos = BlockPos::new(1, 0, 0);
    let dry = |p: BlockPos| Some(format!("base:{}", if p == at { SPONGE } else { "air" }));
    let wet = |p: BlockPos| {
        let s = match p {
            p if p == at => SPONGE,
            p if p == wet_pos => "water",
            _ => "air",
        };
        Some(format!("base:{s}"))
    };
    let cleared = vec![(wet_pos, "base:air".to_owned())];
    assert_eq!(interact(&dry, at, bare), None);
    assert_eq!(interact(&wet, at, bare), Some(cleared));

    let map = circuit_map(at);
    let (wire_at, read) = (BlockPos::new(2, 0, 1), |p: BlockPos| map.get(&p).cloned());
    assert_eq!(
        notice(&read, wire_at, false),
        Some("全部灯都亮了，电路接通")
    );
    let ws = interact(&read, wire_at, bare).unwrap();
    assert!(ws.contains(&(wire_at, format!("base:{}_r1", WIRES[0]))));
    assert!(ws.contains(&(BlockPos::new(3, 0, 1), format!("base:{LAMP_LIT}"))));
    assert!(ws.contains(&(BlockPos::new(1, 0, 0), "base:vault_pedestal".into())));

    let foreign = |_: BlockPos| Some("other:door_wood".to_owned());
    assert!(!interactive("other:door_wood") && !passable("other:door_wood_open"));
    assert_eq!(interact(&foreign, at, bare), None);
    assert_eq!(notice(&foreign, at, true), None);
}

#[test]
fn puzzle_site_codec_roundtrips_and_rejects_corrupted_payloads() {
    for kind in ["sudoku", "sequence", "sweep"] {
        let p = Puzzle::place(&[kind]).unwrap();
        assert_eq!(Puzzle::decode(&p.encode()).unwrap(), p);
    }
    let mut seq = Puzzle::place(&["sequence"]).unwrap();
    seq.edit("start", &["9"]).unwrap();
    assert!(seq.sequence().unwrap().2.is_some());
    seq.edit("pad", &["0"]).unwrap();
    assert_eq!(Puzzle::decode(&seq.encode()).unwrap(), seq);

    let idle = Puzzle::place(&["sudoku"]).unwrap().encode();
    let h = idle.len() - 1;
    let mut_at = |pos: usize, bytes: &[u8]| {
        let mut buf = idle.clone();
        buf[pos..pos + bytes.len()].copy_from_slice(bytes);
        buf
    };
    let mut bad = vec![vec![], idle[..1].to_vec(), idle[..h].to_vec()];
    bad.push([idle.as_slice(), &[0]].concat());
    let lock_hi = (LOCKOUT_MS + 1).to_le_bytes();
    let rew_hi = 9u32.to_le_bytes();
    for (p, b) in [
        (0, &[3u8][..]),
        (9, &[ATTEMPTS + 1][..]),
        (10, &lock_hi[..]),
        (18, &[2][..]),
        (19, &[2][..]),
        (20, &rew_hi[..]),
        (h, &[2][..]),
        (h, &[4][..]),
    ] {
        bad.push(mut_at(p, b));
    }

    let mut sud = Puzzle::place(&["sudoku"]).unwrap();
    sud.edit("start", &["3"]).unwrap();
    let mut sb = sud.encode();
    bad.push(sb[..sb.len() - 1].to_vec());
    sb[h + 1] = 10;
    bad.push(sb);

    let mut qb = seq.encode();
    qb[h + 1] = 2;
    bad.push(qb);
    bad.push([seq.encode().as_slice(), &[PADS as u8]].concat());
    let mut over = Puzzle::place(&["sequence"]).unwrap().encode();
    over[h] = 2;
    over.extend(std::iter::repeat_n(0u8, 32));
    bad.push(over);

    let mut sw = Puzzle::place(&["sweep"]).unwrap();
    sw.edit("start", &["4"]).unwrap();
    let wb = sw.encode();
    bad.push(wb[..wb.len() - 1].to_vec());
    bad.push([wb.as_slice(), &[0]].concat());

    for (i, payload) in bad.iter().enumerate() {
        assert!(Puzzle::decode(payload).is_err(), "损坏载荷 #{i} 应被拒收");
    }
}

#[test]
fn puzzle_site_advance_is_step_size_independent_and_updates_delay() {
    let (mut single, mut fixed, mut uneven) = (locked_sudoku(), locked_sudoku(), locked_sudoku());
    assert_eq!(single.delay_ms(0), NonZeroU64::new(1000));
    single.advance(0, LOCKOUT_MS, 0);
    let mut t = 0;
    while t < LOCKOUT_MS {
        let next = (t + 1000).min(LOCKOUT_MS);
        assert!(fixed.advance(t, next, 0));
        t = next;
    }
    let mut u = 0;
    for step in [1_u64, 999, 50_000, 123_456, 125_544] {
        assert!(uneven.advance(u, u + step, 0));
        u += step;
    }
    assert_eq!((u, single.clone()), (LOCKOUT_MS, fixed));
    assert_eq!(single, uneven);
    assert_eq!(single.encode(), uneven.encode());
    assert_eq!(single.delay_ms(LOCKOUT_MS), None);
    assert!(!single.advance(LOCKOUT_MS, LOCKOUT_MS + 500, 0));
    let mut near = locked_sudoku();
    near.advance(0, LOCKOUT_MS - 321, 0);
    assert_eq!(near.delay_ms(0), NonZeroU64::new(321));
}

#[test]
fn puzzle_site_commands_enforce_kind_and_pad_bounds() {
    let mut sud = Puzzle::place(&["sudoku"]).unwrap();
    sud.edit("start", &["5"]).unwrap();
    assert!(sud.edit("show", &[]).is_err() && sud.edit("pad", &["0"]).is_err());
    assert!(sud.edit("unload", &["gold_ingot", "1"]).is_err());
    assert!(sud.edit("cell", &[&sudoku::CELLS.to_string()]).is_err());

    let mut seq = Puzzle::place(&["sequence"]).unwrap();
    seq.edit("start", &["5"]).unwrap();
    assert!(seq.edit("cell", &["0"]).is_err() && seq.edit("submit", &[]).is_err());
    assert!(seq.edit("pad", &[&PADS.to_string()]).is_err());
    seq.edit("pad", &["0"]).unwrap();
    seq.edit("show", &[]).unwrap();
    assert!(seq.sequence().unwrap().2.is_some());

    let mut sw = Puzzle::place(&["sweep"]).unwrap();
    sw.edit("start", &["5"]).unwrap();
    assert!(sw.edit("submit", &[]).is_err() && sw.edit("show", &[]).is_err());
    assert!(sw.edit("cell", &["25"]).is_err());
    assert!(matches!(sw.play(), Play::Sweep { .. }));
}

#[test]
fn far_sixty_four_bit_coords_isolate_circuits_sponge_and_lift() {
    let a = BlockPos::new(1_000_000_000_000, 0, -1_000_000_000_000);
    let b = BlockPos::new(-5_000_000_000_000, 64, 5_000_000_000_000);
    let (mut map, b_map) = (circuit_map(a), circuit_map(b));
    map.extend(b_map.clone());
    let wire_a = BlockPos::new(a.x + 2, a.y, a.z + 1);
    let ws = interact(&|p| map.get(&p).cloned(), wire_a, ctx(false, 0, false)).unwrap();
    for (p, n) in ws {
        assert!(p.x >= a.x, "远坐标电路写入不应影响另一块板");
        map.insert(p, n);
    }
    assert!(b_map.iter().all(|(p, n)| map.get(p) == Some(n)));

    let sp = BlockPos::new(9_000_000_000, -200, -9_000_000_000);
    let near = BlockPos::new(sp.x + 1, sp.y, sp.z);
    let read = |p: BlockPos| {
        let s = match p {
            p if p == sp => SPONGE,
            p if p == near || p == b => "water",
            _ => "air",
        };
        Some(format!("base:{s}"))
    };
    assert_eq!(soak(&read, sp), Some(vec![(near, "base:air".to_owned())]));

    let mut reg = Registry::new();
    for k in [LIFT_PAD, BOUNCE_PAD] {
        reg.register(BlockDef::solid(&format!("base:{k}"), 1))
            .unwrap();
    }
    let (cx, cz): (Coord, Coord) = (100_000_000, -100_000_000);
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
    let (x, z) = (cx * 16 + 3, cz * 16 + 5);
    let (low, high) = (BlockPos::new(x, 2, z), BlockPos::new(x, 12, z));
    let id = reg.lookup(&format!("base:{LIFT_PAD}")).unwrap();
    w.set_block_with(low, id, &reg);
    w.set_block_with(high, id, &reg);
    let feet = BlockPos::new(x, 3, z);
    assert_eq!(pad_under(&w, &reg, feet, LIFT_PAD), Some(low));
    assert_eq!(lift_to(&w, &reg, low, Lift::Up), Some(12));
    assert_eq!(lift_to(&w, &reg, high, Lift::Down), Some(2));
}
