//! 共用工位：一批设备轮着跑几份配方，换配方要花换型时间。
//!
//! 共用的几个工位组型号相同、设备相同，占用合起来算；编号大的配方先开（靠后的层先收尾）。

use mw_machine::Recipe;

use crate::group::{DeviceKey, Group, GroupId};
use crate::ledger::Res;
use crate::line::Line;

impl Line {
    /// 让已经装好的设备 `at` 兼做另一份配方。换到和上一批不同的配方时，那一批多花
    /// `setup_ms`。同型号的设备要给同样的一套配方。
    pub fn add_alternate(
        &mut self,
        at: DeviceKey,
        model: &str,
        recipe: &Recipe,
        setup_ms: u64,
    ) -> Result<GroupId, &'static str> {
        let mode = recipe.modes.first().copied();
        let mode = mode.filter(|_| recipe.is_valid());
        let mode = mode.ok_or("配方缺少有效的速度档")?;
        let id = GroupId {
            model: model.to_owned(),
            recipe: recipe.id,
        };
        let mut shared = false;
        for (other, group) in &mut self.groups {
            if other.model == model && group.devices.contains(&at) {
                group.setup_ms = setup_ms;
                shared = true;
            }
        }
        if !shared {
            return Err("先装主配方再加兼做的配方");
        }
        let group = self.groups.entry(id.clone()).or_insert_with(|| Group {
            recipe: recipe.clone(),
            mode,
            devices: Default::default(),
            running: Vec::new(),
            setup_ms,
        });
        group.devices.insert(at);
        self.consumed.extend(group.inputs().map(|(res, _)| res));
        Ok(id)
    }

    /// 设备少了之后，几份配方合起来在做的批数不能多过台数。
    pub(crate) fn trim_pools(&mut self) {
        let mut over = std::collections::BTreeMap::<String, u64>::new();
        for (id, group) in &self.groups {
            if group.setup_ms > 0 {
                let busy = self.pool(&id.model).map(Group::busy).sum::<u64>();
                let excess = busy.saturating_sub(group.devices());
                over.insert(id.model.clone(), excess);
            }
        }
        for (id, group) in &mut self.groups {
            let Some(excess) = over.get_mut(&id.model).filter(|_| group.setup_ms > 0) else {
                continue;
            };
            let n = group.busy().min(*excess);
            group.cut(n, &mut self.ledger.stock, &mut self.ledger.reserved);
            *excess -= n;
        }
    }

    /// 这个组还有几台空着：共用的组要扣掉别的配方占着的台数。
    pub(crate) fn free(&self, id: &GroupId, group: &Group) -> u64 {
        let busy: u64 = match group.setup_ms {
            0 => group.busy(),
            _ => self.pool(&id.model).map(Group::busy).sum(),
        };
        group.devices() - busy.min(group.devices())
    }

    /// 闲着的工位组在等的料。共用的设备只要有一份配方在做或能开工就什么都不等；
    /// 都开不了时只算上一次做的那份（没做过算编号最小的），没打算做的配方不催料。
    pub fn wanting(&self, id: &GroupId) -> Vec<Res> {
        if self.groups.get(id).is_none_or(|g| g.setup_ms == 0) {
            return self.short(id).collect();
        }
        let same = self.groups.iter().filter(|(o, _)| o.model == id.model);
        let ready = |o| self.short(o).next().is_none();
        if same.into_iter().any(|(o, g)| g.busy() > 0 || ready(o)) {
            return Vec::new();
        }
        let first = self.pool_ids(&id.model).next().map(|o| o.recipe);
        let pick = self.last.get(&id.model).copied().or(first);
        match pick == Some(id.recipe) {
            true => self.short(id).collect(),
            false => Vec::new(),
        }
    }

    fn pool_ids<'a>(&'a self, model: &'a str) -> impl Iterator<Item = &'a GroupId> + 'a {
        self.groups.keys().filter(move |o| o.model == model)
    }

    fn pool<'a>(&'a self, model: &'a str) -> impl Iterator<Item = &'a Group> + 'a {
        let same = move |(id, g): &(&GroupId, &Group)| id.model == model && g.setup_ms > 0;
        self.groups.iter().filter(same).map(|(_, g)| g)
    }

    /// 厂里这种型号在做的批数，几份配方合计。
    pub fn busy_of(&self, model: &str) -> u64 {
        let same = self.groups.iter().filter(|(id, _)| id.model == model);
        same.map(|(_, g)| g.busy()).sum()
    }

    /// 全部设备满载每秒用电；共用的设备只算一次，按最费电的那份配方。
    pub fn full_power(&self) -> u64 {
        let mut shared = std::collections::BTreeMap::<&str, u64>::new();
        let mut total = 0;
        for (id, group) in &self.groups {
            let draw = group.devices() * group.power();
            if group.setup_ms == 0 {
                total += draw;
            } else {
                let most = shared.entry(&id.model).or_default();
                *most = draw.max(*most);
            }
        }
        total + shared.values().sum::<u64>()
    }
}
