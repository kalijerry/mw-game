//! 运行中按需新建维度（房主 `/dim <新名字>`）和列出维度。新维度随下一次安全边界写进存档。

use super::{dim_build, AuthorityState};
use crate::authority::service::{extra::ExtraDims, loader::Loader};
use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::coord;
use mw_runtime::ThreadBudget;
use mw_save::DirStore;
use mw_session::PlayerId;
use mw_world::{Aabb, ChunkPos, LocalPos, AIR};
use mw_worldgen::dimension::{read_table, write_table, DimensionDef, DimensionId};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// 开服时留下的建维度材料，以及本次运行新建了哪些。
pub(in crate::authority) struct Maker {
    dir: PathBuf,
    positions: BTreeSet<mw_world::ChunkPos>,
    regional: bool,
    seed: i64,
    wildlife: crate::authority::WildlifeLimits,
    policy: mw_runtime::MissingPackPolicy,
    spawn_load_radius: u8,
    tables: Arc<crate::authority::pack_wire::Tables>,
    /// 请求线程那边的维度表，服务层装配完后接上。
    pub(in crate::authority) publish: Option<(Arc<ExtraDims>, ThreadBudget)>,
    created: Vec<DimensionDef>,
}

impl Maker {
    pub(super) fn new(dir: &std::path::Path, host: &dim_build::Host<'_>) -> Self {
        Self {
            dir: dir.to_path_buf(),
            positions: host.positions.clone(),
            regional: host.regional,
            seed: host.seed,
            wildlife: host.wildlife,
            policy: host.policy,
            spawn_load_radius: host.spawn_load_radius,
            tables: Arc::clone(host.tables),
            publish: None,
            created: Vec::new(),
        }
    }

    /// 把新建的维度声明进这一批次，并并进维度表记录。
    pub(in crate::authority) fn stage(&self, store: &mut DirStore) -> Result<()> {
        if self.created.is_empty() {
            return Ok(());
        }
        for def in &self.created {
            store.declare_dimension(&def.id.file_slug())?;
        }
        let meta = store.meta();
        let mut table = read_table(&meta.records, meta.spawn).map_err(|e| anyhow!(e))?;
        for def in &self.created {
            if table.iter().all(|d| d.id != def.id) {
                table.push(def.clone());
            }
        }
        let mut result = Ok(None);
        store.update_meta(|m| result = write_table(&mut m.records, &table))?;
        result.map_err(|e| anyhow!(e))?;
        Ok(())
    }

    fn make(&mut self, st: &mut AuthorityState, id: &DimensionId) -> Result<()> {
        let (publish, budget) = self.publish.clone().context("dimension is not mounted")?;
        let reg =
            crate::save_read::block_registry(st.catalog.block_names.iter().map(String::as_str))?;
        let mut store = DirStore::open_readonly(&self.dir, &reg)?;
        ensure!(store.is_generational(), "save cannot hold extra dimensions");
        let meta = store.meta();
        let table = read_table(&meta.records, meta.spawn).map_err(|e| anyhow!(e))?;
        let mut def = DimensionDef {
            id: id.clone(),
            pin: table[0].pin.clone(),
            spawn: None,
        };
        // 落点只在出生点和授权区里找，新维度两样都没有，这里从地形上挑一处记进维度表。
        let loader = Loader::open_dim(self.dir.clone(), Some(&def), self.regional)?;
        def.spawn = ground_spawn(st, &loader, self.regional)?;
        let host = dim_build::Host {
            positions: &self.positions,
            regional: self.regional,
            seed: self.seed,
            wildlife: self.wildlife,
            policy: self.policy,
            spawn_load_radius: self.spawn_load_radius,
            tables: &self.tables,
        };
        let speed = st.server.srv_world.gamerules.random_tick_speed;
        let handle = dim_build::mount(st, &def, &mut store, loader, &host)?;
        st.in_dim(id, |st| {
            st.dim.wildlife.set_random_tick_speed(speed);
            st.enable_loose_bodies()?;
            super::refresh_publications(st)
        })??;
        publish.insert(id.clone(), handle, budget);
        self.created.push(def);
        Ok(())
    }
}

/// 原点附近第一处露天的整格地面。
fn ground_spawn(st: &AuthorityState, loader: &Loader, regional: bool) -> Result<Option<[i64; 3]>> {
    if !regional {
        return Ok(None);
    }
    // 出生点搜索可能跨多列，用生成器自己的方块表只开一次存档。
    let mut store = loader.open_store()?;
    let size = mw_world::CHUNK_SIZE as u8;
    for cx in [0, 1, -1, 2, -2, 4, -4, 8, -8] {
        let column = (-4..=12)
            .rev()
            .map(|cy| {
                let pos = ChunkPos::new(coord(cx), coord(cy), 0);
                Ok((cy, loader.load_in(&mut store, pos)?))
            })
            .collect::<Result<Vec<_>>>()?;
        for (x, z) in (0..size)
            .step_by(4)
            .flat_map(|x| (0..size).step_by(4).map(move |z| (x, z)))
        {
            let mut air = 0;
            for (cy, chunk) in &column {
                for y in (0..size).rev() {
                    let id = chunk.get(LocalPos::new(x, y, z));
                    if id == AIR {
                        air += 1;
                        continue;
                    }
                    if st.catalog.block_table.collision_boxes(id) == [Aabb::FULL] && air >= 2 {
                        let edge = i64::from(size);
                        let at = |c: i64, v: u8| c * edge + i64::from(v);
                        return Ok(Some([at(cx.into(), x), at((*cy).into(), y), i64::from(z)]));
                    }
                    air = 0;
                }
            }
        }
    }
    Ok(None)
}

impl AuthorityState {
    /// `/dim <id>` 之前备好维度：没有就由房主新建，别人照旧拒绝。
    pub(in crate::authority) fn ready_dim(
        &mut self,
        player: PlayerId,
        id: &DimensionId,
    ) -> Result<()> {
        if self.route.dims.is_mounted(id) {
            return Ok(());
        }
        let host = self.grants.host().is_some_and(|(p, _)| p == player);
        ensure!(host, "dimension is not mounted");
        let mut maker = self
            .route
            .maker
            .take()
            .context("dimension is not mounted")?;
        let made = maker.make(self, id);
        self.route.maker = Some(maker);
        made
    }

    /// 本服现有的维度，主维度在前。
    pub(in crate::authority) fn dimension_list(&self) -> String {
        let mut all = BTreeSet::from([DimensionId::main(), self.route.cur_dim.clone()]);
        all.extend(self.extra_dims());
        let mut names: Vec<&str> = all.iter().map(DimensionId::as_str).collect();
        names.sort_by_key(|n| *n != mw_worldgen::dimension::MAIN_ID);
        names.join(" ")
    }
}
