//! 野战装备、范围建造与护甲套装在 `mw-mod-gear` 模组层的联动集成测试。
//! 覆盖：范围模式切换与联网取料、护甲套装与动力服联动及耐久/消耗边界、
//! 完整存档往返与损坏/截断/非法载荷拒收、64 位 `Coord` 远坐标确定性。

mod support;

use mw_mod_gear::host::{AreaOp, AreaReport, AreaRun, MachineSettings, RouteShape};
use mw_mod_gear::{GearModule, GearSnapshot, GearSystem, GEAR_ID};
use mw_runtime::{Coord, ModuleSet, RawCmd, System, WorldConfig};
use support::MemArea;

const FAR: Coord = 5_000_000_000;
const NEG_FAR: Coord = -5_000_000_000;

fn raw_cmd(op: u64, rev: u64, text: &str) -> RawCmd {
    RawCmd {
        target: GEAR_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    }
}

fn run(sys: &mut GearSystem, t: u64, text: &str) -> Vec<u8> {
    sys.command(t, text.as_bytes())
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn run_lines(sys: &mut GearSystem, t: u64, script: &str) {
    for line in script.lines().map(str::trim).filter(|s| !s.is_empty()) {
        run(sys, t, line);
    }
}

fn req(id: u32, op: AreaOp, corners: [[Coord; 3]; 2], block: u32, budget_ms: u64) -> AreaRun {
    AreaRun {
        id,
        op,
        corners: Some(corners),
        block,
        budget_ms,
    }
}

fn equip_set(sys: &mut GearSystem, t: u64, base: u32, plate: &str) {
    for (off, slot, n) in [
        (0, "head", 2),
        (1, "chest", 4),
        (2, "legs", 3),
        (3, "feet", 2),
    ] {
        let id = base + off;
        run(
            sys,
            t,
            &format!("armor_assemble {id} {slot} {plate} wire_mesh plain {n}"),
        );
        run(sys, t, &format!("armor_equip {id}"));
    }
}

#[test]
fn area_mode_switching_preserves_clipboard_and_uses_net_stock() {
    let mut sys = GearSystem::empty();
    run_lines(
        &mut sys,
        0,
        "area_build 1 l1\narea_build 2 l2\narea_upgrade 2 rate\narea_upgrade 2 saving\narea_link 2 1",
    );
    let mut host = MemArea::with(4, 50_000);
    host.net.insert(7, 20);
    let src = [[0, 0, 0], [1, 1, 0]];
    let filled = sys
        .area_run(&req(2, AreaOp::Fill, src, 7, 1000), &mut host)
        .unwrap();
    assert_eq!((filled.done, filled.changed, host.bag[&7]), (4, 4, 0));
    sys.area_run(&req(2, AreaOp::Copy, src, 0, 1000), &mut host)
        .unwrap();
    assert_eq!(sys.snapshot().later.area.clip_dims, Some([2, 2, 1]));

    // 整片移动暂存并还原剪贴板，原 clip_dims 保持不变。
    host.blocks.extend([([10, 0, 0], 7), ([11, 0, 0], 7)]);
    let mv = sys
        .area_move(
            2,
            Some([[10, 0, 0], [11, 0, 0]]),
            [5, 0, 0],
            1000,
            &mut host,
        )
        .unwrap();
    assert_eq!(
        (mv.done, mv.changed, sys.snapshot().later.area.clip_dims),
        (4, 4, Some([2, 2, 1]))
    );

    // 背包耗尽后切铺线模式：联网取料支撑 4 格折线；未装接口的一型不会动用联网库存。
    let rt = sys
        .area_route(2, &[[0, 5, 0], [2, 5, 0], [2, 6, 0]], 7, &mut host)
        .unwrap();
    let shapes: Vec<_> = rt.placed.iter().map(|c| c.shape).collect();
    assert_eq!(
        shapes,
        [
            RouteShape::End,
            RouteShape::Straight,
            RouteShape::Corner,
            RouteShape::End
        ]
    );
    assert_eq!((rt.stopped_at, host.net[&7]), (None, 16));
    let r1 = sys
        .area_run(
            &req(1, AreaOp::Fill, [[0, 9, 0], [1, 9, 0]], 7, 1000),
            &mut host,
        )
        .unwrap();
    assert_eq!((r1.changed, host.net[&7]), (0, 16));
}

#[test]
fn armor_set_and_suit_synergy_through_world_commands() {
    let mut set = ModuleSet::new();
    set.add(GearModule);
    let mut w = set
        .build(WorldConfig {
            seed: 6379,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    let script = concat!(
        "armor_assemble 1 head steel wire_mesh plain 2\n",
        "armor_assemble 2 chest steel wire_mesh plain 4\n",
        "armor_assemble 3 legs steel wire_mesh plain 3\n",
        "armor_assemble 4 feet steel wire_mesh plain 2\n",
        "armor_equip 1\narmor_equip 2\narmor_equip 3\narmor_equip 4\n",
        "armor_mod 1 breath\narmor_mod 2 featherfall\narmor_mod 3 fireproof\narmor_mod 4 step\n",
        "suit_fit base:suit_battery_t2\nsuit_fit base:suit_drill_t2\n",
        "suit_fit base:suit_thruster_t3\nsuit_fit base:suit_shield_chest_t4\n",
        "suit_power battery 10000\nsuit_charge 10\nsuit_power shield_chest 1001\nsuit_relay 1",
    );
    let mut rev = 0;
    for (i, text) in script.lines().enumerate() {
        rev = w
            .submit(raw_cmd((i + 1) as u64, rev, text))
            .unwrap()
            .revision;
    }
    // 整套加成：5 点磨损 ceil(5 * 0.8) = 4，6 点 ceil(6 * 0.8) = 5。
    let r5 = w.submit(raw_cmd(100, rev, "armor_wear 1 5")).unwrap();
    assert_eq!(u32::from_le_bytes(r5.output.try_into().unwrap()), 4);
    let r6 = w
        .submit(raw_cmd(101, r5.revision, "armor_wear 1 6"))
        .unwrap();
    assert_eq!(u32::from_le_bytes(r6.output.try_into().unwrap()), 5);

    // 护盾 1001 电量只够挡 5 点（每点 200），余 1 点；重复 op+载荷幂等，改载荷拒收。
    let sh = w
        .submit(raw_cmd(102, r6.revision, "suit_shield 7"))
        .unwrap();
    assert_eq!(sh.output, [5, 0, 0, 0, 2, 0, 0, 0]);
    assert_eq!(
        w.submit(raw_cmd(102, r6.revision, "suit_shield 7"))
            .unwrap(),
        sh
    );
    assert!(w
        .submit(raw_cmd(102, r6.revision, "suit_shield 8"))
        .is_err());

    let before = w.snapshot::<GearSnapshot>().unwrap().1.clone();
    let bads = "armor_scrap 1\narmor_equip 99\nsuit_switch unknown 1\nsuit_dig precise 1";
    for (i, bad) in bads.lines().enumerate() {
        assert!(
            w.submit(raw_cmd(103 + i as u64, sh.revision, bad)).is_err(),
            "{bad}"
        );
    }
    let after = w.snapshot::<GearSnapshot>().unwrap().1;
    assert_eq!(after, &before);
    assert!(after.later.armor.set_bonus);
    assert_eq!(after.later.armor.pieces[0].wear, 9);
    let chest = after
        .later
        .suit
        .parts
        .iter()
        .find(|p| p.slot == "shield_chest")
        .unwrap();
    assert_eq!(chest.charge, 1);
}

#[test]
fn combined_codec_roundtrip_and_invalid_payload_rejection() {
    let mut sys = GearSystem::empty();
    run_lines(
        &mut sys,
        0,
        "tool_craft 1 pickaxe steel wood wood\ntool_mod 1 reinforce 2\ntool_use 1 12\nkit_use 1 3",
    );
    run_lines(
        &mut sys,
        500,
        concat!(
            "tool_craft 3 sword nickel_steel wood wood\ndummy_hit 1 3 6\n",
            "bag_add 1 reinforced\nbag_filter 1 ingot\n",
            "bag_absorb 1 ingot 16 64\nlamp_add 1 2 1 2 3 south\ndarkness_set dim\n",
            "later_craft 2 mattock iron wood wood\nlater_use 2 15\n",
            "melee_equip spear\nchest_put base:pattern_mattock",
        ),
    );
    equip_set(&mut sys, 500, 10, "titanium");
    run(&mut sys, 500, "armor_mod 12 fireproof");
    run_lines(
        &mut sys,
        1_000,
        concat!(
            "armor_wear 11 25\narmor_lava\n",
            "suit_fit base:suit_battery_t2\nsuit_fit base:suit_drill_t2\n",
            "suit_fit base:suit_thruster_t3\nsuit_fit base:suit_shield_chest_t4\n",
            "suit_power battery 25000\nsuit_charge 5\nsuit_vials 2\n",
            "suit_medkit 500\nsuit_relay 1\nsuit_hover 1\n",
            "area_build 1 l2\narea_upgrade 1 rate\narea_link 1 1\n",
            "area_stake 1 2 3\narea_measure 0 0 0 2 3 4",
        ),
    );
    let mut host = MemArea::with(16, 10_000);
    let mcfg = MachineSettings {
        faces: [1, 0, 2, 0, 3, 0],
        tier: 2,
        filter: vec!["ore".into()],
    };
    host.machines.insert([4, 4, 4], (mcfg, 1));
    sys.area_config_copy([4, 4, 4], &host).unwrap();
    let pair = [[0, 0, 0], [1, 0, 0]];
    sys.area_run(&req(1, AreaOp::Fill, pair, 7, 1000), &mut host)
        .unwrap();
    sys.area_run(&req(1, AreaOp::Copy, pair, 0, 1000), &mut host)
        .unwrap();

    let saved = sys.save();
    let ver = sys.version();
    let restored = sys.restore(ver, &saved).unwrap();
    assert_eq!(restored.snapshot(), sys.snapshot());
    assert_eq!(restored.save(), saved);

    assert!(sys.restore(ver + 1, &saved).is_err());
    assert!(sys.restore(0, &saved).is_err());
    assert!(sys.restore(ver, &[]).is_err());
    for cut in [1, saved.len() / 4, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(ver, &saved[..cut]).is_err(), "cut={cut}");
    }
    let mut trailing = saved.clone();
    trailing.push(0xA5);
    assert!(sys.restore(ver, &trailing).is_err());
    let mut corrupt = saved.clone();
    let tail = corrupt.len() - 1;
    corrupt[tail] ^= 0xFF;
    if let Ok(other) = sys.restore(ver, &corrupt) {
        assert_ne!(other.save(), saved);
    }
}

#[test]
fn far_coord_64bit_area_operations_are_deterministic() {
    let run_once = |o: [Coord; 3]| -> (AreaReport, Vec<[Coord; 3]>, String) {
        let mut sys = GearSystem::empty();
        run(&mut sys, 0, "area_build 1 l1");
        let (x, y, z) = (o[0], o[1], o[2]);
        let cmd = format!("area_measure {x} {y} {z} {} {} {}", x + 2, y + 1, z + 3);
        let measured = String::from_utf8(run(&mut sys, 0, &cmd)).unwrap();
        let mut host = MemArea::with(50, 10_000);
        let c = [o, [x + 1, y + 1, z]];
        let fill = sys
            .area_run(&req(1, AreaOp::Fill, c, 7, 1000), &mut host)
            .unwrap();
        let mv = sys
            .area_move(1, Some(c), [10, -5, 2], 1000, &mut host)
            .unwrap();
        assert_eq!((mv.done, mv.changed), (8, 8));
        assert_eq!(sys.area_undo(&mut host), Ok(4));
        assert_eq!(sys.area_undo(&mut host), Ok(4));
        (fill, host.blocks.keys().copied().collect(), measured)
    };
    for origin in [[FAR, -FAR, FAR + 7], [NEG_FAR, FAR, NEG_FAR - 9]] {
        let (a, b) = (run_once(origin), run_once(origin));
        assert_eq!(a, b);
        assert_eq!((a.0.done, a.0.changed, a.0.energy_used), (4, 4, 40));
        assert_eq!(a.1.len(), 4);
        assert_eq!(a.2, "dist=[2, 1, 3];size=[3, 2, 4];vol=24");
    }
}
