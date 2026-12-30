//! 队伍创建、成员管理、权限调整与领地开关配置。

use crate::{Flags, PlayerId, Registry, Team, TeamError, TeamError::*, TeamId, Tier};
impl Registry {
    /// 创建空的队伍与领地注册表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 返回玩家当前所属的队伍编号。
    pub fn team_of(&self, p: PlayerId) -> Option<TeamId> {
        self.players.get(&p).map(|v| v.0)
    }
    fn managed(&self, by: PlayerId) -> Result<TeamId, TeamError> {
        let t = self.team_of(by).ok_or(NotOwner)?;
        if self.teams[&t].owner != by {
            return Err(NotOwner);
        }
        Ok(t)
    }
    /// 创建新队伍并设 `owner` 为拥有者，返回新队伍编号。
    pub fn create_team(&mut self, owner: PlayerId, name: &str) -> Result<TeamId, TeamError> {
        if self.players.contains_key(&owner) {
            return Err(AlreadyInTeam);
        }
        let t = self.last.checked_add(1).ok_or(Exhausted)?;
        self.last = t;
        self.players.insert(owner, (t, Tier::Member));
        self.teams.insert(
            t,
            Team {
                owner,
                name: name.into(),
                flags: Flags::default(),
                members: 1,
                used: 0,
            },
        );
        Ok(t)
    }
    /// 由拥有者邀请未入队的玩家以指定非 `Other` 档位加入队伍。
    pub fn invite(&mut self, by: PlayerId, who: PlayerId, tier: Tier) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        if tier == Tier::Other {
            return Err(InvalidTier);
        }
        if self.players.contains_key(&who) {
            return Err(AlreadyInTeam);
        }
        if tier == Tier::Member {
            let team = self.teams.get_mut(&id).ok_or(NoSuchTeam)?;
            team.members = team.members.checked_add(1).ok_or(Exhausted)?;
        }
        self.players.insert(who, (id, tier));
        Ok(())
    }
    /// 在目标队伍开启自由加入时以正式成员身份入队。
    pub fn join(&mut self, who: PlayerId, id: TeamId) -> Result<(), TeamError> {
        let team = self.teams.get(&id).ok_or(NoSuchTeam)?;
        if !team.flags.free_join {
            return Err(Closed);
        }
        self.invite(team.owner, who, Tier::Member)
    }
    /// 由拥有者调整非拥有者成员的权限档位。
    pub fn set_tier(&mut self, by: PlayerId, who: PlayerId, tier: Tier) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        if by == who {
            return Err(IsOwner);
        }
        if tier == Tier::Other {
            return Err(InvalidTier);
        }
        let (t, old) = self.players.get_mut(&who).ok_or(NotMember)?;
        if id != *t {
            return Err(NotMember);
        }
        if *old != tier {
            let team = self.teams.get_mut(t).ok_or(NoSuchTeam)?;
            team.members = if tier == Tier::Member {
                team.members.checked_add(1).ok_or(Exhausted)?
            } else {
                team.members - 1
            };
            *old = tier;
        }
        Ok(())
    }
    /// 移出成员或由成员主动离队；不能移除队伍拥有者。
    pub fn remove(&mut self, by: PlayerId, who: PlayerId) -> Result<(), TeamError> {
        let (t, tier) = *self.players.get(&who).ok_or(NotMember)?;
        let team = self.teams.get_mut(&t).ok_or(NoSuchTeam)?;
        if by != who && by != team.owner {
            return Err(NotOwner);
        }
        if who == team.owner {
            return Err(IsOwner);
        }
        if tier == Tier::Member {
            team.members -= 1
        }
        self.players.remove(&who);
        Ok(())
    }
    /// 由拥有者解散队伍，同时清除成员归属与全部领地。
    pub fn disband(&mut self, by: PlayerId) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        self.claims.retain(|_, t| *t != id);
        self.players.retain(|_, (t, _)| *t != id);
        self.teams.remove(&id);
        Ok(())
    }
    /// 由拥有者更新本队领地的策略开关。
    pub fn set_flags(&mut self, by: PlayerId, f: Flags) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        self.teams.get_mut(&id).ok_or(NoSuchTeam)?.flags = f;
        Ok(())
    }
    /// 返回队伍当前的领地策略开关。
    pub fn flags(&self, t: TeamId) -> Option<Flags> {
        self.teams.get(&t).map(|team| team.flags)
    }
    /// Returns the team's display name if it exists.
    pub fn team_name(&self, t: TeamId) -> Option<&str> {
        self.teams.get(&t).map(|team| team.name.as_str())
    }
    /// Returns the team's owner if the team exists.
    pub fn owner_of(&self, t: TeamId) -> Option<PlayerId> {
        self.teams.get(&t).map(|team| team.owner)
    }
    /// Returns the team's players and their tiers in ascending player order.
    pub fn roster(&self, t: TeamId) -> Vec<(PlayerId, Tier)> {
        let all = self.players.iter();
        all.filter(|(_, (id, _))| *id == t)
            .map(|(&p, &(_, tier))| (p, tier))
            .collect()
    }
    /// Returns every `(player_id, team_id)` membership pair in ascending player order.
    pub fn memberships(&self) -> Vec<(PlayerId, TeamId)> {
        self.players.iter().map(|(&p, &(t, _))| (p, t)).collect()
    }
}
