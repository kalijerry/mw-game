//! 从 `lib` 拆出：`system_survey_system`。

use super::*;

impl System for SurveySystem {
    type Snapshot = SurveySnapshot;
    fn name(&self) -> &'static str {
        SURVEY_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:survey_layers"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for player in std::mem::take(&mut self.changed) {
            ctx.emit(SurveyChanged { player });
        }
        for player in std::mem::take(&mut self.fresh) {
            ctx.emit(DrillTrophy { player });
            ctx.changed();
        }
        Wake::Idle
    }
    fn command_as(&mut self, player: u64, now_ms: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(bytes)
            .map_err(|_| "勘探命令须为文本")?
            .split_ascii_whitespace()
            .collect();
        if let Some(r) = self.later(player, now_ms, &args) {
            return r;
        }
        let mut owner = player;
        let count = match args.as_slice() {
            ["discover", kind, _, _, _] => {
                let kind = match *kind {
                    "deposit" => SiteKind::Deposit,
                    "field" => SiteKind::FluidField,
                    "ruin" => SiteKind::Ruin,
                    _ => return Err("未知场地".into()),
                };
                let key = SiteKey {
                    kind,
                    pos: position(&args[2..])?,
                };
                self.data.layers.entry(player).or_default().discover(key);
                1
            }
            ["mined", _, _, _] => {
                let key = SiteKey {
                    kind: SiteKind::Deposit,
                    pos: position(&args[1..])?,
                };
                self.data
                    .layers
                    .entry(player)
                    .or_default()
                    .on_mined(key, now_ms);
                1
            }
            ["scan", tier, _, _, _] => {
                let tier = tier
                    .parse()
                    .ok()
                    .filter(|t| (1..=3).contains(t))
                    .ok_or("探测器等级无效")?;
                let world = self.world.as_ref().ok_or("宿主没有接入场地查询器")?;
                let hits = scan(world.as_ref(), tier, position(&args[2..])?, now_ms);
                let count = hits.len() as u64;
                for (key, e) in hits {
                    self.data.layers.entry(player).or_default().record(key, e);
                }
                count
            }
            ["reveal", x, z, r] => {
                let radius = r
                    .parse()
                    .ok()
                    .filter(|r| (0..=16).contains(r))
                    .ok_or("可见范围无效")?;
                let chunk = [
                    x.parse().map_err(|_| "区块坐标无效")?,
                    z.parse().map_err(|_| "区块坐标无效")?,
                ];
                let seen = self.data.seen.entry(player).or_default();
                let before = seen.len();
                seen.mark_around(chunk, radius);
                (seen.len() - before) as u64
            }
            ["share", target] => {
                owner = target.parse().map_err(|_| "玩家编号无效")?;
                if owner == player {
                    return Err("不能向自己分享".into());
                }
                let copy = self.data.layers.get(&player).ok_or("尚未勘探")?.clone();
                self.data.layers.entry(owner).or_default().merge(&copy);
                1
            }
            _ => return Err("勘探操作无效".into()),
        };
        self.changed.insert(owner);
        Ok(count.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> SurveySnapshot {
        SurveySnapshot(self.data.clone())
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&self.data.save_state())
            .u32(self.changed.len() as u32);
        for &id in &self.changed {
            w.u64(id);
        }
        w.u32(self.drill_since.len() as u32);
        for (&p, &t) in &self.drill_since {
            w.u64(p).u64(t);
        }
        for set in [&self.trophies, &self.fresh] {
            w.u32(set.len() as u32);
            for &p in set {
                w.u64(p);
            }
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知勘探域版本".into());
        }
        let mut r = Reader::new(bytes);
        let mut data = SurveySave::default();
        data.load_state(r.bytes()?)?;
        let mut changed = BTreeSet::new();
        for _ in 0..r.u32()? {
            if !changed.insert(r.u64()?) {
                return Err("重复的勘探事件".into());
            }
        }
        let mut drill_since = BTreeMap::new();
        for _ in 0..r.u32()? {
            if drill_since.insert(r.u64()?, r.u64()?).is_some() {
                return Err("重复的钻机计时".into());
            }
        }
        let mut sets = [BTreeSet::new(), BTreeSet::new()];
        for set in &mut sets {
            for _ in 0..r.u32()? {
                if !set.insert(r.u64()?) {
                    return Err("重复的奖杯记录".into());
                }
            }
        }
        let [trophies, fresh] = sets;
        if !fresh.is_subset(&trophies) {
            return Err("待发奖杯未登记".into());
        }
        if !r.is_empty() {
            return Err("勘探域不能携带个人路标或额外数据".into());
        }
        Ok(Self {
            world: self.world.clone(),
            data,
            changed,
            drill_since,
            trophies,
            fresh,
        })
    }
}
