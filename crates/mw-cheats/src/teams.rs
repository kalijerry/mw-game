//! 队伍（`/team`）规则、成员归属、前后缀与同队判定。
//!
//! 本模块维护单成员至多属于一个队伍的不变量，使用 `BTreeMap`/`BTreeSet` 保证确定性顺序。
//! 友伤开关、同队隐身可见与碰撞规则判定均为纯函数，不依赖世界或网络状态。

mod types;

pub use types::{CollisionRule, TeamColor, TeamError, TeamInfo, MAX_TEAM_NAME_LEN};

use std::collections::BTreeMap;
use types::validate_ident;

/// 队伍注册表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamRegistry {
    teams: BTreeMap<String, TeamInfo>,
    membership: BTreeMap<String, String>,
}

impl TeamRegistry {
    /// 创建空队伍注册表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建新队伍；重名或非法名称报错。
    pub fn create(&mut self, name: &str) -> Result<&mut TeamInfo, TeamError> {
        validate_ident(name, "team")?;
        if self.teams.contains_key(name) {
            return Err(TeamError(format!("team already exists: {name}")));
        }
        self.teams
            .insert(name.to_owned(), TeamInfo::new(name.to_owned()));
        Ok(self.teams.get_mut(name).expect("just inserted"))
    }

    /// 删除队伍并清除其全部成员归属。
    pub fn remove(&mut self, name: &str) -> Result<TeamInfo, TeamError> {
        let removed = self
            .teams
            .remove(name)
            .ok_or_else(|| TeamError(format!("unknown team: {name}")))?;
        for member in &removed.members {
            self.membership.remove(member);
        }
        Ok(removed)
    }

    /// 查询队伍（只读）。
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&TeamInfo> {
        self.teams.get(name)
    }

    /// 查询队伍（可写）。
    #[must_use]
    pub fn get_mut(&mut self, name: &str) -> Option<&mut TeamInfo> {
        self.teams.get_mut(name)
    }

    /// 按字典序遍历队伍名。
    pub fn team_names(&self) -> impl Iterator<Item = &str> {
        self.teams.keys().map(String::as_str)
    }

    /// 查询成员所属队伍名。
    #[must_use]
    pub fn team_of(&self, member: &str) -> Option<&str> {
        self.membership.get(member).map(String::as_str)
    }

    /// 将成员加入指定队伍；若成员原本在其他队伍，会先退出原队伍。
    pub fn join(&mut self, team: &str, member: &str) -> Result<(), TeamError> {
        validate_ident(member, "member")?;
        if !self.teams.contains_key(team) {
            return Err(TeamError(format!("unknown team: {team}")));
        }
        if let Some(prev) = self.membership.get(member).cloned() {
            if prev == team {
                return Ok(());
            }
            if let Some(old_team) = self.teams.get_mut(&prev) {
                old_team.members.remove(member);
            }
        }
        self.teams
            .get_mut(team)
            .expect("checked exists")
            .members
            .insert(member.to_owned());
        self.membership.insert(member.to_owned(), team.to_owned());
        Ok(())
    }

    /// 让成员退出当前所在队伍，返回退出的队伍名。
    pub fn leave(&mut self, member: &str) -> Option<String> {
        let prev = self.membership.remove(member)?;
        if let Some(team) = self.teams.get_mut(&prev) {
            team.members.remove(member);
        }
        Some(prev)
    }

    /// 判断两个成员是否同属一个队伍。
    #[must_use]
    pub fn same_team(&self, a: &str, b: &str) -> bool {
        match (self.team_of(a), self.team_of(b)) {
            (Some(ta), Some(tb)) => ta == tb,
            _ => false,
        }
    }

    /// 判断攻击者能否对目标造成伤害（仅当同队且关闭友伤时返回 `false`）。
    #[must_use]
    pub fn can_friendly_damage(&self, attacker: &str, target: &str) -> bool {
        if let Some(team_name) = self.team_of(attacker) {
            if self.team_of(target) == Some(team_name) {
                return self
                    .teams
                    .get(team_name)
                    .is_none_or(|team| team.friendly_fire);
            }
        }
        true
    }

    /// 判断观察者能否看见同队隐身目标。
    #[must_use]
    pub fn can_see_invisible(&self, viewer: &str, target: &str) -> bool {
        if let Some(team_name) = self.team_of(viewer) {
            if self.team_of(target) == Some(team_name) {
                return self
                    .teams
                    .get(team_name)
                    .is_some_and(|team| team.see_friendly_invisibles);
            }
        }
        false
    }

    /// 根据双方队伍的碰撞规则判断二者之间是否发生推挤碰撞。
    #[must_use]
    pub fn effective_collision(&self, a: &str, b: &str) -> bool {
        let ta = self.team_of(a).and_then(|n| self.teams.get(n));
        let tb = self.team_of(b).and_then(|n| self.teams.get(n));
        let same = matches!((ta, tb), (Some(x), Some(y)) if x.name == y.name);
        allows_collision(ta.map(|t| t.collision_rule), same)
            && allows_collision(tb.map(|t| t.collision_rule), same)
    }
}

fn allows_collision(rule: Option<CollisionRule>, same_team: bool) -> bool {
    match rule.unwrap_or(CollisionRule::Always) {
        CollisionRule::Always => true,
        CollisionRule::Never => false,
        CollisionRule::PushOtherTeams => !same_team,
        CollisionRule::PushOwnTeam => same_team,
    }
}
