//! 自定义服务端玩法包的两阶段事务句柄：回调前 `begin`，成功后 `commit`，
//! 失败或未提交即丢弃（包括宿主因掉落溢出、背包已满等原因拒绝）时自动 `rollback`。

use super::ServerPacks;

/// 单次操作或单步推进分配的事务编号，在同一 [`ServerPacks`] 内单调递增。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackTx(pub u64);

/// 一次已调用过 [`super::ServerPack::begin`] 的待决事务。
///
/// 若在调用 [`Self::commit`] 之前被丢弃，析构时会按参与顺序的逆序自动调用各包的
/// [`super::ServerPack::rollback`]，确保包内部私有状态与宿主世界保持一致。
#[must_use = "未调用 commit 的 PendingTx 会在丢弃时自动回滚"]
pub struct PendingTx {
    packs: ServerPacks,
    tx: PackTx,
    participated: Vec<usize>,
    settled: bool,
}

impl PendingTx {
    pub(super) fn new(packs: ServerPacks, tx: PackTx, participated: Vec<usize>) -> Self {
        Self {
            packs,
            tx,
            participated,
            settled: false,
        }
    }

    pub(super) fn empty(packs: ServerPacks) -> Self {
        Self {
            packs,
            tx: PackTx(0),
            participated: Vec::new(),
            settled: true,
        }
    }

    /// 本次事务的编号。
    pub fn tx(&self) -> PackTx {
        self.tx
    }

    /// 按参与顺序正序提交所有已进入事务的包。
    pub fn commit(mut self) {
        if !self.settled {
            self.settled = true;
            self.packs.commit_participated(self.tx, &self.participated);
        }
    }

    /// 按参与顺序逆序回滚所有已进入事务的包。
    pub fn rollback(mut self) {
        if !self.settled {
            self.settled = true;
            self.packs
                .rollback_participated(self.tx, &self.participated);
        }
    }
}

impl Drop for PendingTx {
    fn drop(&mut self) {
        if !self.settled {
            self.settled = true;
            self.packs
                .rollback_participated(self.tx, &self.participated);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{Handled, PackActor, PackWorld, ServerPack};
    use mw_runtime::{ActorPose, PackManifest, ENGINE_VERSION};
    use mw_world::{BlockPos, ChunkPos};
    use std::sync::{Arc, Mutex};

    struct DummyWorld;
    impl PackWorld for DummyWorld {
        fn dimension(&self) -> &str {
            "base:overworld"
        }
        fn block(&self, _at: BlockPos) -> Option<String> {
            None
        }
        fn actor(&self, _id: u64) -> Option<PackActor> {
            None
        }
        fn actors_in_chunk(&self, _chunk: ChunkPos) -> Vec<PackActor> {
            Vec::new()
        }
        fn set_actor_pose(&mut self, _id: u64, _pose: ActorPose) -> Result<(), String> {
            Ok(())
        }
        fn drop_item(&mut self, _key: &str, _count: u32) -> Result<(), String> {
            Ok(())
        }
        fn drop_item_at(&mut self, _at: BlockPos, _key: &str, _count: u32) -> Result<(), String> {
            Ok(())
        }
        fn tell(&mut self, _message: &str) {}
        fn tell_player(&mut self, _player: u64, _message: &str) {}
    }

    type EventLog = Arc<Mutex<Vec<(&'static str, &'static str, u64)>>>;

    struct ProbePack {
        id: &'static str,
        reply: Result<Handled, String>,
        step_reply: Result<(), String>,
        log: EventLog,
    }

    impl ServerPack for ProbePack {
        fn manifest(&self) -> PackManifest {
            PackManifest {
                id: self.id,
                version: ENGINE_VERSION,
                engine_min: ENGINE_VERSION,
                deps: &[],
                conflicts: &[],
                namespaces: &[],
                domains: &[],
            }
        }
        fn begin(&mut self, tx: PackTx) {
            self.log.lock().unwrap().push((self.id, "begin", tx.0));
        }
        fn commit(&mut self, tx: PackTx) {
            self.log.lock().unwrap().push((self.id, "commit", tx.0));
        }
        fn rollback(&mut self, tx: PackTx) {
            self.log.lock().unwrap().push((self.id, "rollback", tx.0));
        }
        fn on_use_block(
            &mut self,
            _world: &mut dyn PackWorld,
            _player: u64,
            _at: BlockPos,
            _face: u8,
        ) -> Result<Handled, String> {
            self.reply.clone()
        }
        fn step(&mut self, _world: &mut dyn PackWorld, _now_ms: u64) -> Result<(), String> {
            self.step_reply.clone()
        }
    }

    #[test]
    fn begin_commit_and_drop_rollback_follow_expected_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let packs = ServerPacks::new(vec![
            Box::new(ProbePack {
                id: "a",
                reply: Ok(Handled::Ignored),
                step_reply: Ok(()),
                log: Arc::clone(&log),
            }),
            Box::new(ProbePack {
                id: "b",
                reply: Ok(Handled::Consumed),
                step_reply: Err("boom".into()),
                log: Arc::clone(&log),
            }),
        ]);
        let mut w = DummyWorld;

        let (handled, tx) = packs
            .use_block(&mut w, 1, BlockPos::new(0, 0, 0), 0)
            .unwrap();
        assert_eq!(handled, Handled::Consumed);
        tx.commit();
        assert_eq!(
            *log.lock().unwrap(),
            [
                ("a", "begin", 1),
                ("b", "begin", 1),
                ("a", "commit", 1),
                ("b", "commit", 1),
            ]
        );

        log.lock().unwrap().clear();
        let (_, pending) = packs
            .use_block(&mut w, 1, BlockPos::new(0, 0, 0), 0)
            .unwrap();
        drop(pending);
        assert_eq!(
            *log.lock().unwrap(),
            [
                ("a", "begin", 2),
                ("b", "begin", 2),
                ("b", "rollback", 2),
                ("a", "rollback", 2),
            ]
        );
    }

    #[test]
    fn error_rolls_back_earlier_ignored_pack_and_step_supports_tx() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let packs = ServerPacks::new(vec![
            Box::new(ProbePack {
                id: "a",
                reply: Ok(Handled::Ignored),
                step_reply: Ok(()),
                log: Arc::clone(&log),
            }),
            Box::new(ProbePack {
                id: "b",
                reply: Err("nope".into()),
                step_reply: Err("step fail".into()),
                log: Arc::clone(&log),
            }),
        ]);
        let mut w = DummyWorld;

        let err = packs
            .use_block(&mut w, 1, BlockPos::new(0, 0, 0), 0)
            .err()
            .unwrap();
        assert_eq!(err, "nope");
        assert_eq!(
            *log.lock().unwrap(),
            [
                ("a", "begin", 1),
                ("b", "begin", 1),
                ("b", "rollback", 1),
                ("a", "rollback", 1),
            ]
        );

        log.lock().unwrap().clear();
        let tx = packs.step(0, &mut w, 50).unwrap();
        tx.commit();
        let tx = packs.step(0, &mut w, 100).unwrap();
        drop(tx);
        assert!(packs.step(1, &mut w, 100).is_err());
        assert_eq!(
            *log.lock().unwrap(),
            [
                ("a", "begin", 2),
                ("a", "commit", 2),
                ("a", "begin", 3),
                ("a", "rollback", 3),
                ("b", "begin", 4),
                ("b", "rollback", 4),
            ]
        );
    }
}
