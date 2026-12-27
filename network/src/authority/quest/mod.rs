//! 任务书宿主：规则与账本在 `mw-quest`，默认章节来自玩法包，这里做装载、存档和记账接线。
//!
//! 书 = 底座与各玩法包默认层 → 版本层 → 世界目录里的 `quests.json`。进度按队伍记在 `quest_state`
//! 域；事件带来的计数随安全边界落盘，领奖和交付同背包改动写进同一条交接日志。

mod command;
mod journal;
pub(in crate::authority) mod orders;
mod step;
pub(in crate::authority) mod sync;
pub(in crate::authority) mod watch;

pub(in crate::authority) use journal::{current_rev, redo, DOMAIN};
pub(in crate::authority) use step::step;

use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_packs::quests::{default_layers, Book, Layer, Ledger};
use mw_packs::Edition;
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 世界目录里的自定义层文件。
const CUSTOM_FILE: &str = "quests.json";
/// 队伍键的最高位，避免和单人玩家编号撞上。
const TEAM_BIT: u64 = 1 << 63;

/// 权威服务端持有的任务书。
pub(in crate::authority) struct QuestHost {
    /// 合并好的默认层，等世界目录确定后接上自定义层。
    defaults: Vec<Layer>,
    book: Book,
    /// 本版本的终局任务；完成它算通关。
    goal: Option<String>,
    /// 书内容的版本号，界面据此决定要不要重取整本书。
    revision: u64,
    /// 交接日志的单调修订号。
    rev: u64,
    ledger: Ledger,
    /// 本次开服前累计的任务书时钟。
    base_ms: u64,
    /// 主世界最近一拍的游戏毫秒。
    world_ms: u64,
    /// 下一次巡查背包与位置的时钟。
    next_step_ms: u64,
    /// 本进程内见过的玩家所在队，换队时才合并进度。
    teams: BTreeMap<PlayerId, u64>,
    /// 本进程内下过、还没做完的库网订单：(维度, 订单号) 到下单人。
    orders: BTreeMap<(String, u64), PlayerId>,
}

impl Default for QuestHost {
    fn default() -> Self {
        Self {
            defaults: Vec::new(),
            goal: None,
            book: Book::build(&[]).0,
            revision: 0,
            rev: 0,
            ledger: Ledger::default(),
            base_ms: 0,
            world_ms: 0,
            next_step_ms: 0,
            teams: BTreeMap::new(),
            orders: BTreeMap::new(),
        }
    }
}

impl QuestHost {
    /// 按本局玩法包装默认层，并读回进度。
    pub(in crate::authority) fn open(plan: &PackPlan, store: &mut dyn StateStore) -> Result<Self> {
        let mut defaults = default_layers(|pack| plan.contains(pack)).map_err(|e| anyhow!(e))?;
        let edition = Edition::of_packs(plan.ordered.iter().map(|p| p.id));
        for text in edition.quest_layers() {
            defaults.push(Layer::from_json(text).map_err(|e| anyhow!(e.to_string()))?);
        }
        let mut host = Self {
            defaults,
            goal: edition.settings().goal.clone(),
            ..Self::default()
        };
        host.load(store)?;
        Ok(host)
    }

    /// 接上世界自定义层并合成整本书。文件写错时忽略它并说明，不挡开服。
    pub(in crate::authority) fn build(&mut self, world_dir: &std::path::Path) {
        let mut layers = std::mem::take(&mut self.defaults);
        match std::fs::read_to_string(world_dir.join(CUSTOM_FILE)) {
            Ok(text) => match Layer::from_json(&text) {
                Ok(layer) => layers.push(layer),
                Err(e) => eprintln!("mw-network: {CUSTOM_FILE} ignored: {e}"),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("mw-network: {CUSTOM_FILE} unreadable: {e}"),
        }
        let (book, problems) = Book::build(&layers);
        for problem in &problems {
            eprintln!("mw-network: quest book: {}: {}", problem.id, problem.what);
        }
        self.revision = fingerprint(&book);
        self.book = book;
    }

    /// 任务书时钟：跨重启单调，只随游戏时间走。
    fn clock(&self) -> u64 {
        self.base_ms.saturating_add(self.world_ms)
    }
}

/// 书内容的指纹；零留给“界面手里还没有书”。
fn fingerprint(book: &Book) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&book.to_layer())
        .unwrap_or_default()
        .hash(&mut hasher);
    hasher.finish().max(1)
}

/// 玩家现在记进度用的键；刚入队时把单独做过的并进队伍。
fn team_key(st: &mut AuthorityState, player: PlayerId) -> u64 {
    let team = st.claims.as_ref().and_then(|c| c.team_of(player));
    let key = team.map_or(player.0, |t| TEAM_BIT | t);
    if st.quest.teams.insert(player, key) != Some(key) {
        st.quest.ledger.join(player.0, key);
    }
    key
}
