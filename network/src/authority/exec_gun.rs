//! 舰炮命令。每次用权威炮位和当前背包复核，只有出膛才记一次扣弹。

mod battery;
mod captain;
mod frame;
pub(super) use battery::Batteries;

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_gun_deck::{GunAction, GunOrder};
use mw_gunnery::{Ammo, Breech, Caliber, FireError, HullId, Round};
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerStage};
use mw_runtime::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, Coord};

type Who = (PlayerId, OpId, u64, Digest);

pub(super) fn run_gun(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Gun(order) = cmd else {
        bail!("不是舰炮命令");
    };
    let done = st
        .ensure_player(who.0, ticket, now)
        .and_then(|_| apply(st, (who.0, who.1, now, who.2), *order));
    if let Err(e) = &done {
        st.decks.tell(who.0, e.to_string());
    }
    super::exec_life::settle(st, who, now, done)
}

fn apply(st: &mut AuthorityState, who: Who, order: GunOrder) -> Result<CommandReceipt> {
    let player = who.0;
    let key = SpaceKey(order.space);
    ensure!(!st.decks.voyage.enemy(key), "敌舰的炮位由敌舰舰长操作");
    st.step_guns()?;
    let guns = &st.decks.guns;
    let id = guns.find(key, order.ring).context("炮塔不完整")?;
    let turret = *guns.rules.turret(id).context("没有这座炮塔")?;
    let hull = guns
        .hull(&st.decks, key, guns.rules.step())
        .context("船还没有加载")?;
    let mid = order.ring.map(|v| v as f64 + 0.5);
    let pose = mw_gunnery::Hull::pose(&hull, guns.rules.step());
    let feet = st.player_feet(player).context("请先进入世界")?;
    let local = st
        .aboard(player)
        .filter(|a| a.space == key.0)
        .map_or_else(|| pose.point_in(feet), |a| a.feet.map(f64::from));
    let distance = (0..3).map(|i| (local[i] - mid[i]).powi(2)).sum::<f64>();
    let reach = f64::from(mw_actions::reach::block_reach()) + 3.0;
    ensure!(distance <= reach * reach, "离炮位太远");
    let spot = pose.point_out(mid).map(|v| v.floor() as Coord);
    let chunk = BlockPos::new(spot[0], spot[1], spot[2]).chunk();
    ensure!(st.grants.may_edit(player, chunk), "这里不许操作舰炮");
    let receipt = super::exec_fleet::receipt(st, spot);
    match order.action {
        GunAction::Aim { yaw, pitch } => st
            .decks
            .guns
            .rules
            .aim(id, yaw, pitch)
            .map_err(|_| anyhow!("超出射界"))?,
        GunAction::Unload => st
            .decks
            .guns
            .rules
            .unload(id)
            .map_err(|_| anyhow!("无法退弹"))?,
        GunAction::Load { he } => {
            ensure!(turret.breech == Breech::Empty, "请先退弹");
            let ammo = if he { Ammo::He } else { Ammo::Ap };
            let round = Round {
                caliber: turret.mount.caliber(),
                ammo,
            };
            stage_round(st, player, round)?;
            // 规则库的弹药库只记装填资格，退弹时重复利用。物品始终在背包内。
            let rules = &mut st.decks.guns.rules;
            let owner = HullId(u64::from(key.0));
            if rules.stock(owner, round) == 0 {
                rules.supply(owner, round, 1);
            }
            rules.load(id, ammo).map_err(|_| anyhow!("无法装填"))?;
        }
        GunAction::Fire => {
            ensure!(matches!(turret.breech, Breech::Loaded(_)), "还没装填好");
            let round = turret.chambered().context("炮膛是空的")?;
            let stage = stage_round(st, player, round)?;
            // 在副本上过本船遮挡检查。日志写不成时保留膛内状态，也不会发射。
            let mut next = guns.rules.clone();
            let shell = next.fire(id, &hull).map_err(|why| match why {
                FireError::Blocked => anyhow!("炮口被本船挡住"),
                _ => anyhow!("无法开火"),
            })?;
            let part = st.player_part(player, &stage).context("扣弹失败")?;
            st.log_parts(
                Ledger::Command,
                who,
                Handoff::None,
                vec![part],
                &receipt.encode(),
            )?;
            let game_now = st.world.now_ms();
            st.players.commit_stage(stage, game_now);
            let guns = &mut st.decks.guns;
            guns.rules = next;
            guns.shooters.insert(shell, player);
        }
    }
    Ok(receipt)
}

fn stage_round(st: &AuthorityState, player: PlayerId, round: Round) -> Result<PlayerStage> {
    let item = match (round.caliber, round.ammo) {
        (Caliber::Light, Ammo::Ap) => "shell_light_ap",
        (Caliber::Light, Ammo::He) => "shell_light_he",
        (Caliber::Heavy, Ammo::Ap) => "shell_heavy_ap",
        (Caliber::Heavy, Ammo::He) => "shell_heavy_he",
    };
    let key = ResKey::plain(item.to_owned());
    st.players
        .plan(player, Op::Take { key, count: 1 }, None)
        .map_err(|_| anyhow!("背包里没有这种炮弹"))
}
