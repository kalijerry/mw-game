//! 从 `transit` 拆出：`payload_fluid_line_state`、`save`、`load` 等。

use super::*;

impl Payload for FluidLineState {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String> {
        match self.fluid {
            Some(f) => w.str(&name(f).ok_or("管中流体未登记")?),
            None => w.str(""),
        };
        w.u64(self.pending_ms).u32(self.entry_budget);
        for (&vol, &credit) in self.volume.iter().zip(&self.budget) {
            w.u32(vol).u32(credit);
        }
        Ok(())
    }
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String> {
        let key = r.str()?;
        let fluid = if key.is_empty() {
            None
        } else {
            Some(id(key).ok_or("无法还原管中流体")?)
        };
        let pending_ms = r.u64()?;
        let entry_budget = r.u32()?;
        const UNIT: u32 = (1000 / TICK_MS) as u32;
        if pending_ms >= TICK_MS || entry_budget >= UNIT {
            return Err("流体管时钟或入口余量越界".into());
        }
        let (mut volume, mut budget) = (Vec::new(), Vec::new());
        for &(_, tier) in &row.pipe {
            let vol = r.u32()?;
            let credit = r.u32()?;
            if vol > FluidSegment::tier(u32::from(tier.min(7))).capacity_ml
                || credit >= UNIT
                || (vol != 0 && fluid.is_none())
            {
                return Err("管中流体超限".into());
            }
            volume.push(vol);
            budget.push(credit);
        }
        Ok(Self {
            volume,
            budget,
            entry_budget,
            fluid,
            pending_ms,
            now_ms: 0,
        })
    }
    fn release(&self, pos: BlockPos) -> Dropped {
        Dropped {
            pos,
            items: vec![],
            fluids: self.fluid.map(|f| (f, self.count())).into_iter().collect(),
        }
    }
    fn count(&self) -> u32 {
        self.volume.iter().sum()
    }
}

pub(in super::super) fn save<S: Payload>(
    parked: &Parked<S>,
    active: impl Iterator<Item = (Route, S)>,
    name: impl Fn(u32) -> Option<String>,
) -> Result<Vec<u8>, String> {
    let mut w = Writer::new();
    let rows: BTreeMap<_, _> = active.collect();
    w.u32(1).u32((parked.len() + rows.len()) as u32);
    for (row, state) in parked.iter().chain(rows.iter()) {
        for pos in [row.src, row.dst] {
            w.pos(pos);
        }
        w.u32(row.pipe.len() as u32);
        for (p, t) in &row.pipe {
            w.pos(*p).u8(*t);
        }
        state.encode(&mut w, &name)?;
    }
    Ok(w.finish())
}

pub(in super::super) fn load<S: Payload>(
    bytes: &[u8],
    id: impl Fn(&str) -> Option<u32>,
) -> Result<Parked<S>, String> {
    let mut r = Reader::new(bytes);
    if r.u32()? != 1 {
        return Err("不支持的管道存档版本".into());
    }
    let mut result = Parked::new();
    let mut used = BTreeSet::new();
    for _ in 0..r.u32()? {
        let src = r.pos()?;
        let dst = r.pos()?;
        let mut pipe = Vec::new();
        for _ in 0..r.u32()? {
            let p = r.pos()?;
            if !used.insert(p) {
                return Err("同一管段重复装货".into());
            }
            pipe.push((p, r.u8()?));
        }
        if src == dst || pipe.is_empty() {
            return Err("存档管路端点无效".into());
        }
        let key = Route { src, dst, pipe };
        let state = S::decode(&mut r, &key, &id)?;
        result.insert(key, state);
    }
    if !r.is_empty() {
        return Err("管路存档有多余字节".into());
    }
    Ok(result)
}

/// 整条路径载入后判定旧管是否失效，只返还一次。`unseen` 指世界里有、方块变化还没交进来的管子。
/// 管格都还在 `cells` 里时等旁边的格子也载入（重建按这个范围认线），拆掉了的立即返还。
pub(in super::super) fn release<S: Payload>(
    parked: &mut Parked<S>,
    world: &World,
    cells: &BTreeSet<BlockPos>,
    unseen: impl Fn(BlockPos) -> bool,
) -> Vec<Dropped> {
    let mut back = Vec::new();
    parked.retain(|row, state| {
        let line = || row.pipe.iter().map(|&(p, _)| p);
        if !row.loaded(world)
            || line().any(&unseen)
            || (line().all(|p| cells.contains(&p))
                && !super::super::intact::cells_loaded(world, line()))
        {
            return true;
        }
        if state.count() > 0 {
            back.push(state.release(row.src));
        }
        false
    });
    back
}
