//! 创造模式的整座搭建：不要工程仓、不派飞行机、不扣料，每个步长直接放一大批，
//! 没载入的区块自己装上。逐格核对与写入沿用按图搭建那一套。

use super::*;
use crate::authority::wildlife::crew::Stock;
use mw_mod_player::Mode;
use mw_world::ChunkPos;

/// 一个步长最多放的格数，十万格约两秒放完。
const BATCH: usize = 4096;
/// 一个步长最多装载的区块数，免得读盘和生成拖住服务端。
const LOADS: usize = 24;
/// 一格也放不下时隔多少步长再试。
const RETRY: u32 = 10;
/// 连续几次放不下就告诉玩家。
const STUCK: u32 = 4;

/// 一名玩家正在整座放下的清单。
pub(in crate::authority::wildlife::crew) struct Instant {
    post: [Coord; 3],
    build: Option<Build>,
    /// 存档里读出、还没对上方块表的队列字节。
    saved: Vec<u8>,
    wait: u32,
    idle: u32,
}

impl Instant {
    pub(in crate::authority::wildlife::crew) fn saved(post: [Coord; 3], saved: Vec<u8>) -> Self {
        Self {
            post,
            build: None,
            saved,
            wait: 0,
            idle: 0,
        }
    }

    /// 存盘用：控制器位置与队列字节。
    pub(in crate::authority::wildlife::crew) fn encode(&self) -> ([Coord; 3], Vec<u8>) {
        let bytes = self.build.as_ref().map(Build::encode);
        (self.post, bytes.unwrap_or_else(|| self.saved.clone()))
    }

    pub(in crate::authority::wildlife::crew) fn remaining(&self) -> usize {
        self.build.as_ref().map_or(0, Build::remaining)
    }
}

impl AuthorityState {
    /// 整座直接放下，顶掉没搭完的上一座。权限与创造模式由调用方核对。
    pub(in crate::authority) fn crew_instant(
        &mut self,
        player: PlayerId,
        post: [Coord; 3],
        plan: BuildPlan,
    ) -> Result<()> {
        let build = Build::new(post, plan, &self.crew_ground()?);
        let work = self.wildlife.crews.works.entry(player).or_default();
        (work.build, work.saved) = (None, None);
        work.instant = build.map(|build| Instant {
            build: Some(build),
            ..Instant::saved(post, Vec::new())
        });
        Ok(())
    }

    /// 推进一个步长；做完、读不出或下令者已不是创造模式时清空 `slot`。
    pub(in crate::authority::wildlife::crew) fn step_instant(
        &mut self,
        player: PlayerId,
        slot: &mut Option<Instant>,
        ground: &Ground,
    ) -> Result<()> {
        let Some(job) = slot else {
            return Ok(());
        };
        if job.build.is_none() {
            job.build = Build::revive(job.post, &job.saved, ground);
        }
        let core = self.players.core(player);
        let survival = core.is_some_and(|c| c.mode != Mode::Creative);
        let Some(build) = job.build.as_mut() else {
            *slot = None;
            return Ok(());
        };
        if survival {
            let left = build.remaining();
            *slot = None;
            let text = format!("已离开创造模式，剩下的 {left} 格不再放");
            self.online.chat.tell(player, text)?;
            return Ok(());
        }
        if job.wait > 0 {
            job.wait -= 1;
            return Ok(());
        }
        let loaded = self.load_ahead(build)?;
        let before = build.remaining();
        self.place_batch(player, job.post, build, ground)?;
        let left = build.remaining();
        if left == 0 {
            *slot = None;
            self.free_walled()?;
            self.online.chat.tell(player, "搭建完成".into())?;
        } else if left < before || loaded > 0 {
            job.idle = 0;
        } else if left <= BATCH {
            job.wait = RETRY;
            job.idle = job.idle.saturating_add(1);
            if job.idle == STUCK {
                self.free_walled()?;
                let text = format!("还有 {left} 格被占住或站着人，让开后自动补上");
                self.online.chat.tell(player, text)?;
            }
        }
        Ok(())
    }

    fn free_walled(&mut self) -> Result<()> {
        for player in self.unwall(&self.people_here()) {
            self.online
                .chat
                .tell(player, "你被围住了，已挪到旁边的空处".into())?;
        }
        Ok(())
    }

    /// 把下一批要用到、还没载入的区块装上，返回装上的个数。
    fn load_ahead(&mut self, build: &Build) -> Result<usize> {
        let mut missing: Vec<ChunkPos> = Vec::new();
        for pos in build.queue.upcoming(build.job).take(BATCH) {
            let chunk = pos.chunk();
            if missing.last() != Some(&chunk)
                && !missing.contains(&chunk)
                && !self.is_resident(chunk)
            {
                missing.push(chunk);
                if missing.len() == LOADS {
                    break;
                }
            }
        }
        if missing.is_empty() || !self.has_chunk_loader() {
            return Ok(0);
        }
        self.ensure_resident_many(&missing, |_, _| {})
    }

    fn place_batch(
        &mut self,
        player: PlayerId,
        post: [Coord; 3],
        build: &mut Build,
        ground: &Ground,
    ) -> Result<()> {
        let stock = Stock {
            depot: post,
            material: None,
            free: true,
        };
        let mut yard = Yard::new(self, player, stock, ground, None);
        let mut free = Reserve {
            st: yard.st,
            left: None,
        };
        let view = yard.view();
        let (batch, _) = build.queue.claim(build.job, &view, &mut free, BATCH, BATCH);
        drop(view);
        if let Some(batch) = batch {
            yard.unload(build, batch.id);
        }
        yard.finish()
    }
}
