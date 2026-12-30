//! 任务书宿主：规则与账本在 `mw-quest`，默认章节来自玩法包，这里做装载、存档和记账接线。
//!
//! 书 = 底座与各玩法包默认层 → 版本层 → 世界目录里的 `quests.json`。进度按队伍记在 `quest_state`
//! 域；事件带来的计数随安全边界落盘，领奖和交付同背包改动写进同一条交接日志。

pub(in crate::authority) mod advancements;
#[cfg(test)]
mod advancements_tests;
mod built;
mod command;
mod contract;
mod custom;
mod dense_works;
mod gate;
mod gear;
mod hot_line;
mod journal;
pub(in crate::authority) mod made;
pub(in crate::authority) mod orders;
mod park;
mod quantum;
pub(in crate::authority) mod realm;
mod step;
pub(in crate::authority) mod sync;
pub(in crate::authority) mod watch;
mod works;

pub(in crate::authority) use journal::{current_rev, redo, DOMAIN};
pub(in crate::authority) use step::step;

use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_packs::quests::{default_advancements, default_layers, AdvTree, Book, Layer, Ledger};
use mw_packs::Edition;
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 队伍键的最高位，避免和单人玩家编号撞上。
const TEAM_BIT: u64 = 1 << 63;

/// 权威服务端持有的任务书。
pub(in crate::authority) struct QuestHost {
    /// 生成默认层所需的玩法包标识；`None` 表示尚未装配（如 `Default`），`Some([])` 为纯底座。
    pack_ids: Option<Vec<&'static str>>,
    edition: Edition,
    /// 世界自定义层和它的文件。
    custom: custom::Custom,
    book: Book,
    /// 内置数据驱动进度里程碑树（纯底座六大分支）。
    pub(in crate::authority) adv_tree: AdvTree,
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
    /// 机器产量的读数和归属。
    made: made::Made,
}

impl Default for QuestHost {
    fn default() -> Self {
        Self {
            pack_ids: None,
            edition: Edition::Full,
            goal: None,
            custom: Default::default(),
            book: Book::build(&[]).0,
            adv_tree: default_advancements(),
            revision: 0,
            rev: 0,
            ledger: Ledger::default(),
            base_ms: 0,
            world_ms: 0,
            next_step_ms: 0,
            teams: BTreeMap::new(),
            orders: BTreeMap::new(),
            made: Default::default(),
        }
    }
}

impl QuestHost {
    /// 按本局玩法包记录默认层来源并读回进度，默认章节在建书/编辑/重载时按需读取，不常驻两份。
    pub(in crate::authority) fn open(plan: &PackPlan, store: &mut dyn StateStore) -> Result<Self> {
        let pack_ids: Vec<&'static str> = plan.ordered.iter().map(|p| p.id).collect();
        let edition = Edition::of_packs(pack_ids.iter().copied());
        let mut host = Self {
            pack_ids: Some(pack_ids),
            edition,
            goal: edition.settings().goal.clone(),
            ..Self::default()
        };
        // 启动时先校验默认层可解析（与改前故障语义一致），校验完立即释放。
        let _ = host.load_defaults()?;
        host.load(store)?;
        host.made.load(store)?;
        Ok(host)
    }

    fn load_defaults(&self) -> Result<Vec<Layer>> {
        let Some(pack_ids) = self.pack_ids.as_deref() else {
            return Ok(Vec::new());
        };
        let mut defaults =
            default_layers(|pack| pack_ids.contains(&pack)).map_err(|e| anyhow!(e))?;
        for text in self.edition.quest_layers() {
            defaults.push(Layer::from_json(text).map_err(|e| anyhow!(e.to_string()))?);
        }
        Ok(defaults)
    }

    /// 任务书时钟：跨重启单调，只随游戏时间走。
    fn clock(&self) -> u64 {
        self.base_ms.saturating_add(self.world_ms)
    }
}

/// 只有房主和管理员能改任务书。
fn can_edit(st: &AuthorityState, player: PlayerId) -> bool {
    st.grants.host().is_some_and(|(id, _)| id == player) || st.grants.is_admin(player)
}

/// 只读获取玩家当前所在队伍（未入队时为本人）的任务书与合并后进度，不改任何状态。
pub(in crate::authority) fn peek_team(
    st: &AuthorityState,
    player: PlayerId,
) -> (&Book, mw_packs::quests::Progress) {
    let team = st.packs.claims.as_ref().and_then(|c| c.team_of(player));
    let key = team.map_or(player.0, |t| TEAM_BIT | t);
    let mut progress = st.story.quest.ledger.team(key);
    if key != player.0 {
        progress.merge(&st.story.quest.ledger.team(player.0));
    }
    (&st.story.quest.book, progress)
}

/// 玩家现在记进度用的键；刚入队时把单独做过的并进队伍。
fn team_key(st: &mut AuthorityState, player: PlayerId) -> u64 {
    let team = st.packs.claims.as_ref().and_then(|c| c.team_of(player));
    let key = team.map_or(player.0, |t| TEAM_BIT | t);
    if st.story.quest.teams.insert(player, key) != Some(key) {
        st.story.quest.ledger.join(player.0, key);
    }
    key
}

#[cfg(test)]
impl AuthorityState {
    /// 测试用：玩家 1 在线，任务书里每个信号各有一条要 1 次的任务。
    pub(in crate::authority) fn quests_for_test(&mut self, signals: &[&str]) {
        let quests: Vec<_> = (signals.iter())
            .map(|key| {
                serde_json::json!({
                    "id": key, "chapter": "test:all", "title": key, "pos": [0, 0],
                    "tasks": [{"type": "signal", "key": key, "count": 1}],
                })
            })
            .collect();
        let chapter = serde_json::json!({"id": "test:all", "title": "test"});
        let book = serde_json::json!({"chapters": [chapter], "quests": quests}).to_string();
        let (book, problems) = Book::build(&[Layer::from_json(&book).unwrap()]);
        assert!(problems.is_empty());
        self.story.quest.book = book;
        self.online.active_players.insert(PlayerId(1), 0);
    }

    /// 测试用：玩家 1 完成了这条任务没有。
    pub(in crate::authority) fn quest_done_for_test(&mut self, id: &str) -> bool {
        let team = team_key(self, PlayerId(1));
        self.story.quest.ledger.team_mut(team).rounds(id) > 0
    }

    /// 测试用：替换为指定任务书。
    pub(in crate::authority) fn set_quest_book_for_test(&mut self, book: Book) {
        self.story.quest.book = book;
    }

    /// 测试用：直接访问玩家所属队伍的进度账本。
    pub(in crate::authority) fn with_quest_team_for_test<R>(
        &mut self,
        player: PlayerId,
        f: impl FnOnce(&Book, &mut mw_packs::quests::Progress) -> R,
    ) -> R {
        let team = team_key(self, player);
        let progress = self.story.quest.ledger.team_mut(team);
        f(&self.story.quest.book, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemStore(BTreeMap<String, Vec<u8>>);

    impl StateStore for MemStore {
        fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
            Ok(self.0.get(domain).cloned())
        }
        fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), mw_save::SaveError> {
            self.0.insert(domain.to_owned(), bytes.to_vec());
            Ok(())
        }
        fn remove_state(&mut self, domain: &str) -> Result<(), mw_save::SaveError> {
            self.0.remove(domain);
            Ok(())
        }
    }

    #[test]
    fn base_only_plan_keeps_default_base_chapters() {
        let plan = PackPlan {
            ordered: Vec::new(),
        };
        let mut store = MemStore::default();
        let mut host = QuestHost::open(&plan, &mut store).unwrap();
        let dir = tempfile::tempdir().unwrap();
        host.build(dir.path());
        let expected_layers = default_layers(|_| false).unwrap();
        let (expected, _) = Book::build(expected_layers.iter());
        assert!(!expected.chapters().is_empty(), "base 默认层应包含默认章节");
        assert_eq!(host.book.chapters().len(), expected.chapters().len());
        assert_eq!(host.book.quests().count(), expected.quests().count());
    }
}
