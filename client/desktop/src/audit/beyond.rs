//! 超越时代的几台机器：引力压机连锚桩、跃迁门、统筹台、跨维度的打包器、重核热线、量子机和致密核。
//!
//! 照玩家的摆法接上五档电，右键喂料、开窗，压机要真的开始加压，跃迁门要真的开始验收。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::Key;
use mw_world::{coord, BlockPos, BlockRegistry};

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 超越时代的机器".into());
    a.mode(Mode::Survival)?;
    a.shot("30-beyond-before")?;
    let home = a.game.player().body.pos;
    let feet = [home.x, home.y, home.z].map(|v| v.floor() as i32);
    let at = |x: i32, y: i32, z: i32| {
        BlockPos::new(coord(feet[0] + x), coord(feet[1] + y), coord(feet[2] + z))
    };
    press(a, &at)?;
    gate(a, &at)?;
    works(a, &at)?;
    hot_line::scene(a, &at)?;
    quantum::scene(a, &at)?;
    dense::scene(a, &at)
}

mod dense;
mod hot_line;
mod quantum;

type At<'a> = &'a dyn Fn(i32, i32, i32) -> BlockPos;

fn put(a: &mut Audit, at: BlockPos, name: &str) -> Result<(), String> {
    let id = a.game.registry().lookup(&format!("base:{name}"));
    a.put(at, id.ok_or_else(|| format!("缺少方块 {name}"))?)
}

/// 以 `origin` 为准放一组方块。
fn at_offsets(a: &mut Audit, origin: BlockPos, all: &[([i32; 3], &str)]) -> Result<(), String> {
    all.iter()
        .try_for_each(|&(off, name)| put(a, origin.offset(off), name))
}

/// 走到 `stand` 的正中，面朝 `at`。
fn face(a: &mut Audit, stand: BlockPos, at: BlockPos) -> Result<(), String> {
    a.command(&format!("/tp {} {} {}", stand.x, stand.y, stand.z))?;
    a.wait_secs(0.5);
    a.aim(Vec3::new(at.x as f32, at.y as f32, at.z as f32) + 0.5);
    a.wait_secs(0.5);
    Ok(())
}

/// 用快捷栏第 `slot` 格右键一次。
fn click(a: &mut Audit, slot: usize) {
    a.frame(&FrameInput {
        slot_key: Some(slot),
        ..FrameInput::default()
    });
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.sync();
}

/// 空手右键开窗，截图后关掉。
fn window(a: &mut Audit, what: &str, shot: &str) -> Result<(), String> {
    a.frame(&FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    });
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.sync();
    a.sync();
    let open = a.vui.ui.ui.site_open();
    a.check(open, &format!("右键{what}打开窗口"));
    a.shot(shot)?;
    if open {
        a.press(Key::Escape);
    }
    Ok(())
}

/// 对着准星指的机器放进这些料。
fn feed(a: &mut Audit, goods: &[(&str, u32)]) -> Result<(), String> {
    for &(item, n) in goods {
        a.clear()?;
        a.give(item, n)?;
        click(a, 0);
        a.check(a.held_count() < n, &format!("右键放进{item}"));
    }
    a.clear()
}

/// 把创造电源从四档拨到五档。
fn power(a: &mut Audit, stand: BlockPos, source: BlockPos) -> Result<(), String> {
    face(a, stand, source)?;
    click(a, 8);
    let shut = !a.vui.ui.ui.site_open() && !a.window_open();
    a.sync();
    a.check(shut, "右键创造电源直接换档，不开窗");
    Ok(())
}

fn press(a: &mut Audit, at: At) -> Result<(), String> {
    let centre = at(5, 0, 0);
    put(a, centre.offset([0, -1, 0]), "field_buffer")?;
    put(a, centre, "gravity_press")?;
    for (i, [x, z]) in [[2, 0], [-2, 0], [2, 2], [-2, -2], [2, -2], [-2, 2]]
        .into_iter()
        .enumerate()
    {
        let kind = ["gravity_anchor_t2", "gravity_anchor"][i / 2 % 2];
        put(a, centre.offset([x, 0, z]), kind)?;
    }
    put(a, centre.offset([0, 0, 1]), "cable_t5")?;
    put(a, centre.offset([0, 0, 2]), "creative_source")?;
    power(a, at(5, 0, 5), centre.offset([0, 0, 2]))?;
    face(a, at(5, 0, -2), centre)?;
    window(a, "引力压机", "31-press-idle")?;
    feed(a, &[("confinement_ring", 1), ("compressed_ash", 16)])?;
    a.wait_secs(6.);
    window(a, "加压中的引力压机", "32-press-running")?;
    face(a, at(9, 3, -5), centre)?;
    a.shot("33-press-around")
}

fn gate(a: &mut Audit, at: At) -> Result<(), String> {
    let centre = at(16, 0, 0);
    put(a, centre, "warp_gate_core")?;
    put(a, centre.offset([0, 0, 1]), "cable_t5")?;
    // 门四个方位外两格留给吊机、斜角留给冷源车，电源斜着接。
    put(a, centre.offset([1, 0, 1]), "creative_source")?;
    power(a, at(17, 0, 4), centre.offset([1, 0, 1]))?;
    // 工地轨道：门核心下一层、离中心两格的一圈。
    for dx in -2..=2i32 {
        for dz in -2..=2i32 {
            if dx.abs().max(dz.abs()) == 2 {
                put(a, centre.offset([dx, -1, dz]), "gate_rail")?;
            }
        }
    }
    face(a, at(16, 0, -2), centre)?;
    a.wait_secs(2.);
    window(a, "空的跃迁门", "34-gate-empty")?;
    // 四个方位的吊机和冷源车：没有它们扇区件吊不上去、试不了。
    for off in [[0, 0, -2], [2, 0, 0], [0, 0, 2], [-2, 0, 0]] {
        put(a, centre.offset(off), "gate_crane")?;
    }
    for off in [[2, 0, -2], [2, 0, 2], [-2, 0, 2], [-2, 0, -2]] {
        put(a, centre.offset(off), "gate_chiller")?;
    }
    // 供能和控制段要等同方位的承力段试过才上得去，这里只放承力段。
    feed(a, &[("warp_sector_bearing_a", 4)])?;
    feed(a, &[("star_core_fuel", 10)])?;
    a.wait_secs(5.);
    window(a, "吊装中的跃迁门", "35-gate-hoisting")?;
    a.wait_secs(30.);
    window(a, "单独试的跃迁门", "36-gate-checking")?;
    face(a, at(19, 2, -4), centre)?;
    a.shot("37-gate-around")?;
    gate_gear(a, at)
}

/// 门的工装和几台专用线摆成一排：看名字和外形，空手右键各开一次。
fn gate_gear(a: &mut Audit, at: At) -> Result<(), String> {
    let gear = [
        "gate_crane",
        "gate_chiller",
        "gate_surge_bank",
        "gate_line_steel",
        "gate_line_ship",
        "gate_line_robot",
    ];
    for (i, name) in gear.into_iter().enumerate() {
        // 专用线占 7 格宽，一台台隔开摆。
        let x = 10 + 10 * i as i32;
        put(a, at(x, 0, 14), name)?;
        face(a, at(x, 3, 6), at(x, 1, 14))?;
        a.shot(&format!("38-look-{name}"))?;
        face(a, at(x, 0, 12), at(x, 0, 14))?;
        a.frame(&FrameInput {
            slot_key: Some(8),
            ..FrameInput::default()
        });
        a.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        a.sync();
        a.sync();
        let open = a.vui.ui.ui.site_open() || a.window_open();
        a.lines.push(format!("右键{name}开窗：{open}"));
        if open {
            a.shot(&format!("39-window-{name}"))?;
            a.press(Key::Escape);
        }
    }
    Ok(())
}

fn works(a: &mut Audit, at: At) -> Result<(), String> {
    let desk = at(26, 0, 0);
    for (off, name) in [
        ([0, 0, 0], "works_desk"),
        ([1, 0, 0], "vault_line_light"),
        ([1, 1, 0], "vault_hub_core"),
        ([2, 0, 0], "vault_rack"),
        ([3, 0, 0], "bulk_packer"),
        ([1, 0, 1], "works_gate"),
        ([-1, 0, 0], "bulk_unpacker"),
        ([0, 0, 1], "cable_t5"),
        ([0, 0, 2], "creative_source"),
        ([3, 0, 1], "cable_t5"),
        ([3, 0, 2], "creative_source"),
        ([-1, 0, 1], "cable_t5"),
    ] {
        put(a, desk.offset(off), name)?;
    }
    a.wait_secs(2.);
    face(a, at(26, 0, -2), desk)?;
    window(a, "统筹台", "40-works-desk")?;
    face(a, at(29, 0, -2), desk.offset([3, 0, 0]))?;
    window(a, "打包器", "41-works-packer")?;
    face(a, at(24, 0, -2), desk.offset([-1, 0, 0]))?;
    window(a, "拆包器", "42-works-unpacker")?;
    face(a, at(29, 2, -4), desk.offset([1, 0, 0]))?;
    a.shot("43-works-around")
}
