//! 服务端环境与生物的每步推进及只读查询回复；自 `mod.rs` 分离以控制单文件规模。

use super::domain::run_env;
use super::{runtime_chunk, wire, ActorOp, AuthorityGrants, Query, Wildlife};
use anyhow::{anyhow, Context, Result};
use mw_mod_actors::ActorsRead;
use mw_mod_environment::Op as EnvOp;
use mw_runtime::ActorDelta;
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

impl Wildlife {
    /// 无已加载区块、无活跃实体、无物理/爆炸/生态/工程队/矿车状态时可跳过每拍推进。
    pub(in crate::authority) fn is_dormant(&self) -> bool {
        self.loaded.is_empty()
            && self.actors.book().active().next().is_none()
            && self.riders.is_empty()
            && self.blast.is_empty()
            && self.ecology.is_empty()
            && self.physics.is_dormant()
            && self.crews.is_empty()
            && self.carts.is_empty()
    }

    /// 休眠维度跳过空拍时对齐物理内部时钟，唤醒时不产生补算欠时。
    pub(in crate::authority) fn skip_dormant_to(&mut self, now_ms: u64) {
        self.physics.skip_to(now_ms);
    }

    /// 使用宿主已持有的天气注册表读取当前环境视图，避免每拍重建注册表。
    pub(in crate::authority) fn env_view(&self) -> mw_world::environment::EnvironmentView {
        use mw_mod_environment::EnvironmentRead;
        self.env.env().view(self.env.weather())
    }

    /// 推进环境与全部已加载区块内的生物（无模拟距离过滤）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn tick(&mut self, dt: u64) -> Result<()> {
        self.tick_in(dt, None)
    }

    /// 推进环境与生物；给定 `sim` 时仅推进有效模拟范围内的生物，
    /// 已加载但超距的常驻与临时生物保持可见且原地不动，不触发卸载或移除。
    pub(in crate::authority) fn tick_in(&mut self, dt: u64, sim: Option<&SimRange>) -> Result<()> {
        let sim_ms = self
            .env
            .env()
            .sim_ms()
            .checked_add(dt)
            .context("weather clock exhausted")?;
        let clock = self
            .actors
            .clock_ms()
            .checked_add(dt)
            .context("actor clock exhausted")?;
        let held_weather = (!self.weather_cycle).then(|| self.env.env().weather().to_owned());
        run_env(&mut self.env, EnvOp::Advance { until_ms: sim_ms })
            .map_err(|e| anyhow!("environment advance {e}"))?;
        if let Some(weather) = held_weather {
            if self.env.env().weather() != weather {
                run_env(&mut self.env, EnvOp::SetWeather(weather))
                    .map_err(|e| anyhow!("environment hold weather {e}"))?;
            }
        }
        self.refresh_environment();
        // 装载只用来停放和唤醒实体，没有实体的区块不用交：视距大时已装载的有好几万块。
        let homes: BTreeSet<_> = self.actors.book().chunks().collect();
        let loaded: Vec<_> = homes
            .into_iter()
            .filter(|c| self.loaded.contains(&ChunkPos::new(c.x, c.y, c.z)))
            .collect();
        let sim_regions = sim.map(|range| {
            let hit = self
                .sim_cache
                .as_ref()
                .is_some_and(|(key, rev, _)| *rev == self.loaded_rev && key == range);
            if !hit {
                let mut picked = range.pick(|span| self.loaded.range(span).copied());
                picked.extend(range.forced().iter().copied());
                picked.sort_unstable();
                picked.dedup();
                let regions: Vec<_> = picked.into_iter().map(runtime_chunk).collect();
                self.sim_cache = Some((range.clone(), self.loaded_rev, regions));
            }
            self.sim_cache.as_ref().expect("just populated").2.clone()
        });
        let moved = self.run_actor_op(ActorOp::Advance {
            until_ms: clock,
            loaded_regions: loaded,
            sim_regions,
        });
        // 离开已装载区块的生物按常驻策略停放。旧区块有移除事件，未装载目的地不可读。
        let outside: BTreeSet<_> = moved
            .iter()
            .filter_map(|d| match d {
                ActorDelta::Moved { pose, .. } => Some(wire::chunk(pose.pos_mm)),
                _ => None,
            })
            .filter(|p| !self.loaded.contains(p))
            .collect();
        for pos in outside {
            self.unload(pos);
        }
        Ok(())
    }

    pub(in crate::authority) fn reply(
        &mut self,
        grants: &AuthorityGrants,
        query: Query,
    ) -> Result<Vec<u8>> {
        let (player, _) = grants
            .authorize_any(&query.ticket)
            .context("invalid ticket")?;
        if query.body.is_empty() {
            return mw_wire::seal_environment(mw_wire::WIRE_VERSION, &self.sync)
                .map_err(|e| anyhow!("environment frame {e:?}"));
        }
        if query.body == b"V" {
            return Ok(self.village.seen_by(player.0).encode());
        }
        if query.body == b"H" {
            return self.encode_hurt_seqs(player, grants);
        }
        if query.body == b"K" {
            return self.encode_down_actors(player, grants);
        }
        if query.body == b"D" {
            return Ok(self.deaths.encode_visible(|pos| {
                self.loaded.contains(&pos) && grants.subscription(player, pos).is_some()
            }));
        }
        if query.body == b"E" {
            return self.encode_ecology_meta(player, grants);
        }
        self.streams.reply(player, &query.body, |pos| {
            grants
                .subscription(player, pos)
                .filter(|_| self.loaded.contains(&pos))
        })
    }
}
