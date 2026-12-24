//! 从 `rig` 拆出：`drop_sum`、`tick`、`durability_left` 等。

use super::*;

pub fn crop(stage: usize) -> BlockId {
    BlockId(4 + stage as u32 - 1)
}

/// 参考宿主：与服务端同样的世界读数与种子，经同一份规则走同样的操作与时间。
pub fn reference(plant_at: u64, until: u64) -> FarmHost {
    let mut host = FarmHost::new();
    let weather = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(until, SEED as u64, &weather);
    let view = env.view(&weather);
    let env = mw_mod_farm::host::Env {
        seed: SEED,
        weather: &weather,
        view: &view,
    };
    let grid = Ref(ground());
    host.till(bp(), plant_at);
    host.plant_cell(bp(), plant_at);
    host.refresh(&grid, env, bp(), plant_at);
    let events = [WorldEvent::ChunkLoaded(POS)];
    host.step(
        &grid,
        env,
        &events,
        Interval {
            from: plant_at,
            to: until,
        },
    );
    host
}

impl Rig {
    pub async fn drop_sum(&self, item: &str) -> Result<u32> {
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, self.next(), POS, None, &self.blocks, None)
            .await?;
        let full = format!("base:{item}");
        Ok(view
            .drops()
            .filter(|d| d.item == item || d.item == full)
            .map(|d| d.count)
            .sum())
    }

    pub fn tick(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    /// 落盘后读出玩家身上这件工具还剩多少耐久；没有这件返回 `None`。
    pub fn durability_left(&self, key: &str) -> Result<Option<u32>> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let mut catalog = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut catalog).unwrap();
        catalog.append(FARM_ITEMS_JSON, FARM_RECIPES_JSON).unwrap();
        let (items, _) = catalog.build().unwrap();
        let state = mw_network::authority::load_saved_player(&mut store, &items, PlayerId(7))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(state.and_then(|state| {
            let held = state
                .survival
                .inv
                .slots()
                .iter()
                .flatten()
                .find(|s| items.get(s.item).key == key)?;
            items.tool_durability(*held).map(|(left, _)| left)
        }))
    }

    /// 落盘后读出 `farm_plots` 域字节与玩家持有的某物品件数。
    pub fn saved(&self) -> Result<(Vec<u8>, impl Fn(&str) -> u32)> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let bytes = store.read_state(FARM_PLOTS_DOMAIN)?.unwrap_or_default();
        let mut catalog = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut catalog).unwrap();
        catalog.append(FARM_ITEMS_JSON, FARM_RECIPES_JSON).unwrap();
        let (items, _) = catalog.build().unwrap();
        // 玩家从没连过时没有分片，件数都是零。
        let state = mw_network::authority::load_saved_player(&mut store, &items, PlayerId(7))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let count = move |key: &str| {
            let id = items.id(key).unwrap();
            state.as_ref().map_or(0, |state| {
                state
                    .survival
                    .inv
                    .slots()
                    .iter()
                    .chain(state.survival.pack.slots())
                    .flatten()
                    .filter(|s| s.item == id)
                    .map(|s| s.count)
                    .sum()
            })
        };
        Ok((bytes, count))
    }
}
