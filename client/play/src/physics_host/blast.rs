//! 单机的爆炸宿主：引信、连锁与冲击波由 `mw-mod-blast` 独占，本文件只做接线。
//!
//! - 时间：与物理同一个钩子，整数游戏毫秒交给 [`BlastState::advance`]，结果与帧率无关。
//! - 写格子：每步炸掉的格子按当下的方块核对一遍（有状态的、刚换成别的方块的都不动），
//!   再按区块成批写进世界，光照与网格各区块只重建一次。
//! - 掉落：只留一部分并合成几堆，见 [`Spoils`]；创造模式不掉落。
//! - 伤害：推进之后按玩家和生物所在格子的波强度结算一次，墙后绕不到的地方不受伤。
//! - 存档：状态域 [`BLAST_DOMAIN`] 每个维度各一份，炸到一半存档也接得上。停放的维度不推进。

use crate::pack_ctx::PackEvent;
use crate::production::Frame;
use crate::survival::Mode;
use crate::VoxelGame;
use glam::Vec3;
use mw_mod_actors::ActorsRead;
use mw_mod_blast::{
    decode_v1, encode_v1, BlastRead, BlastState, Cell, ChunkCells, Exposure, Hit, Pos, Rules,
    CHARGE_BLOCK, CHARGE_LIT_BLOCK, HAND_FUSE_MS,
};
use mw_player::{Hit as Target, UseAction};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_vitals::DamageSource;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos, Registry, World, AIR,
};
use std::collections::BTreeMap;

/// 单机存档里爆炸状态的域名，存储域名不许冒号。
pub(crate) const BLAST_DOMAIN: &str = "base_blast";

/// 一个维度实例的爆炸状态。
#[derive(Default)]
pub(crate) struct Blast {
    state: BlastState,
    /// 按方块编号查的阻力与去向，首次用到时建。
    rules: Rules,
    player: Exposure,
    actors: BTreeMap<u64, Exposure>,
    /// 这一帧挨炸的生物，下一帧随玩法包推进一起广播，由管着它们生命的包结算。
    pub(crate) struck: Vec<PackEvent>,
}

struct Ground<'a> {
    world: &'a World,
    rules: &'a Rules,
}

impl BlastRead for Ground<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let block = self.world.block(BlockPos::new(p[0], p[1], p[2]))?;
        Some(self.rules.cell(block))
    }

    fn chunk(&self, c: Pos, out: &mut ChunkCells) -> bool {
        let Some(chunk) = self.world.chunk(ChunkPos::new(c[0], c[1], c[2])) else {
            return false;
        };
        for ((_, block), cell) in chunk.iter().zip(out.iter_mut()) {
            *cell = self.rules.cell(block);
        }
        true
    }
}

fn rules(reg: &Registry) -> Rules {
    let mut plain = Registry::new();
    let known = mw_worldgen::Palette::register(&mut plain)
        .and_then(|_| mw_sandbox::blocks::register_basic_blocks(&mut plain))
        .and_then(|_| mw_sandbox::doors::register_door_blocks(&mut plain));
    if let Err(e) = known {
        eprintln!("爆炸查表建不全，认不出的方块按炸不坏处理：{e}");
    }
    Rules::new(reg, |name| plain.lookup(name).is_some())
}

impl Blast {
    pub(crate) fn fresh(now_ms: u64) -> Self {
        Self {
            state: BlastState::at(now_ms),
            ..Self::default()
        }
    }

    /// 读本维度的状态。读不出时从空状态开始：没炸完的部分就此停下，不拒绝开档。
    pub(crate) fn open(bytes: Option<Vec<u8>>, now_ms: u64) -> Self {
        let mut blast = Self::fresh(now_ms);
        match bytes.as_deref().map(decode_v1) {
            Some(Ok(mut state)) => {
                state.skip_to(now_ms);
                blast.state = state;
            }
            Some(Err(e)) => eprintln!("存档里的爆炸状态读不出，已跳过：{e}"),
            None => {}
        }
        blast
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        store
            .write_state(BLAST_DOMAIN, &encode_v1(&self.state))
            .map_err(|e| e.to_string())
    }

    /// 点燃一批炸药，见 [`BlastState::ignite`]。
    fn ignite(&mut self, world: &World, reg: &Registry, sites: &[Pos], fuse_ms: u64) -> usize {
        self.prepare(reg);
        let ground = Ground {
            world,
            rules: &self.rules,
        };
        self.state.ignite(&ground, sites, fuse_ms)
    }

    fn prepare(&mut self, reg: &Registry) {
        if self.rules.len() != reg.len() {
            self.rules = rules(reg);
        }
    }
}

impl Frame<'_> {
    /// 把爆炸推进到 `time.to`，写进世界并留下掉落。返回这一帧有没有炸到东西。
    pub(crate) fn blast(&mut self, time: Interval) -> bool {
        let blast = &mut self.physics.blast;
        blast.state.skip_to(time.from);
        blast.prepare(self.registry);
        let mut any = false;
        let ground = Ground {
            world: self.streamer.world(),
            rules: &blast.rules,
        };
        let steps = blast.state.advance(&ground, time.to);
        self.times.lap("blast.wave");
        let survival = self.survival.as_ref();
        let drops = survival.is_some_and(|s| s.mode == Mode::Survival);
        for blown in steps {
            any = true;
            let world = self.streamer.world_mut();
            let (air, spoils) = blast.rules.wreck(
                &blown,
                |p| world.block(BlockPos::new(p[0], p[1], p[2])),
                |b| self.bindings.drop_of(b).filter(|_| drops).map(|i| i.0),
            );
            let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
            for p in air {
                let at = BlockPos::new(p[0], p[1], p[2]);
                edits.entry(at.chunk()).or_default().push((at.local(), AIR));
            }
            for (chunk, cells) in edits {
                world.edit_chunk(chunk, &cells, self.registry);
            }
            if let Some(s) = survival.filter(|_| drops) {
                let max = |item| crate::dropped::max_stack_or(s.items, item);
                for (p, item, count) in spoils.piles(max) {
                    self.drops.push(crate::dropped::Dropped {
                        pos: BlockPos::new(p[0], p[1], p[2]),
                        items: vec![(item, count)],
                        fluids: Vec::new(),
                    });
                }
            }
        }
        any
    }
}

/// 被推开的速度，单位米每秒；总带一点向上，贴地也推得动。
fn shove(hit: Hit) -> Vec3 {
    let dir = Vec3::from_array(hit.push.map(|v| v as f32)).normalize_or_zero();
    let speed = (f32::from(hit.force) / 6.0).min(18.0);
    (dir + Vec3::Y * 0.35).normalize_or_zero() * speed
}

impl VoxelGame {
    /// 手持火把对着炸药时给出那一格，不论引信是否已经在烧。
    fn torched_charge(&self, target: Option<Target>, held: Option<BlockId>) -> Option<BlockPos> {
        let name = |id| self.registry.def(id).map(|d| d.name.as_str());
        let torch = held.and_then(name)?.starts_with("base:torch");
        let [x, y, z] = target.filter(|_| torch)?.cell.to_array();
        let at = BlockPos::new(x, y, z);
        let block = name(self.dim.streamer.world().block(at)?)?;
        [CHARGE_BLOCK, CHARGE_LIT_BLOCK]
            .contains(&block)
            .then_some(at)
    }

    /// 手持火把点在炸药上：点着引信，炸药换成发光的样子。返回这次右键是否用掉了；
    /// 已经点着的再点一次没有作用，也不把火把插上去。
    pub(crate) fn light_charge(&mut self, target: Option<Target>, held: Option<BlockId>) -> bool {
        let Some(at) = self.torched_charge(target, held) else {
            return false;
        };
        if self.ignite_charges(&[[at.x, at.y, at.z]], HAND_FUSE_MS) > 0 {
            if let Some(lit) = self.registry.lookup(CHARGE_LIT_BLOCK) {
                self.dim.streamer.world_mut().set_block(at, lit);
            }
        }
        true
    }

    /// 联机时的同一个动作：请服务端点燃，本机不预测。
    pub(crate) fn pick_remote_light(
        &mut self,
        action: Option<UseAction>,
        target: Option<Target>,
        held: Option<BlockId>,
    ) -> bool {
        let place = matches!(action, Some(UseAction::Place(_)));
        let Some(at) = self.torched_charge(target, held).filter(|_| place) else {
            return false;
        };
        self.push_remote_use(crate::remote::RemoteCmd::Interact {
            pos: [at.x, at.y, at.z],
        });
        true
    }

    /// 点燃这些位置上的炸药，`fuse_ms` 游戏毫秒后起爆，返回新点着的个数。
    /// 不是炸药或已经点着的位置忽略。信号电路与管理工具走这里，一次可以传上万个。
    pub fn ignite_charges(&mut self, sites: &[[i32; 3]], fuse_ms: u64) -> usize {
        let world = self.dim.streamer.world();
        let blast = &mut self.dim.physics.blast;
        blast.ignite(world, &self.registry, sites, fuse_ms)
    }

    /// 还有没有点着的炸药或没传完的冲击波。
    pub fn blast_active(&self) -> bool {
        !self.dim.physics.blast.state.is_idle()
    }

    /// 推进之后结算：先是玩法包排入的伤害，再是冲击波对玩家和生物的伤害与推力。
    pub(crate) fn settle_damage(&mut self, pending: Vec<(DamageSource, u32)>) {
        for (source, amount) in pending {
            self.apply_damage(source, amount);
        }
        let blast = &mut self.dim.physics.blast;
        let body = self.player.body.pos + Vec3::Y * 0.9;
        let cell = body.floor().as_ivec3().to_array();
        let hit = blast.state.expose(&mut blast.player, cell);
        if blast.state.is_idle() {
            blast.actors.clear();
        }
        blast.struck.clear();
        for rec in self.dim.actors.domain.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let seen = blast.actors.entry(rec.id).or_default();
            if let Some(hit) = blast.state.expose(seen, at).filter(|h| h.damage() > 0) {
                blast.struck.push(PackEvent::Blasted {
                    actor_id: rec.id,
                    damage: hit.damage(),
                });
            }
        }
        if let Some(hit) = hit {
            self.player.body.vel += shove(hit);
            if hit.damage() > 0 {
                self.apply_damage(DamageSource::Explosion, hit.damage());
            }
        }
    }
}
