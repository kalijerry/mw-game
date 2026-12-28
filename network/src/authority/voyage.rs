//! 联机的远行舱：右键控制台起航，右键返航信标或外域里的控制台回本土。
//!
//! 搭法、燃料与维度名在 `mw_voyage`。这里只做服务端的核对与提交：扣燃料、第一次抵达时
//! 放返航信标、切维度。远外域只在区域授权模式下开（固定区块模式没有外域地形可生成）。
//! 外域里的货运控制台转给 `voyage_freight`。

mod landing;
mod outpost;
mod protect;
mod tap;
use crate::authority::recovery::{Refusal, RefuseRule};
use landing::place_beacon;
pub(super) use landing::seed_spawn;

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::service::AuthorityConfig;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::save_read::ConsistentSave;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerRead};
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::capsule::{self, Ship, BEACON};
use mw_voyage::structures::CARGO_CONSOLE;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 按区域授权开服且存档分代时，远行目的地与试验地块总是开着；各自要方块表里有它用到的方块。
pub(super) fn open_far(save: &mut ConsistentSave, cfg: &AuthorityConfig) {
    let generational = crate::save_read::is_generational(&cfg.save_dir).unwrap_or(false);
    if !cfg.grants.regional() || !generational {
        return;
    }
    let has = |n: &str| save.blocks.lookup(n).is_some();
    let ships = capsule::SHIPS.iter().filter(|s| has(s.console));
    let outer: Vec<DimensionDef> = ships.filter_map(outer_def).collect();
    let shell = mw_ruins::PLOT_SHELL.iter();
    let plot = shell
        .clone()
        .all(|n| has(&format!("base:{n}")))
        .then(mw_ruins::plot_dimension);
    for def in outer.into_iter().chain(plot) {
        if save.dimensions.iter().all(|d| d.id != def.id) {
            save.dimensions.push(def);
        }
    }
}

/// 一个远行目的地的维度定义。
fn outer_def(ship: &Ship) -> Option<DimensionDef> {
    Some(DimensionDef {
        id: DimensionId::parse(ship.dimension).ok()?,
        pin: GeneratorPin {
            preset: ship.preset.into(),
            ..GeneratorPin::default()
        },
        spawn: None,
    })
}

/// 右键的是远行舱控制台或返航信标时接手；其余返回 `None`。
pub(super) fn use_block(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<Option<CommandReceipt>> {
    let AuthorityCommand::Use { pos, .. } = *cmd else {
        return Ok(None);
    };
    let Some(name) = name_at(st, pos) else {
        return Ok(None);
    };
    let ship = Ship::of_console(&name);
    let cluster = mw_voyage::reef::is_cluster(&name);
    let station = name == mw_voyage::outpost::CONSOLE;
    if ship.is_none() && name != BEACON && name != CARGO_CONSOLE && !cluster && !station {
        return Ok(None);
    }
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    let feet = st
        .player_feet(player)
        .ok_or_else(|| anyhow!("player missing"))?;
    let reach = f64::from(mw_actions::reach::block_reach()) + 1.0;
    if (0..3).any(|k| (pos[k] as f64 + 0.5 - feet[k]).abs() > reach) {
        bail!("out of reach");
    }
    if cluster {
        tap::draw(st, who, pos)?;
        return Ok(Some(CommandReceipt {
            chunk,
            revision: 0,
            placements: 0,
        }));
    }
    if station {
        outpost::use_console(st, who, pos)?;
        return Ok(Some(CommandReceipt {
            chunk,
            revision: 0,
            placements: 0,
        }));
    }
    if name == CARGO_CONSOLE {
        let receipt = CommandReceipt {
            chunk,
            revision: 0,
            placements: 0,
        };
        super::voyage_freight::open_port(st, who, pos, &receipt.encode())?;
        return Ok(Some(receipt));
    }
    let target = match ship {
        Some(ship) if st.route.cur_dim.is_main() => launch(st, who, ship, pos)?,
        _ if st.route.cur_dim.is_main() => bail!("已经在本土"),
        _ => DimensionId::main(),
    };
    let receipt = CommandReceipt {
        chunk,
        revision: 0,
        placements: 0,
    };
    travel(st, who, target, feet, &receipt.encode())?;
    Ok(Some(receipt))
}

/// 把玩家换到 `target` 维度：记下离开处 `feet`，让客户端重新入场。
fn travel(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    target: DimensionId,
    feet: [f64; 3],
    receipt: &[u8],
) -> Result<()> {
    let player = who.0;
    let leave = Some(feet);
    let logged = st.log_dimension(who, target.as_str(), leave, receipt)?;
    if let Err(e) = st.route.dims.switch(player, target.clone()) {
        st.void_logged(logged, player, who.1, who.2);
        bail!("dimension switch failed: {e}");
    }
    st.ensure_factory_in(&target)?;
    st.players.change_dimension(player, target.as_str(), leave);
    // 与 `/dim` 一样：位姿作废，客户端重取作用域后从落点重新入场。
    st.leave(player);
    // 区域授权按玩家位置放行区块：离场清掉了位置，先记到落点上，落点区块才读得到。
    let landing = st.players.remembered(player, target.as_str());
    let landing = landing.or_else(|| {
        let spawn = st.route.dim_spawns.get(&target)?;
        Some([0, 1, 2].map(|k| spawn[k] as f64 + if k == 1 { 1.0 } else { 0.5 }))
    });
    if let Some(feet) = landing {
        st.grants.track_position(player, feet);
        let _ = st.in_dim(&target, |st| {
            st.reconcile_residency();
        });
    }
    Ok(())
}

/// 核对舱和燃料、扣燃料、第一次去时放信标。返回目的维度。
fn launch(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    ship: Ship,
    console: [Coord; 3],
) -> Result<DimensionId> {
    let (player, op, now, _) = who;
    let at = BlockPos::new(console[0], console[1], console[2]);
    let gaps = capsule::missing(capsule::layout(), |offset, part| {
        let cell = at.offset(offset);
        name_at(st, [cell.x, cell.y, cell.z]).as_deref() == Some(part)
    });
    if !gaps.is_empty() {
        let count: usize = gaps.iter().map(|g| g.1).sum();
        return refuse(st, player, format!("远行舱还差 {count} 个部件"));
    }
    let target = DimensionId::parse(ship.dimension).map_err(|e| anyhow!(e))?;
    if !st.route.dims.is_mounted(&target) {
        return refuse(st, player, "这个服务器没有开这个外域".into());
    }

    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap
        .core(player.0)
        .ok_or_else(|| anyhow!("player missing"))?;
    let creative = core.mode == mw_mod_player::Mode::Creative;
    let have = |key: &str| {
        let id = snap.registry().id(key);
        id.map_or(0, |id| core.active().inv.count(id))
    };
    let bill = if creative {
        None
    } else {
        match capsule::pay(ship.fuel(), capsule::FUELS.map(have)) {
            Some(bill) => Some(bill),
            None => {
                let need = ship.fuel();
                let text = format!(
                    "燃料不够，要 {need} 份（氙离子罐 160、氪离子罐 80、航段燃料 40、焦炭 2、煤 1）"
                );
                return refuse(st, player, text);
            }
        }
    };

    if st.players.remembered(player, target.as_str()).is_none() {
        st.in_dim(&target, |st| place_beacon(st, who))??;
    }

    // 记下本土的起航台：货运从它旁边的箱子里扣燃料、往里面卸货。
    let mut next = st.story.voyage.stations.clone();
    let home = next
        .entry(st.route.cur_dim.as_str().to_owned())
        .or_default();
    home.site = Some(console);
    let home = st.story.voyage.part(&next)?;
    let game = (player, op, st.world.now_ms(), who.3);
    let mut parts = vec![home];
    let mut spent = None;
    if let Some(bill) = bill {
        let ops = capsule::FUELS
            .into_iter()
            .zip(bill)
            .filter(|(_, count)| *count > 0)
            .map(|(item, count)| Op::Take {
                key: mw_runtime::ResKey {
                    item: item.into(),
                    data: Vec::new(),
                },
                count,
            })
            .collect();
        let stage = st.players.plan_all(player, ops)?;
        parts.extend(st.player_part(player, &stage));
        spent = Some(stage);
    }
    st.log_parts(Ledger::Command, game, Handoff::None, parts, &[])?;
    st.story.voyage.apply(next);
    if let Some(stage) = spent {
        st.players.commit_player(player, stage, now);
    }
    Ok(target)
}

/// 告诉玩家原因，命令按未执行处理。
pub(super) fn refuse<T>(st: &mut AuthorityState, player: PlayerId, text: String) -> Result<T> {
    st.online.chat.tell(player, text.clone())?;
    let told = Refusal::of(RefuseRule::Told);
    Err(anyhow::Error::new(told).context(text))
}

/// 当前维度里已驻留区块中某格的方块名；区块没载入时返回 `None`。
pub(super) fn name_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<String> {
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let id = terrain.chunks.get(&cell.chunk())?.get(cell.local());
    if id == AIR {
        return Some("base:air".into());
    }
    st.catalog.block_names.get(id.0 as usize).cloned()
}
