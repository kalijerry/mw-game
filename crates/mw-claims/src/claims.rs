//! 领地圈占、退领、权限校验与敌对生成查询。

use crate::{
    minimum, Action, ClaimError, ClaimError::*, ClaimRect, Col, DenyReason, PlayerId, Registry,
    TeamId, Tier, Verdict, BASE_QUOTA,
};
use mw_world::{coord, BlockPos, CHUNK_SIZE};
impl Registry {
    /// 返回队伍当前 `(已用区块数, 额度上限)`；队伍不存在时返回 `(0, 0)`。
    pub fn quota(&self, t: TeamId) -> (u32, u32) {
        self.teams.get(&t).map_or((0, 0), |team| {
            (team.used, team.members.saturating_mul(BASE_QUOTA))
        })
    }
    fn member(&self, p: PlayerId) -> Result<TeamId, ClaimError> {
        match self.players.get(&p) {
            Some(&(t, Tier::Member)) => Ok(t),
            Some(_) => Err(NotOwner),
            None => Err(NotInTeam),
        }
    }
    /// 为操作者所属队伍圈占单个区块列。
    pub fn claim(&mut self, by: PlayerId, c: Col) -> Result<(), ClaimError> {
        self.claim_rect(by, c, c).map(|_| ())
    }
    /// 按闭区间矩形批量圈占区块列，返回新占领的区块数。
    pub fn claim_rect(&mut self, by: PlayerId, a: Col, b: Col) -> Result<u32, ClaimError> {
        let id = self.member(by)?;
        let (used, cap) = self.quota(id);
        let over = OverQuota { used, cap };
        // A rectangle larger than the entire quota cannot fit even if it
        // overlaps every existing claim. Reject before enumerating its cells.
        let width = u128::from(a.x.abs_diff(b.x)) + 1;
        let depth = u128::from(a.z.abs_diff(b.z)) + 1;
        if used > cap || width.saturating_mul(depth) > u128::from(cap) {
            return Err(over);
        }
        let cols = || {
            (a.x.min(b.x)..=a.x.max(b.x))
                .flat_map(|x| (a.z.min(b.z)..=a.z.max(b.z)).map(move |z| Col { x, z }))
        };
        let mut new = 0;
        for c in cols() {
            match self.claims.get(&c) {
                Some(&other) if other != id => return Err(Taken { by: other }),
                None => new += 1,
                _ => {}
            }
        }
        if new > cap - used {
            return Err(over);
        }
        if new > 0 {
            self.teams.get_mut(&id).ok_or(NotInTeam)?.used += new;
            for c in cols() {
                self.claims.insert(c, id);
            }
        }
        Ok(new)
    }
    /// 释放操作者所属队伍占领的单个区块列。
    pub fn unclaim(&mut self, by: PlayerId, c: Col) -> Result<(), ClaimError> {
        let id = self.member(by)?;
        if self.claims.get(&c) != Some(&id) {
            return Err(NotOwner);
        }
        self.teams.get_mut(&id).ok_or(NotInTeam)?.used -= 1;
        self.claims.remove(&c);
        Ok(())
    }
    /// 返回方块坐标所在领地的队伍编号；无主时返回 `None`。
    pub fn owner_at(&self, p: BlockPos) -> Option<TeamId> {
        self.claims.get(&Col::of(p)).copied()
    }
    /// 校验玩家在方块坐标处执行指定操作的权限。
    pub fn check(&self, who: PlayerId, p: BlockPos, a: Action) -> Verdict {
        let Some(id) = self.owner_at(p) else {
            return Verdict::Allow;
        };
        let have = match self.players.get(&who) {
            Some(&(t, tier)) if t == id => tier,
            _ => Tier::Other,
        };
        let need = if a == Action::UseItem {
            self.teams[&id].flags.use_item_min
        } else {
            minimum(a)
        };
        if have >= need {
            Verdict::Allow
        } else {
            Verdict::Deny(DenyReason::NeedTier { have, need })
        }
    }
    /// 判断玩家是否可在边界方块坐标处放置方块。
    pub fn can_place_boundary(&self, who: PlayerId, p: BlockPos) -> bool {
        self.check(who, p, Action::Place) == Verdict::Allow
    }
    /// 判断方块坐标处是否允许生成敌对生物。
    pub fn hostile_spawn_allowed(&self, p: BlockPos) -> bool {
        self.owner_at(p)
            .is_none_or(|id| !self.teams[&id].flags.no_hostile_spawn)
    }
    /// Returns claimed chunk rectangles visible to `viewer`: own team and public claims only.
    pub fn visible_claims(&self, viewer: PlayerId) -> Vec<ClaimRect> {
        let mine = self.team_of(viewer);
        self.claims
            .iter()
            .filter_map(|(&col, &id)| {
                let team = self.teams.get(&id)?;
                (mine == Some(id) || team.flags.public).then(|| ClaimRect {
                    x: col.x.saturating_mul(coord(CHUNK_SIZE)),
                    z: col.z.saturating_mul(coord(CHUNK_SIZE)),
                    w: CHUNK_SIZE,
                    h: CHUNK_SIZE,
                    name: team.name.clone(),
                })
            })
            .collect()
    }
    /// Returns all claims paired with `(team_id, is_public)` for read-only gateway projection.
    pub fn all_claims(&self) -> Vec<(TeamId, bool, ClaimRect)> {
        self.claims
            .iter()
            .filter_map(|(&col, &id)| {
                let team = self.teams.get(&id)?;
                Some((
                    id,
                    team.flags.public,
                    ClaimRect {
                        x: col.x.saturating_mul(coord(CHUNK_SIZE)),
                        z: col.z.saturating_mul(coord(CHUNK_SIZE)),
                        w: CHUNK_SIZE,
                        h: CHUNK_SIZE,
                        name: team.name.clone(),
                    },
                ))
            })
            .collect()
    }
}
