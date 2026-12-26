//! 纯底座四幕主线自动试玩调度（`mw-autoplay --mode base`）。
//!
//! 全程仅调用玩家合法原语（每帧键鼠输入、背包与窗口点击、只读 `MWM2` 主线快照），
//! 不调用作弊命令或全知世界坐标接口。

mod act1_mine;
mod act2_cinder;
mod act3_sanctum;
mod act3_shaft;
mod act4_void;
mod bridge;
mod common;
mod mine_nav;
mod tidy;

use crate::bot::{Bot, Stuck};
use crate::diary::clock;
use crate::goals_base::BASE_GOALS;
use mw_world::BlockPos;
use std::time::Instant;

/// 跨幕共享的纯玩家记忆（仅记录本人在局内亲眼见过的锚点）。
#[derive(Default)]
pub(crate) struct BaseMemo {
    /// 主世界自建裂隙门外框一角。
    pub(crate) overworld_portal: Option<BlockPos>,
    /// 炽隙维度原点安全返程门面位置。
    pub(crate) cinder_return: Option<BlockPos>,
}

/// 按 [`BASE_GOALS`] 依次推进纯底座四幕主线并写入报告。
pub fn run(
    bot: &mut Bot,
    seed: i64,
    until: Option<&str>,
    out: Option<&str>,
    need: Option<&str>,
    clock_start: Instant,
    start_idx: usize,
    save_dir: Option<&std::path::Path>,
) -> Result<(), String> {
    let mut memo = BaseMemo::default();
    bot.skip_night_wait = true;
    common::refresh_mainline(bot, 60);
    if start_idx > 0 {
        eprintln!("从检查点续跑：跳过已完成的前 {start_idx} 个里程碑");
    }
    for (idx, g) in BASE_GOALS.iter().enumerate().skip(start_idx) {
        bot.kept.clear();
        if g.name != "基础生存工具" {
            for (k, n) in [("rift_stone", 16), ("sanctum_trophy", 2)] {
                bot.kept.insert(k.to_owned(), n);
            }
            if g.name != "定位终境圣所" {
                bot.kept.insert("sanctum_key".to_owned(), 4);
            }
            if g.name == "击败炽隙守卫" {
                bot.kept.insert("cinder_shard".to_owned(), 8);
                bot.kept.insert("rift_dust".to_owned(), 8);
            }
        }
        bot.chasing.clear();
        bot.sense.trips.clear();
        bot.deadline = bot.diary.all.total() + f64::from(g.minutes) * 60.0;
        let res = dispatch_goal(bot, &mut memo, g.name);
        let stuck = res.err();
        let leg = bot.diary.close(g.era, g.name, stuck);
        let failed = leg.stuck.is_some();
        eprintln!(
            "{} {}：{} {}（真实 {:.0} 秒）",
            leg.era,
            leg.name,
            clock(leg.tally.total()),
            leg.stuck.as_deref().unwrap_or("做到"),
            clock_start.elapsed().as_secs_f64()
        );
        if let Some(path) = out {
            let mut report = bot.diary.report(seed);
            let hud = bot.mainline_view();
            report.push_str(&format!(
                "\n## 主线快照\n\n- 幕数：{}\n- 门座：{}/4\n- 首领活跃：{}\n- 首领血量：{}/{}\n- 存活晶柱：{}/4\n- 通关：{}\n",
                hud.act, hud.pedestals_lit, hud.boss_active, hud.boss_hp, hud.boss_max_hp, hud.crystals_alive, hud.victory
            ));
            if let Some(sum) = hud.summary {
                report.push_str(&format!(
                    "- 通关摘要：clear_ms={}，death_count={}，clear_count={}\n",
                    sum.clear_ms, sum.death_count, sum.clear_count
                ));
            }
            std::fs::write(path, report).map_err(|e| format!("写不了 {path}：{e}"))?;
        }
        if !failed {
            if let Some(dir) = save_dir {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("创建目录 {} 失败：{e}", dir.display()))?;
                std::fs::write(dir.join("checkpoint.txt"), (idx + 1).to_string())
                    .map_err(|e| format!("写检查点失败：{e}"))?;
                bot.save()?;
            }
        }
        if until == Some(g.name) || failed {
            break;
        }
    }
    let Some(need) = need else { return Ok(()) };
    match bot.diary.legs.iter().find(|l| l.name == need) {
        Some(l) => l
            .stuck
            .clone()
            .map_or(Ok(()), |e| Err(format!("没做到“{need}”：{e}"))),
        None => Err(format!("没有走到“{need}”这一步")),
    }
}

fn dispatch_goal(bot: &mut Bot, memo: &mut BaseMemo, name: &str) -> Result<(), Stuck> {
    match name {
        "基础生存工具" => act1_mine::basic_tools(bot),
        "深晶采掘" => act1_mine::mine_deep_crystal_and_gear(bot),
        "裂隙岩采集" => act1_mine::mine_rift_and_igniter(bot),
        "搭建并点燃裂隙门" => act2_cinder::build_and_ignite_portal(bot, memo),
        "进入炽隙维度" => act2_cinder::enter_cinder_rift(bot, memo),
        "击败炽隙守卫" => act2_cinder::hunt_sentinels_and_return(bot, memo),
        "定位终境圣所" => act3_sanctum::craft_and_locate_sanctum(bot),
        "点亮圣所门座" => act3_sanctum::travel_and_light_pedestals(bot),
        "进入终境虚空圣所" => act4_void::enter_void_sanctum(bot),
        "破除护盾晶柱" => act4_void::break_all_crystals(bot),
        "击败界核守卫" => act4_void::defeat_warden(bot),
        "通关" => act4_void::return_and_confirm_victory(bot),
        other => Err(format!("未知底座里程碑：{other}")),
    }
}
