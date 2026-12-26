//! 第二幕：搭建并点燃 4×5 裂隙门、进入 `base:cinder_rift`、搭桥探索裂隙堡垒、击杀炽隙守卫并安全返回主世界。

use super::bridge::{bridge_toward, walk_into_portal};
use super::common::{
    clear_cell, eat_if_hurt, equip_best_weapon, find_loaded_blocks, in_dim, is_lava, nearest_actor,
    refresh_mainline, reset_sense_after_dim_switch, safe_tidy, solid_block_under,
    use_item_on_block, wait_mainline,
};
use super::BaseMemo;
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 在身边清理出一块 `6×6×6` 空域，构筑 4×5（10 块 `rift_stone`）裂隙门并用 `rift_igniter` 点燃。
pub(crate) fn build_and_ignite_portal(bot: &mut Bot, memo: &mut BaseMemo) -> Result<(), Stuck> {
    if bot.have("rift_stone") < 10 {
        return Err(format!(
            "rift_stone 不足 10 块（当前 {}）",
            bot.have("rift_stone")
        ));
    }
    if bot.have("rift_igniter") == 0 {
        return Err("缺少 rift_igniter".into());
    }
    let me = bot.cell();
    let origin = me.offset([2, 0, -1]);
    // 先清理门框及其南北两侧操作空间。
    for dz in -2..=2 {
        for dy in 0..=6 {
            for dx in -1..=4 {
                let p = origin.offset([dx, dy, dz]);
                if is_lava(bot, p) {
                    let _ = bot.place_at("cobble", p);
                } else {
                    clear_cell(bot, p);
                }
            }
        }
    }
    // 确保整排门基与操作地面稳固。
    for dx in -1..=4 {
        for dz in -2..=1 {
            let floor = origin.offset([dx, -1, dz]);
            if !solid_block_under(bot, floor) {
                let _ = bot.place_at("cobble", floor);
            }
        }
    }
    const EDGES: [(i32, i32); 10] = [
        (1, 0),
        (2, 0),
        (0, 1),
        (3, 1),
        (0, 2),
        (3, 2),
        (0, 3),
        (3, 3),
        (1, 4),
        (2, 4),
    ];
    // 先在门洞内搭 2 列临时圆石脚手架，确保高处门框与顶梁都有稳定支撑面。
    for v in 1..=3 {
        for u in 1..=2 {
            let s = origin.offset([u, v, 0]);
            if !solid_block_under(bot, s) {
                let _ = bot.place_at("cobble", s);
            }
        }
    }
    eprintln!(
        "    [裂隙门] 开始搭门，origin=({},{},{})，rift_stone={}",
        origin.x,
        origin.y,
        origin.z,
        bot.have("rift_stone")
    );
    for (u, v) in EDGES {
        let cell = origin.offset([u, v, 0]);
        if bot.name(cell) == "base:rift_stone" {
            continue;
        }
        clear_cell(bot, cell);
        // 若角点空悬，先用圆石垫出临时支撑。
        if v == 1 && (u == 0 || u == 3) {
            let under = origin.offset([u, 0, 0]);
            if !solid_block_under(bot, under) {
                let _ = bot.place_at("cobble", under);
            }
        }
        if let Err(e) = bot.place_at("rift_stone", cell) {
            eprintln!("    [裂隙门] 首次摆 ({u},{v}) 失败：{e}");
            bot.await_server();
            if bot.name(cell) == "base:rift_stone" {
                continue;
            }
            // 在门前（z = -2）同列 u 按行高站到临时脚手架（eye.y > cell.y）再试。
            let stand_base = origin.offset([u, 0, -2]);
            let want_y = origin.y + mw_world::Coord::from(v.saturating_sub(1));
            let reach_base = move |_: &Bot, p: BlockPos| {
                p.x == stand_base.x && p.z == stand_base.z && p.y >= origin.y
            };
            let _ = bot.go(mid(stand_base), &reach_base);
            for _ in 0..4 {
                if bot.cell().y >= want_y {
                    break;
                }
                if !super::mine_nav::climb_one(bot) {
                    break;
                }
            }
            if let Err(e2) = bot.place_at("rift_stone", cell) {
                eprintln!("    [裂隙门] 脚手架摆 ({u},{v}) 失败：{e2}");
                bot.place_firmly("rift_stone", cell)?;
            }
        }
        eprintln!(
            "    [裂隙门] 已摆 ({u},{v})，剩 rift_stone={}",
            bot.have("rift_stone")
        );
    }
    for v in 1..=3 {
        for u in 1..=2 {
            clear_cell(bot, origin.offset([u, v, 0]));
        }
    }
    let trigger = origin.offset([1, 0, 0]);
    let stand_front = origin.offset([1, 0, -1]);
    clear_cell(bot, stand_front);
    clear_cell(bot, stand_front.offset([0, 1, 0]));
    let reach_front = move |_: &Bot, p: BlockPos| {
        (p.x - stand_front.x).abs() <= 1
            && (p.z - stand_front.z).abs() <= 1
            && (p.y - stand_front.y).abs() <= 1
    };
    let _ = bot.go(mid(stand_front), &reach_front);
    use_item_on_block(bot, "rift_igniter", trigger)?;
    let lit = wait_mainline(bot, 15, |h| h.act >= 2);
    let portal_cell = origin.offset([1, 1, 0]);
    if !lit && bot.name(portal_cell) != "base:cinder_portal" {
        return Err("点燃裂隙门后未检测到 base:cinder_portal".into());
    }
    memo.overworld_portal = Some(portal_cell);
    Ok(())
}

/// 踏入 `base:cinder_portal` 进入 `base:cinder_rift` 并记下安全返程门坐标。
pub(crate) fn enter_cinder_rift(bot: &mut Bot, memo: &mut BaseMemo) -> Result<(), Stuck> {
    if !in_dim(bot, "cinder_rift") {
        let portal = memo
            .overworld_portal
            .or_else(|| {
                find_loaded_blocks(
                    bot,
                    "base:cinder_portal",
                    bot.cell(),
                    24,
                    bot.cell().y - 6,
                    bot.cell().y + 6,
                )
                .into_iter()
                .next()
            })
            .ok_or("找不到已点燃的 base:cinder_portal")?;
        walk_into_portal(bot, portal, "cinder_rift")?;
    }
    reset_sense_after_dim_switch(bot);
    let returns = find_loaded_blocks(
        bot,
        "base:cinder_portal",
        bot.cell(),
        16,
        bot.cell().y - 4,
        bot.cell().y + 6,
    );
    memo.cinder_return = returns.into_iter().next();
    if memo.cinder_return.is_none() {
        return Err("进入炽隙维度后未找到原点安全返程门".into());
    }
    Ok(())
}

/// 探索并搭桥前往裂隙堡垒，击杀 `base:rift_sentinel` 凑齐至少 5 份碎片与裂隙尘后安全返主世界。
pub(crate) fn hunt_sentinels_and_return(bot: &mut Bot, memo: &mut BaseMemo) -> Result<(), Stuck> {
    const NEED: u32 = 5;
    let mut dir_idx = 0usize;
    let mut explored = 0u32;
    let home = bot.cell();

    while bot.have("cinder_shard") < NEED || bot.have("rift_dust") < NEED {
        if bot.late() {
            return Err(format!(
                "超过时限：shard={}/{NEED} dust={}/{NEED}",
                bot.have("cinder_shard"),
                bot.have("rift_dust")
            ));
        }
        if !in_dim(bot, "cinder_rift") {
            enter_cinder_rift(bot, memo)?;
        }
        safe_tidy(bot);
        eat_if_hurt(bot);
        if let Some((pos, height, dist)) = nearest_actor(bot, "base:rift_sentinel") {
            if dist > 3.2 {
                bridge_toward(bot, pos, 46, 6)?;
            } else {
                fight_sentinel(bot, pos, height)?;
                eprintln!(
                    "    [炽隙守卫] shard={}/{NEED} dust={}/{NEED} hp={}",
                    bot.have("cinder_shard"),
                    bot.have("rift_dust"),
                    bot.health
                );
            }
            continue;
        }
        // 在已载入区块里寻找裂隙堡垒甲板（排除原点平台）。
        if let Some(deck) = find_citadel_deck(bot, home) {
            bridge_toward(bot, mid(deck), 46, 12)?;
            continue;
        }
        // 四向探测桥：在返程门顶梁（y=44）之上 y=46 探测，避免误触东侧返程门。
        let [dx, dz] = match dir_idx % 4 {
            0 => [-1, 0],
            1 => [0, 1],
            2 => [0, -1],
            _ => [1, 0],
        };
        let target = Vec3::new(
            home.x as f32 + dx as f32 * (36.0 + (explored / 4) as f32 * 16.0),
            46.5,
            home.z as f32 + dz as f32 * (36.0 + (explored / 4) as f32 * 16.0),
        );
        bridge_toward(bot, target, 46, 16)?;
        dir_idx += 1;
        explored += 1;
        if explored > 24 {
            return Err("在炽隙维度四向探测后未发现裂隙堡垒或守卫".into());
        }
    }

    let portal = memo.cinder_return.ok_or("丢失炽隙返程门记忆")?;
    bridge_toward(bot, mid(portal), portal.y, 140)?;
    walk_into_portal(bot, portal, "overworld")?;
    reset_sense_after_dim_switch(bot);
    refresh_mainline(bot, 15);
    Ok(())
}

fn find_citadel_deck(bot: &Bot, origin: BlockPos) -> Option<BlockPos> {
    let candidates = find_loaded_blocks(bot, "base:rift_stone", bot.cell(), 80, 44, 46);
    candidates.into_iter().find(|p| {
        let dx = p.x - origin.x;
        let dz = p.z - origin.z;
        dx * dx + dz * dz > 20 * 20
    })
}

fn fight_sentinel(bot: &mut Bot, pos: Vec3, height: f32) -> Result<(), Stuck> {
    let prev = bot.in_fight;
    bot.in_fight = true;
    equip_best_weapon(bot);
    for _ in 0..80 {
        let Some((cur_pos, cur_h, dist)) = nearest_actor(bot, "base:rift_sentinel") else {
            break;
        };
        if bot.health < 12 && bot.have("berry") > 0 {
            let away = (bot.feet() - cur_pos).with_y(0.0).normalize_or(Vec3::Z);
            let safe = cur_pos + away * 6.0;
            let md = bot.turn_to(safe.with_y(bot.eye().y)).0;
            let mut back = FrameInput {
                mouse_delta: md,
                ..FrameInput::default()
            };
            back.movement.forward = 1.0;
            for _ in 0..10 {
                bot.tick(back);
            }
            eat_if_hurt(bot);
            equip_best_weapon(bot);
            continue;
        }
        let aim = cur_pos + Vec3::Y * (cur_h * 0.6).max(height * 0.5);
        let mouse_delta = bot.turn_to(aim).0;
        let mut inp = FrameInput {
            mouse_delta,
            attack_held: dist < 4.2,
            ..FrameInput::default()
        };
        inp.movement.forward = if dist > 2.7 { 1.0 } else { -0.2 };
        bot.tick(inp);
        if dist > 6.0 && (cur_pos - pos).length() > 4.0 {
            break;
        }
    }
    bot.await_server();
    bot.in_fight = prev;
    Ok(())
}
