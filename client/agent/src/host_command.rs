//! 接本地宿主时的斜杠指令：世界归服务端管的发指令过去，只影响本机画面和手感的本机装。

use crate::session::Session;
use mw_chat::{Cheat, Command, Done, GameMode, TimeOp, TpTarget};
use mw_play::Mode;
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 执行一条指令，返回输出行。
pub(crate) fn exec(s: &mut Session, cmd: Command) -> Result<Vec<String>, String> {
    let here = s.game.player().body.pos;
    match cmd {
        Command::Help(_) => Ok(vec![
            "本地宿主支持：/help /gamemode /tp /time /weather /give /clear /setblock /fly /speed /pos /seed /heal /kill /diet /gravity /spawnpoint /cheats /forceload".to_owned(),
        ]),
        Command::Pos => Ok(vec![format!("{:.2} {:.2} {:.2}", here.x, here.y, here.z)]),
        Command::Gamemode(m) => {
            s.server_line(&Cheat::Gamemode(m).line())?;
            let (mode, name) = match m {
                GameMode::Creative => (Mode::Creative, "创造"),
                GameMode::Survival => (Mode::Survival, "生存"),
                GameMode::Adventure => (Mode::Adventure, "冒险"),
                GameMode::Spectator => (Mode::Spectator, "旁观"),
            };
            s.mode = mode;
            s.game.allow_flight(mode.has_flight());
            Ok(vec![format!("已切换到{name}模式")])
        }
        Command::Tp(to @ (TpTarget::Coords(_) | TpTarget::Spawn)) => {
            let line = match to {
                TpTarget::Coords(c) => format!(
                    "/tp {} {} {}",
                    c[0].resolve(here.x),
                    c[1].resolve(here.y),
                    c[2].resolve(here.z)
                ),
                _ => Cheat::Spawn.line(),
            };
            s.server_line(&line)?;
            // 落点随校正下发，等人真的挪过去。
            s.await_host(|s| {
                s.game.player().body.pos.distance(here) > 0.5 && !s.game.teleporting()
            });
            s.await_ground();
            let p = s.game.player().body.pos;
            Ok(vec![format!("已传送到 {:.2} {:.2} {:.2}", p.x, p.y, p.z)])
        }
        Command::Tp(_) => Err("无头宿主暂不支持传送到路标或回家点".to_owned()),
        Command::Time(op) => {
            let line = match op {
                TimeOp::Set(t) => format!("/time set {}", t.0),
                TimeOp::Add(d) => format!("/time add {d}"),
                TimeOp::Query => "/time query".to_owned(),
                TimeOp::Freeze(on) => format!("/time freeze {}", if on { "on" } else { "off" }),
            };
            Ok(vec![words(s.server_line(&line)?)])
        }
        Command::Weather(id) => Ok(vec![words(s.server_line(&format!("/weather {id}"))?)]),
        Command::Give { item, count, tags } => {
            let short = item.strip_prefix("base:").unwrap_or(&item);
            let id = s.items.id(short).ok_or_else(|| format!("没有物品：{item}"))?;
            let name = mw_chat::names::standard_name(&s.items.get(id).key);
            let tail = if tags.is_empty() {
                String::new()
            } else {
                format!(" {}", tags.join(" "))
            };
            let seen = s.host.inventories();
            s.server_line(&format!("/give {name} {count}{tail}"))?;
            s.await_host(|s| s.host.inventories() != seen);
            Ok(vec![format!("已给予 {short} × {count}")])
        }
        Command::SetBlock { at, block } => {
            let pos = BlockPos::new(
                at[0].resolve(here.x.floor()).floor() as Coord,
                at[1].resolve(here.y.floor()).floor() as Coord,
                at[2].resolve(here.z.floor()).floor() as Coord,
            );
            let full = set_block(s, pos, &block)?;
            Ok(vec![format!("已设置 ({}, {}, {}) 为 {full}", pos.x, pos.y, pos.z)])
        }
        Command::Fly(want) => {
            let on = want.unwrap_or(!s.game.flying());
            s.server_line(&Cheat::Fly(Some(on)).line())?;
            if on {
                s.game.allow_flight(true);
            }
            s.game.set_flying(on);
            Ok(vec![if on { "已开启飞行" } else { "已关闭飞行" }.to_owned()])
        }
        Command::Gravity(want) => {
            let old = want.unwrap_or(!s.game.old_gravity());
            s.server_line(&Cheat::Gravity(Some(old)).line())?;
            let old = s.game.set_old_gravity(Some(old));
            Ok(vec![format!("重力已切换为 {} m/s²", if old { 32 } else { 20 })])
        }
        Command::Forceload(op) => Ok(vec![words(s.server_line(&op.line())?)]),
        Command::Shell(power) => Ok(vec![words(s.server_line(&format!("/shell {power}"))?)]),
        Command::Kill => Ok(vec![words(s.server_line("/kill")?)]),
        other => match other.cheat() {
            Some(cheat) => Ok(vec![words(s.server_line(&cheat.line())?)]),
            None => Err(format!("无头宿主暂不支持命令：/{}", other.name())),
        },
    }
}

/// 服务端的回执换成和旧单机一样的说法；别的原话照给。
fn words(said: String) -> String {
    match Done::read(&said) {
        Some(Done::Seed { seed, .. }) => format!("种子：{seed}"),
        Some(Done::Diet([bar, max, sat, ..])) => format!(
            "饱食 {bar}/{max}，饱和 {:.1}（统一标准双层饱食）",
            sat as f32 / 1000.0
        ),
        Some(Done::Applied(Cheat::Heal(_))) => "已恢复生命".to_owned(),
        Some(Done::Applied(Cheat::Clear)) => "已清空背包".to_owned(),
        Some(Done::Applied(Cheat::Spawnpoint)) => "已设置重生点".to_owned(),
        _ => said,
    }
}

/// 经服务端放一格方块，本机看到了才算。返回方块全名。
pub(crate) fn set_block(s: &mut Session, pos: BlockPos, block: &str) -> Result<String, String> {
    let full = if block.contains(':') {
        block.to_owned()
    } else {
        format!("base:{block}")
    };
    let registry = s.game.registry();
    let id = registry
        .lookup(&full)
        .ok_or_else(|| format!("没有方块：{full}"))?;
    s.server_line(&format!("/setblock {} {} {} {full}", pos.x, pos.y, pos.z))?;
    s.await_host(|s| s.game.block(pos) == Some(id));
    Ok(full)
}
