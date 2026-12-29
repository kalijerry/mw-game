//! 从 `blast` 拆出：`step_blast`、`arm_charges`、`advance_blast` 等。

use super::*;

impl AuthorityState {
    /// 把各份爆炸推进到世界时钟：写地形、散掉落、结算伤害。
    pub(super) fn step_blast(&mut self) -> Result<()> {
        if !self.server.srv_world.gamerules.tnt_explodes {
            self.dim.wildlife.blast.groups.clear();
            return Ok(());
        }
        let now = self.world.now_ms();
        let (grants, access) = (&self.grants, self.grants.blast_access());
        let groups = &mut self.dim.wildlife.blast.groups;
        groups.retain(|owner, group| {
            let may = match (access, owner) {
                (BlastAccess::Off, _) | (BlastAccess::Admins, Owner::Signal) => false,
                (BlastAccess::Admins, Owner::Player(p)) => grants.is_admin(*p),
                (BlastAccess::Everyone, _) => true,
            };
            may && !group.state.is_idle()
        });
        if groups.is_empty() {
            return Ok(());
        }
        let recheck = now % SIGNAL_RECHECK_MS < u64::from(self.dim.world.tick_ms());
        for (owner, group) in groups.iter_mut() {
            if recheck || *owner != Owner::Signal {
                group.permits.get_mut().clear();
            }
        }
        let mut turn: Vec<Owner> = groups.keys().copied().collect();
        let first = (now / u64::from(self.world.tick_ms().max(1))) as usize % turn.len();
        turn.rotate_left(first);
        let mut busy = 0;
        for owner in turn {
            let group = self.wildlife.blast.groups.get_mut(&owner);
            let state = &mut group.context("blast group")?.state;
            if state.is_busy() {
                busy += 1;
                if busy > BUSY_PER_STEP {
                    state.skip_to(now);
                    continue;
                }
            }
            self.advance_blast(owner, now)?;
        }
        self.settle_blast()
    }

    /// 马上要炸的炸药换成点着的样子。
    pub(super) fn arm_charges(&mut self, armed: &[Pos]) -> Result<()> {
        if armed.is_empty() {
            return Ok(());
        }
        let blocks = self.physics_blocks()?;
        let (Some(plain), Some(lit)) =
            (blocks.lookup(CHARGE_BLOCK), blocks.lookup(CHARGE_LIT_BLOCK))
        else {
            return Ok(());
        };
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let cells = Cells {
            terrain,
            blocks: &blocks,
        };
        let still = |p: &&Pos| cells.block(**p) == Some(plain);
        let sets: Vec<_> = armed.iter().filter(still).map(|&p| (p, lit)).collect();
        if !sets.is_empty() {
            self.land_bulk(&group(&sets))?;
        }
        Ok(())
    }

    pub(super) fn advance_blast(&mut self, owner: Owner, now: u64) -> Result<()> {
        for blown in self.with_ground(owner, |state, ground| state.advance(ground, now))? {
            let known = self.wildlife.blast.known.clone().context("blast rules")?;
            let (air, spoils) = self.with_ground(owner, |_, ground| {
                let item = |b: BlockId| known.loot.get(b.0 as usize).copied().flatten();
                ground.rules.wreck(&blown, |p| ground.block(p), item)
            })?;
            let sets: Vec<_> = air.into_iter().map(|p| (p, AIR)).collect();
            self.arm_charges(&blown.armed)?;
            if sets.is_empty() || !self.land_bulk(&group(&sets))? {
                continue;
            }
            let owner_id = match owner {
                Owner::Player(p) => p.0,
                Owner::Signal => 0,
            };
            for &(pos, _) in sets
                .iter()
                .take(crate::authority::service::inspect::MAX_BATCH_RECORD)
            {
                self.debug.inspect_log.record(
                    now,
                    mw_optrace::history::HistoryTarget::Block(pos),
                    mw_optrace::history::ChangeCause::Blast { owner: owner_id },
                    "blast -> air",
                );
            }
            self.flood_crater(&sets)?;
            for (pos, item, count) in spoils.piles(|_| PILE) {
                self.land_spoil(pos, item, count)?;
            }
        }
        Ok(())
    }

    /// 散落一堆，场内掉落已满就算炸碎了。
    pub(in crate::authority) fn land_spoil(
        &mut self,
        pos: Pos,
        item: u32,
        count: u32,
    ) -> Result<()> {
        self.land_spoil_as(writers::BLAST, pos, (item, count))
    }

    /// 同 [`Self::land_spoil`]，写者由调用方给出。
    pub(in crate::authority) fn land_spoil_as(
        &mut self,
        writer: u64,
        pos: Pos,
        pile: (u32, u32),
    ) -> Result<()> {
        let drops = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
        if drops.is_some_and(|(_, s)| s.drop_count < DROP_CAP) {
            self.land_scatter(writer, pos, pile)?;
        }
        Ok(())
    }
}
