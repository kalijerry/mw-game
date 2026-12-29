//! 权威制图域宿主：持久编号地图画、共享动态更新瓦片、物品展示框拼图墙、旗帜地标、磁石绑定与死亡追溯。
//!
//! 状态独占 `authority-cartography` 域，随世界批次写盘并经交接日志重放；
//! 玩家间交换复制后的地图共享同一 `map.id`，服务端更新即对所有持有者与墙面展示框同步生效。

mod codec;
mod ops;
mod world_use;

use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::Coord;
#[cfg(test)]
use mw_map::MapSheet;
use mw_map::{MapSheetStore, WallFrameStore};
use mw_save::StateStore;
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 意图命令目标系统名。
pub(in crate::authority) const SYSTEM: &str = "cartography";
/// 存档域名与交接日志域名。
pub(in crate::authority) const DOMAIN: &str = "authority-cartography";
/// 交接日志写者编号。
const WRITER: u64 = crate::authority::writers::CARTOGRAPHY;

/// 全服共享的持久地图画、展示框墙面与玩家最近死亡坐标。
#[derive(Default)]
pub(in crate::authority) struct CartographyHost {
    /// 仅随交接日志 `log_parts` 推进的修订号（供 `handoff_rev` 严格校验）。
    pub(in crate::authority) rev: u64,
    /// 不涉及物品搬运的探索像素与死亡坐标变更标记，供落盘检查。
    pub(in crate::authority) dirty: bool,
    pub(in crate::authority) sheets: MapSheetStore,
    pub(in crate::authority) walls: WallFrameStore,
    pub(in crate::authority) last_deaths: BTreeMap<u64, (String, [Coord; 3])>,
}

impl CartographyHost {
    /// 打开世界时恢复制图域存档。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    /// 若本域发生过改动，写出 `authority-cartography` 域。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.rev > 0 || self.dirty {
            store.write_state(DOMAIN, &self.encode(self.rev))?;
        }
        Ok(())
    }

    pub(super) fn encode(&self, rev: u64) -> Vec<u8> {
        codec::encode(rev, &self.sheets, &self.walls, &self.last_deaths)
    }

    pub(super) fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let snap = codec::decode(bytes).ok_or_else(|| anyhow!("{DOMAIN} 记录损坏"))?;
        self.rev = snap.rev;
        self.sheets = snap.sheets;
        self.walls = snap.walls;
        self.last_deaths = snap.last_deaths;
        Ok(())
    }

    /// 记录玩家最近一次死亡的维度与整数格坐标（供追溯指南针使用）。
    pub(in crate::authority) fn record_death<F: Into<f64>>(
        &mut self,
        player: u64,
        dim: &str,
        at: [F; 3],
    ) {
        let pos = at.map(|v| v.into().floor() as Coord);
        self.last_deaths.insert(player, (dim.to_owned(), pos));
        // 不推进参与交接日志校验的 rev，避免崩溃重放出现修订号漂移。
        self.dirty = true;
    }

    /// 读取玩家最近一次死亡的维度与坐标。
    #[cfg(test)]
    pub(in crate::authority) fn last_death(&self, player: u64) -> Option<(&str, [Coord; 3])> {
        self.last_deaths.get(&player).map(|(d, p)| (d.as_str(), *p))
    }

    /// 读取指定编号地图。
    #[cfg(test)]
    pub(in crate::authority) fn sheet(&self, id: u64) -> Option<&MapSheet> {
        self.sheets.get(id)
    }

    /// 供日志重放与原子提交使用的暂存快照字节。
    pub(super) fn staged_bytes(
        &self,
        next_rev: u64,
        sheets: &MapSheetStore,
        walls: &WallFrameStore,
    ) -> Vec<u8> {
        codec::encode(next_rev, sheets, walls, &self.last_deaths)
    }
}

/// 崩溃重放制图域快照。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    st.tools.cartography.load(stage)?;
    if st.tools.cartography.rev != post_rev {
        bail!(
            "domain {DOMAIN} redone to revision {}",
            st.tools.cartography.rev
        );
    }
    Ok(())
}

/// 处理制图域意图命令：
/// - `scale` / `clone` / `lock`：制图台操作（参数为制图台坐标 `x y z`）
/// - `activate`：将手持空白地图转化为编号地图并绘制初始周围地表
/// - `explore`：按玩家当前权威位置更新手中未锁定编号地图
pub(in crate::authority) fn apply(
    st: &mut AuthorityState,
    player: PlayerId,
    verb: &str,
    arg: &str,
    now: u64,
) -> Result<()> {
    match verb {
        "scale" | "clone" | "lock" => {
            let pos = parse_pos(arg)?;
            let op = mw_sandbox::cartography::CartographyOp::from_verb(verb)
                .context("未知制图台操作")?;
            ops::cartography_craft(st, player, pos, op, now)
        }
        "activate" => ops::activate_blank_map(st, player, now),
        "explore" => ops::explore_held_map(st, player),
        _ => bail!("未知制图域命令：{verb}"),
    }
}

/// 右键方块时拦截：旗帜加地标、磁石绑指南针、展示框挂/旋/取物品、空白地图开图。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    world_use::plan_use(st, views, player, pos)
}

fn parse_pos(arg: &str) -> Result<[Coord; 3]> {
    let mut axes = arg.split_whitespace().map(str::parse::<Coord>);
    let mut next = || axes.next().and_then(Result::ok).context("坐标格式不对");
    let pos = [next()?, next()?, next()?];
    ensure!(axes.next().is_none(), "坐标格式不对");
    Ok(pos)
}

#[cfg(test)]
mod tests;
