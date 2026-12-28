//! 改地形时照看库网方块里的东西：接口里的加速卡跟着掉出来，别的还掉不出来的拦下不让拆。
//!
//! 挂在地形提交处，挖掘、扳手拆除和别的改地形操作走同一份。掉落与清卡写进同一条日志：
//! 清卡记在库网部分，掉落记在掉落域部分，崩溃重放后两边一起生效，卡不丢也不多。

use super::super::death_scatter::table_index;
use super::super::exec_throw::spawn_line;
use super::super::handoff_hook::Part;
use super::super::recovery::{Refusal, RefuseRule};
use super::super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_mod_terrain::TerrainStage;
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_vault_host::{GearOp, VaultOp, SPEED_CARD};

/// 拾取前的停留时间，和包接管的掉落一致。
const DELAY_MS: u32 = 400;

/// 一次地形改动要带出来的加速卡：接口位置和掉落命令。
#[derive(Default)]
pub(super) struct Spill(Vec<([Coord; 3], String)>);

const TAKE: VaultOp = VaultOp::Gear(GearOp::PortCardsTake);

/// 在任何写入之前看一遍要改的格子。
pub(super) fn plan(
    st: &mut AuthorityState,
    player: PlayerId,
    terrain: &TerrainStage,
) -> Result<Spill> {
    let mut spill = Spill::default();
    for (pos, _) in terrain.iter() {
        let Some(host) = st.factory.as_mut() else {
            break;
        };
        if host.vault_stuck(pos) {
            let line = "里面还有盘、卡或部件，先取出来再拆。".into();
            st.online.chat.tell(player, line)?;
            bail!(Refusal::of(RefuseRule::Occupied));
        }
        let cards = host.vault_port_cards(pos);
        if cards == 0 {
            continue;
        }
        let item = table_index(st, &ResKey::plain(SPEED_CARD.to_owned()))
            .ok_or_else(|| anyhow!("item not in world table: {SPEED_CARD}"))?;
        let center = pos.map(|v| v as f64 + 0.5);
        let drop = (item, u32::from(cards), DELAY_MS);
        let line = spawn_line(st, None, (center, [0.0, 2.0, 0.0]), drop);
        spill.0.push((pos, line));
    }
    // 一条日志里库网只能记一步；接口不参与连锁挖掘，一次最多拆一个。
    anyhow::ensure!(spill.0.len() <= 1, "一次只能拆一个装了卡的接口");
    Ok(spill)
}

impl Spill {
    /// 掉落域要多执行的命令行。
    pub(super) fn lines(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.0.iter().map(|(_, line)| line.clone().into_bytes())
    }

    /// 清卡的日志部分。
    pub(super) fn part(&self, st: &AuthorityState) -> Option<Part> {
        let (pos, _) = self.0.first()?;
        st.vault_part(*pos, &TAKE)
    }

    /// 世界写成之后清卡。此时工厂镜像还没看到方块变化，接口仍认得出来。
    pub(super) fn apply(&self, st: &mut AuthorityState) {
        let Some(host) = st.factory.as_mut() else {
            return;
        };
        for (pos, _) in &self.0 {
            if !host.vault_apply(*pos, &TAKE) {
                eprintln!("mw-network: 拆接口时清卡没有成功：{pos:?}");
            }
        }
    }
}
