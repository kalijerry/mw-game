//! 第二幕：搭建并点燃 4×5 裂隙门、进入 `base:cinder_rift`、搭桥探索裂隙堡垒、击杀炽隙守卫并安全返回主世界。

use super::bridge::{bridge_toward, step_bridge, walk_into_portal};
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
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 在身边清理出一块 `6×6×6` 空域，构筑 4×5（10 块 `rift_stone`）裂隙门并用 `rift_igniter` 点燃。
pub(crate) fn build_and_ignite_portal(bot: &mut Bot, memo: &mut BaseMemo) -> Result<(), Stuck> {
    let stones = bot.have("rift_stone");
    if stones < 10 {
        return Err(format!("rift_stone 不足 10 块（当前 {stones}）"));
    }
    if bot.have("rift_igniter") == 0 {
        return Err("缺少 rift_igniter".into());
    }
    let origin = bot.cell().offset([2, 0, -1]);
    for (dx, dy, dz) in
        (-1..=4).flat_map(|dx| (0..=6).flat_map(move |dy| (-2..=2).map(move |dz| (dx, dy, dz))))
    {
        let p = origin.offset([dx, dy, dz]);
        if is_lava(bot, p) {
            let _ = bot.place_at("cobble", p);
        } else {
            clear_cell(bot, p);
        }
    }
    let pad = |b: &mut Bot, p: BlockPos| {
        if !solid_block_under(b, p) {
            let _ = b.place_at("cobble", p);
        }
    };
    for (dx, dz) in (-1..=4).flat_map(|dx| (-2..=1).map(move |dz| (dx, dz))) {
        pad(bot, origin.offset([dx, -1, dz]));
    }
    for (u, v) in (1..=2).flat_map(|u| (1..=3).map(move |v| (u, v))) {
        pad(bot, origin.offset([u, v, 0]));
    }
    for (u, v) in [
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
    ] {
        let cell = origin.offset([u, v, 0]);
        if bot.name(cell) == "base:rift_stone" {
            continue;
        }
        clear_cell(bot, cell);
        if v == 1 && (u == 0 || u == 3) {
            pad(bot, origin.offset([u, 0, 0]));
        }
        if bot.place_at("rift_stone", cell).is_err() {
            bot.await_server();
            if bot.name(cell) == "base:rift_stone" {
                continue;
            }
            let stand_base = origin.offset([u, 0, -2]);
            let want_y = origin.y + Coord::from(v.saturating_sub(1));
            let _ = bot.go(mid(stand_base), &move |_: &Bot, p: BlockPos| {
                p.x == stand_base.x && p.z == stand_base.z && p.y >= origin.y
            });
            for _ in 0..4 {
                if bot.cell().y >= want_y || !super::mine_nav::climb_one(bot) {
                    break;
                }
            }
            if bot.place_at("rift_stone", cell).is_err() {
                bot.place_firmly("rift_stone", cell)?;
            }
        }
    }
    for (u, v) in (1..=2).flat_map(|u| (1..=3).map(move |v| (u, v))) {
        clear_cell(bot, origin.offset([u, v, 0]));
    }
    let (trigger, stand) = (origin.offset([1, 0, 0]), origin.offset([1, 0, -1]));
    clear_cell(bot, stand);
    clear_cell(bot, stand.offset([0, 1, 0]));
    let _ = bot.go(mid(stand), &move |_: &Bot, p: BlockPos| {
        (p.x - stand.x).abs() <= 1 && (p.z - stand.z).abs() <= 1 && (p.y - stand.y).abs() <= 1
    });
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
    let near_portal = |b: &Bot, lo: Coord, hi: Coord| {
        let c = b.cell();
        find_loaded_blocks(b, "base:cinder_portal", c, 24, c.y + lo, c.y + hi)
            .into_iter()
            .next()
    };
    if !in_dim(bot, "cinder_rift") {
        if bot.have("berry") < 8 && bot.cell().y >= 50 {
            let _ = bot.get("berry", 12);
        }
        let portal = memo
            .overworld_portal
            .or_else(|| near_portal(bot, -6, 6))
            .ok_or("找不到已点燃的 base:cinder_portal")?;
        if bot.feet().distance(mid(portal)) > 4.0 {
            let reach = move |_: &Bot, p: BlockPos| mid(p).distance(mid(portal)) <= 4.0;
            let _ = bot.go(mid(portal), &reach);
        }
        walk_into_portal(bot, portal, "cinder_rift")?;
    }
    reset_sense_after_dim_switch(bot);
    for _ in 0..16 {
        if let Some(p) = near_portal(bot, -8, 10) {
            memo.cinder_return = Some(p);
            return Ok(());
        }
        bot.wait(0.4);
    }
    Err(format!(
        "进入炽隙维度后未找到原点安全返程门（dim={} cell={:?}）",
        bot.game.active_dimension_slug(),
        bot.cell()
    ))
}

const DECK_R: Coord = 64;
const DECK_RESCAN_D2: Coord = 144;
const DECK_COOLDOWN: u32 = 4;

fn horiz_d2(a: BlockPos, b: BlockPos) -> Coord {
    (a.x - b.x).pow(2) + (a.z - b.z).pow(2)
}

#[derive(Default)]
struct DeckCache(Option<BlockPos>, Option<BlockPos>, u32);

impl DeckCache {
    fn get(&mut self, bot: &Bot, origin: BlockPos) -> Option<BlockPos> {
        let me = bot.cell();
        if let Some(d) = self.0.filter(|&d| horiz_d2(d, me) > 64) {
            return Some(d);
        }
        self.0 = None;
        if self.2 > 0 || self.1.is_some_and(|p| horiz_d2(p, me) < DECK_RESCAN_D2) {
            self.2 = self.2.saturating_sub(1);
            return None;
        }
        (self.1, self.2, self.0) = (Some(me), DECK_COOLDOWN, find_citadel_deck(bot, origin));
        self.0
    }
}

/// 探索并搭桥前往裂隙堡垒，击杀 `base:rift_sentinel` 凑齐至少 5 份碎片与裂隙尘后安全返主世界。
pub(crate) fn hunt_sentinels_and_return(bot: &mut Bot, memo: &mut BaseMemo) -> Result<(), Stuck> {
    const NEED: u32 = 5;
    let (mut dir_idx, mut explored, mut stalls) = (0usize, 0u32, 0u32);
    let mut cache = DeckCache::default();
    if memo.cinder_return.is_none() {
        enter_cinder_rift(bot, memo)?;
    }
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
            if dist > 4.8 {
                let _ = step_bridge(bot, pos, 46, 6, &mut stalls, "追击守卫")?;
            } else {
                fight_sentinel(bot, pos, height)?;
                stalls = 0;
                eprintln!(
                    "    [炽隙守卫] shard={}/{NEED} dust={}/{NEED} hp={}",
                    bot.have("cinder_shard"),
                    bot.have("rift_dust"),
                    bot.health
                );
            }
            continue;
        }
        if let Some(deck) = cache.get(bot, home) {
            if !step_bridge(bot, mid(deck), 46, 12, &mut stalls, "前往堡垒")? {
                (cache.0, cache.2, dir_idx) = (None, DECK_COOLDOWN, dir_idx + 1);
            }
            continue;
        }
        let [dx, dz] = [[-1, 0], [0, 1], [0, -1], [1, 0]][dir_idx % 4];
        let span = 36.0 + (explored / 4) as f32 * 16.0;
        let target = Vec3::new(
            home.x as f32 + dx as f32 * span,
            46.5,
            home.z as f32 + dz as f32 * span,
        );
        let _ = step_bridge(bot, target, 46, 16, &mut stalls, "探测")?;
        (dir_idx, explored) = (dir_idx + 1, explored + 1);
        if explored > 24 {
            return Err("在炽隙维度四向探测后未发现裂隙堡垒或守卫".into());
        }
    }
    let portal = memo.cinder_return.ok_or("丢失炽隙返程门记忆")?;
    bridge_toward(bot, mid(portal), 46, 140)?;
    super::bridge::drop_to_portal(bot, portal, "overworld");
    walk_into_portal(bot, portal, "overworld")?;
    reset_sense_after_dim_switch(bot);
    refresh_mainline(bot, 15);
    Ok(())
}

/// 步进扫描已载入区块的 `base:rift_stone`，无堆分配地返回最近的堡垒甲板坐标。
fn find_citadel_deck(bot: &Bot, origin: BlockPos) -> Option<BlockPos> {
    let target_id = bot.game.registry().lookup("base:rift_stone")?;
    let me = bot.cell();
    let mut best: Option<(Coord, BlockPos)> = None;
    let mut dz = -DECK_R;
    while dz <= DECK_R {
        let mut dx = -DECK_R;
        while dx <= DECK_R {
            for y in 44..=46 {
                let p = BlockPos::new(me.x + dx, y, me.z + dz);
                let d = horiz_d2(p, me);
                if d > 64
                    && horiz_d2(p, origin) > 400
                    && bot.game.block(p) == Some(target_id)
                    && best.is_none_or(|(bd, _)| d < bd)
                {
                    best = Some((d, p));
                }
            }
            dx += 2;
        }
        dz += 2;
    }
    best.map(|(_, p)| p)
}

fn fight_sentinel(bot: &mut Bot, pos: Vec3, height: f32) -> Result<(), Stuck> {
    let prev = bot.in_fight;
    bot.in_fight = true;
    equip_best_weapon(bot);
    for _ in 0..80 {
        let Some((cur_pos, cur_h, dist)) = nearest_actor(bot, "base:rift_sentinel") else {
            break;
        };
        if bot.health < 14 && bot.have("berry") > 0 {
            eat_if_hurt(bot);
            equip_best_weapon(bot);
        }
        let aim = cur_pos + Vec3::Y * (cur_h * 0.6).max(height * 0.5);
        let mut inp = FrameInput {
            mouse_delta: bot.turn_to(aim).0,
            attack_held: dist < 4.8,
            ..FrameInput::default()
        };
        inp.movement.forward = if dist > 4.2 {
            0.8
        } else if dist < 3.4 {
            -0.8
        } else {
            0.0
        };
        inp.movement.sneak = true;
        bot.tick(inp);
        if dist > 6.0 && (cur_pos - pos).length() > 4.0 {
            break;
        }
    }
    bot.await_server();
    bot.in_fight = prev;
    Ok(())
}
