//! 创造、调试与回家指令的执行。语法和回执格式在 `mw-cheats`，这里只改权威状态。
//!
//! 改背包、体征和模式的指令走交接日志；家与路标跟 `/waypoint` 一样随存档批次写出。
//! 飞行、速度和连锁速度只在内存里，重新进服后归零。

use super::handoff::Ledger;
use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{anyhow, ensure, Context, Result};
use mw_cheats::{Cheat, Done, GameMode, Motion, RingCmd};
use mw_coord::Coord;
use mw_mod_diet::{Activity, DietDomain, DietStage, Intent as DietIntent, Op as DietOp};
use mw_mod_player::{Mode, Op};
use mw_mod_vitals::Intent as VitalsIntent;
use mw_runtime::action::{Domain, Stage};
use mw_session::{Digest, OpId, PlayerId};

type Who = (PlayerId, OpId, u64, Digest);

pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: Who,
    cheat: Cheat,
) -> Result<ServerCommandReceipt> {
    st.ensure_player(
        player,
        ticket,
        st.server.started.elapsed().as_millis() as u64,
    )?;
    let done = Done::Applied(cheat);
    match cheat {
        Cheat::Gamemode(m) => {
            if st.server.srv_world.world_options.hardcore
                && st.server.srv_world.hardcore_fallen.contains(&player.0)
                && m != GameMode::Spectator
            {
                anyhow::bail!("hardcore fallen players must remain spectators");
            }
            let mode = match m {
                GameMode::Survival => Mode::Survival,
                GameMode::Creative => Mode::Creative,
                GameMode::Adventure => Mode::Adventure,
                GameMode::Spectator => Mode::Spectator,
            };
            if matches!(m, GameMode::Survival | GameMode::Adventure) {
                st.presence.3.entry(player).or_default().fly = false;
            } else if m == GameMode::Spectator {
                st.presence.3.entry(player).or_default().fly = true;
            }
            let diet = if m == GameMode::Creative {
                refill(st, player)?
            } else {
                DietStage::default()
            };
            player_op(st, who, Op::SwitchMode(mode), &done, diet)
        }
        Cheat::Clear => player_op(st, who, Op::Clear, &done, DietStage::default()),
        Cheat::Spawnpoint => {
            let pos = feet(st, player)?;
            let op = Op::BindRespawn { pos, bed: None };
            player_op(st, who, op, &done, DietStage::default())
        }
        Cheat::Heal(n) => heal(st, who, n),
        Cheat::Fly(on) => {
            let on = on.context("usage: /fly <on|off>")?;
            st.presence.3.entry(player).or_default().fly = on;
            Ok(reply(&done))
        }
        Cheat::Speed(speed) => {
            st.presence.3.entry(player).or_default().speed = speed;
            Ok(reply(&done))
        }
        // 重力手感只改客户端的运动，服务端只管许可。
        Cheat::Gravity(old) => {
            ensure!(old.is_some(), "usage: /gravity <20|32>");
            Ok(reply(&done))
        }
        Cheat::TntSpeed(n) => {
            st.set_blast_speed(n);
            Ok(reply(&done))
        }
        Cheat::Spawn => {
            let at = super::spawn::find_spawn(st, ticket)?;
            let feet = [at.x as f64 + 0.5, at.y as f64, at.z as f64 + 0.5];
            teleport(st, player, feet, &done)
        }
        Cheat::SetHome => {
            set_home(st, player)?;
            Ok(reply(&done))
        }
        Cheat::Home => {
            let [x, y, z] = home(st, player).context("no home yet, use /sethome")?;
            let feet = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            teleport(st, player, feet, &done)
        }
        Cheat::Cheats(want) => {
            let (host, on) = st.grants.host().context("only the host can use /cheats")?;
            ensure!(host == player, "only the host can use /cheats");
            let on = want.unwrap_or(!on);
            st.grants.set_host(player, on);
            if !on {
                st.presence.3.insert(player, Motion::default());
            }
            Ok(reply(&Done::Applied(Cheat::Cheats(Some(on)))))
        }
        Cheat::KeepInventory(want) => {
            if let Some(on) = want {
                super::srv_cmd::gamerule::set_keep_inventory(st, player, on)?;
            }
            let now = Some(st.server.srv_world.keeps_inventory());
            Ok(reply(&Done::Applied(Cheat::KeepInventory(now))))
        }
        Cheat::Vehicle(kind) => {
            let at = feet(st, player)?.map(|v| v.floor() as Coord);
            let receipt = reply(&done);
            st.stock_vehicle(((who.0, who.1, who.3), &receipt.encode()?), kind, at)?;
            Ok(receipt)
        }
        Cheat::Ring(RingCmd::Build) => {
            let at = feet(st, player)?;
            let receipt = reply(&done);
            st.stock_ring(((who.0, who.1, who.3), &receipt.encode()?), at)?;
            // 调试构建里铺环可能耗时超过位置租约，但模拟线程自身被占用期间无法处理心跳。
            st.renew_lease(player);
            Ok(receipt)
        }
        Cheat::Ring(RingCmd::Clear) => {
            let count = st.decks.garden_rings().len() as u32;
            let receipt = reply(&Done::RingCleared(count));
            st.clear_garden_rings(((who.0, who.1, who.3), &receipt.encode()?))?;
            Ok(receipt)
        }
        Cheat::Seed => {
            let (seed, version, preset) = st.server.world_info.clone();
            Ok(reply(&Done::Seed {
                seed,
                version,
                preset,
            }))
        }
        Cheat::Diet => {
            let view = st.life.diets.view(player.0, st.creative(player));
            let d = view.get(player.0).context("no diet record")?;
            Ok(reply(&Done::Diet(super::diet::summary(d))))
        }
        Cheat::Hunger => work_up_hunger(st, who, &done),
    }
}

fn message(text: String) -> ServerCommandReceipt {
    ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: text,
    }
}

fn reply(done: &Done) -> ServerCommandReceipt {
    message(done.line())
}

fn feet(st: &AuthorityState, player: PlayerId) -> Result<[f64; 3]> {
    st.player_feet(player).context("position unknown")
}

fn teleport(
    st: &mut AuthorityState,
    player: PlayerId,
    feet: [f64; 3],
    done: &Done,
) -> Result<ServerCommandReceipt> {
    super::presence::arrive(st, player, feet)?;
    Ok(reply(done))
}

/// 把饱食补满要记的差量。
fn refill(st: &AuthorityState, player: PlayerId) -> Result<DietStage> {
    let intent = DietIntent {
        player: player.0,
        expect_rev: None,
        op: DietOp::Refill,
    };
    let view = st.life.diets.view(player.0, true);
    let checked = DietDomain::check(&view, &intent).map_err(|r| anyhow!("refill: {r:?}"))?;
    let mut diet = DietStage::default();
    DietDomain::apply(&view, &mut diet, &checked.plan).map_err(|r| anyhow!("refill: {r:?}"))?;
    Ok(diet)
}

/// 记一笔 60 点的额外消耗：饱和耗光、饱食掉几格。和别的饮食改动一样先落日志再提交。
fn work_up_hunger(st: &mut AuthorityState, who: Who, done: &Done) -> Result<ServerCommandReceipt> {
    let player = who.0;
    let exert = Activity {
        extra_micro: 60_000_000,
        ..Activity::default()
    };
    let intent = DietIntent {
        player: player.0,
        expect_rev: None,
        op: DietOp::Exert(exert),
    };
    let view = st.life.diets.view(player.0, st.creative(player));
    let checked = DietDomain::check(&view, &intent).map_err(|r| anyhow!("exert: {r:?}"))?;
    let mut diet = DietStage::default();
    DietDomain::apply(&view, &mut diet, &checked.plan).map_err(|r| anyhow!("exert: {r:?}"))?;
    let receipt = reply(done);
    let parts: Vec<_> = st.life.diets.part(player.0, &diet).into_iter().collect();
    if !parts.is_empty() {
        let none = mw_journal::Handoff::None;
        st.log_parts(Ledger::Server, who, none, parts, &receipt.encode()?)?;
        let now = st.world.now_ms();
        st.life.diets.commit(diet, now);
    }
    Ok(receipt)
}

/// 一步背包域操作：先落日志再提交。`diet` 是同一步里一起改的饮食差量。
fn player_op(
    st: &mut AuthorityState,
    who: Who,
    op: Op,
    done: &Done,
    diet: DietStage,
) -> Result<ServerCommandReceipt> {
    let player = who.0;
    let stage = st.players.plan(player, op, None)?;
    let receipt = reply(done);
    let mut parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    parts.extend(st.life.diets.part(player.0, &diet));
    if !parts.is_empty() {
        let none = mw_journal::Handoff::None;
        st.log_parts(Ledger::Server, who, none, parts, &receipt.encode()?)?;
        let now = st.world.now_ms();
        st.players.commit_player(player, stage, now);
        st.life.diets.commit(diet, now);
    }
    Ok(receipt)
}

fn heal(st: &mut AuthorityState, who: Who, n: Option<u32>) -> Result<ServerCommandReceipt> {
    let player = who.0;
    let rec = *st.life.vitals.rec(player.0).context("vitals missing")?;
    ensure!(!rec.is_dead(), "player already dead");
    let intent = VitalsIntent {
        player: player.0,
        expect_rev: None,
        op: mw_mod_vitals::Op::Heal {
            amount: n.unwrap_or(u32::MAX),
        },
    };
    let checked = mw_mod_vitals::VitalsDomain::check(&st.life.vitals.state, &intent)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let mut stage = mw_mod_vitals::VitalsStage::default();
    mw_mod_vitals::VitalsDomain::apply(&st.life.vitals.state, &mut stage, &checked.plan)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let now = st.world.now_ms();
    let mut after = st.life.vitals.state.clone();
    mw_mod_vitals::commit(&mut after, stage.clone(), now);
    let healed = after
        .rec(player.0)
        .map_or(0, |r| r.health().saturating_sub(rec.health()));
    // 本来就是满的：没有变化，不写日志。
    let receipt = reply(&Done::Applied(Cheat::Heal(Some(healed))));
    if healed > 0 && !stage.is_empty() {
        let part = st.life.vitals.part(player.0, &stage, None);
        let none = mw_journal::Handoff::None;
        st.log_parts(Ledger::Server, who, none, vec![part], &receipt.encode()?)?;
        st.life.vitals.commit(player.0, stage, None, now);
    }
    Ok(receipt)
}

/// 主世界在有领地包时记进领地域（与单机一致），其余维度记进路标域。
fn set_home(st: &mut AuthorityState, player: PlayerId) -> Result<()> {
    let [x, y, z] = feet(st, player)?.map(|v| v.floor() as Coord);
    let dim = st.route.dims.current(player).dim.clone();
    if dim.is_main() {
        let now = st.world.now_ms();
        if let Some(claims) = st.packs.claims.as_mut() {
            return claims.set_home(player, now, [x, y, z]);
        }
    }
    let w = st
        .packs
        .waypoints
        .as_mut()
        .context("waypoints are not enabled")?;
    w.set_home(player.0, dim.as_str(), [x, y, z])
}

fn home(st: &AuthorityState, player: PlayerId) -> Option<[Coord; 3]> {
    let dim = st.route.dims.current(player).dim.clone();
    match st.packs.claims.as_ref().filter(|_| dim.is_main()) {
        Some(claims) => claims.home(player),
        None => st.packs.waypoints.as_ref()?.home(player.0, dim.as_str()),
    }
}
