//! 单机圈地与队伍命令入口（`/team`、`/claim`、`/unclaim`）、大地图领地视图缓存与网页同步。
//!
//! 有存档目录时与 `home.rs` 共用 `base:claims` 运行时域（同一 `DirStore` 批次提交）；
//! 无存档目录（如内存测试局）时退回到进程内 [`mw_mod_claims::ClaimsHost`]。

use super::map_claims::ClaimsView;
#[cfg(feature = "claims")]
use super::map_claims::{ClaimRow, TeamSummary};
use super::Overlay;
use mw_play::VoxelGame;

/// 单机领地命令排队与缓存状态。
#[derive(Default)]
pub(super) struct ClaimsEntry {
    pending: Vec<String>,
    remote_pending: Vec<String>,
    view: ClaimsView,
    #[cfg(feature = "claims")]
    mem: Option<mw_mod_claims::ClaimsHost>,
}

/// 判断一行输入是否为领地命令（`/claim`、`/unclaim`、`/team`）。
pub(super) fn is_claim_line(line: &str) -> bool {
    let head = line
        .trim()
        .strip_prefix('/')
        .unwrap_or("")
        .split_ascii_whitespace()
        .next()
        .unwrap_or("");
    matches!(
        head.to_ascii_lowercase().as_str(),
        "claim" | "unclaim" | "team"
    )
}

impl ClaimsEntry {
    pub(super) fn view(&self) -> &ClaimsView {
        &self.view
    }
    #[cfg(test)]
    pub(super) fn set_view_for_test(&mut self, view: ClaimsView) {
        self.view = view;
    }
    pub(super) fn try_queue(&mut self, line: &str) -> bool {
        if !is_claim_line(line) {
            return false;
        }
        self.pending.push(line.trim().to_owned());
        true
    }
    pub(super) fn queue_remote(&mut self, line: String) {
        self.remote_pending.push(line);
    }
    pub(super) fn take_remote(&mut self) -> Vec<String> {
        std::mem::take(&mut self.remote_pending)
    }
}

#[cfg(feature = "claims")]
mod inner {
    use super::{ClaimRow, ClaimsEntry, ClaimsView, TeamSummary};
    use mw_mod_claims::{
        ClaimRect, ClaimsHost, ClaimsModule, ClaimsSnapshot, Registry, CLAIMS_ID, LOCAL_PLAYER,
    };
    use mw_play::VoxelGame;
    use mw_runtime::{CommandError, ModuleSet, RawCmd, World, WorldConfig};
    use mw_world::{coord, BlockPos, Coord, CHUNK_SIZE};

    fn to_layer(rects: Vec<ClaimRect>) -> Vec<ClaimRow> {
        rects
            .into_iter()
            .map(|r| (r.x, r.z, r.w, r.h, r.name))
            .collect()
    }

    fn build_view(perms: &Registry, rects: Vec<ClaimRect>) -> ClaimsView {
        let team = perms.team_of(LOCAL_PLAYER).and_then(|tid| {
            let name = perms.team_name(tid)?.to_owned();
            let public = perms.flags(tid).is_some_and(|f| f.public);
            let (used, cap) = perms.quota(tid);
            let sample = rects
                .iter()
                .find(|r| r.name == name)
                .map(|r| BlockPos::new(r.x, 0, r.z));
            let members = perms
                .memberships()
                .into_iter()
                .filter(|&(_, t)| t == tid)
                .map(|(pid, _)| {
                    let is_mem = pid == LOCAL_PLAYER
                        || sample.is_none_or(|b| perms.can_place_boundary(pid, b));
                    (pid, is_mem)
                })
                .collect();
            Some(TeamSummary {
                team_id: tid,
                name,
                public,
                used,
                cap,
                members,
            })
        });
        ClaimsView {
            rects: to_layer(rects),
            team,
        }
    }

    fn normalize(line: &str, player_pos: glam::DVec3) -> Result<String, String> {
        let body = line.trim().trim_start_matches('/');
        let parts: Vec<&str> = body.split_ascii_whitespace().collect();
        match parts.as_slice() {
            [op @ ("claim" | "unclaim")] => {
                let cx = (player_pos.x.floor() as Coord).div_euclid(coord(CHUNK_SIZE));
                let cz = (player_pos.z.floor() as Coord).div_euclid(coord(CHUNK_SIZE));
                Ok(format!("{op} {cx} {cz}"))
            }
            [op @ ("claim" | "unclaim"), x, z] => {
                let cx: Coord = x.parse().map_err(|_| "区块 X 坐标无效")?;
                let cz: Coord = z.parse().map_err(|_| "区块 Z 坐标无效")?;
                Ok(format!("{op} {cx} {cz}"))
            }
            ["team", name] => Ok(format!("team {name}")),
            ["team", op @ ("invite" | "tier"), who, tier]
                if matches!(*tier, "guest" | "member") =>
            {
                let id: u64 = who.parse().map_err(|_| "玩家编号无效")?;
                Ok(format!("{op} {id} {tier}"))
            }
            ["team", "remove", who] => {
                let id: u64 = who.parse().map_err(|_| "玩家编号无效")?;
                Ok(format!("remove {id}"))
            }
            ["team", "public", flag] if matches!(*flag, "on" | "off" | "true" | "false") => {
                Ok(format!("public {flag}"))
            }
            _ => Err(
                "用法：/team <名称|invite|tier|remove|public> | /claim [cx cz] | /unclaim [cx cz]"
                    .into(),
            ),
        }
    }

    fn build_world(store: &mut mw_save::DirStore) -> Result<World, String> {
        let cfg = WorldConfig {
            seed: store.meta().seed as u64,
            ..Default::default()
        };
        let mut claims = ModuleSet::new()
            .add(ClaimsModule)
            .build(cfg)
            .map_err(|e| format!("领地模块初始化失败：{e:?}"))?;
        claims
            .load(store)
            .map_err(|e| format!("领地存档读取失败：{e:?}"))?;
        Ok(claims)
    }

    fn apply_world(claims: &mut World, payload: &[u8]) -> Result<Vec<u8>, String> {
        let revision = claims.revision(CLAIMS_ID).ok_or("未启用领地模块")?;
        let mut op = u64::MAX - revision;
        loop {
            let raw = RawCmd {
                player: LOCAL_PLAYER,
                op,
                target: CLAIMS_ID.into(),
                expected_revision: revision,
                payload: payload.to_vec(),
            };
            match claims.submit(raw) {
                Ok(r) if r.revision > revision => return Ok(r.output),
                Ok(_) | Err(CommandError::Conflict) => {
                    op = op.checked_sub(1).ok_or("本地操作号已用尽")?;
                }
                Err(e) => return Err(format!("领地操作失败：{e:?}")),
            }
        }
    }

    fn team_msg(cmd: &str, out: &[u8]) -> String {
        if cmd.starts_with("team ") && out.len() == 4 {
            let id = u32::from_le_bytes(out.try_into().expect("team id"));
            format!("队伍 #{id} 已创建")
        } else {
            format!("领地命令已执行：{cmd}")
        }
    }

    fn with_store(
        store: &mut mw_save::DirStore,
        payload: Option<&str>,
    ) -> Result<(Option<String>, ClaimsView), String> {
        let mut claims = build_world(store)?;
        let before = claims.revision(CLAIMS_ID);
        let msg = if let Some(cmd) = payload {
            let out = apply_world(&mut claims, cmd.as_bytes())?;
            if claims.revision(CLAIMS_ID) != before {
                store.begin_batch();
                let saved = claims
                    .save(store)
                    .map_err(|e| format!("{e:?}"))
                    .and_then(|()| store.commit_batch().map_err(|e| e.to_string()));
                if let Err(err) = saved {
                    store.abort_batch();
                    return Err(format!("领地存档失败：{err}"));
                }
            }
            Some(team_msg(cmd, &out))
        } else {
            None
        };
        let view = claims
            .snapshot::<ClaimsSnapshot>()
            .map(|(_, s)| build_view(&s.permissions, s.permissions.visible_claims(LOCAL_PLAYER)))
            .unwrap_or_default();
        Ok((msg, view))
    }

    pub(super) fn refresh(entry: &mut ClaimsEntry, game: &mut VoxelGame) -> ClaimsView {
        if let Some(Ok((_, view))) = game.with_save_store(|s| with_store(s, None)) {
            return view;
        }
        entry
            .mem
            .as_ref()
            .map(|h| build_view(h.permissions(), h.visible_claims(LOCAL_PLAYER)))
            .unwrap_or_default()
    }

    pub(super) fn run_one(
        entry: &mut ClaimsEntry,
        game: &mut VoxelGame,
        line: &str,
    ) -> Result<(String, ClaimsView), String> {
        let cmd = normalize(line, game.player().body.pos)?;
        if let Some(res) = game.with_save_store(|s| with_store(s, Some(&cmd))) {
            let (msg, view) = res?;
            return Ok((msg.unwrap_or_default(), view));
        }
        let host = entry.mem.get_or_insert_with(ClaimsHost::default);
        let out = host.apply(LOCAL_PLAYER, 0, &cmd)?;
        let view = build_view(host.permissions(), host.visible_claims(LOCAL_PLAYER));
        Ok((team_msg(&cmd, &out), view))
    }
}

impl Overlay {
    /// 取走聊天下单的联机领地命令（`/team`、`/claim`、`/unclaim`）。
    pub fn take_remote_claims(&mut self) -> Vec<String> {
        self.claims.take_remote()
    }

    /// 读取当前存档的领地矩形与队伍摘要并推送到内存缓存和本机网页控制台。
    pub(super) fn refresh_claims(&mut self, game: &mut VoxelGame) {
        #[cfg(feature = "claims")]
        {
            let view = inner::refresh(&mut self.claims, game);
            if let Some(web) = &self.web {
                web.set_claims(view.rects.clone());
            }
            self.claims.view = view;
        }
        #[cfg(not(feature = "claims"))]
        let _ = game;
    }

    /// 执行排队的单机领地命令并同步刷新大地图领地视图与本机网页地图领地图层。
    pub(super) fn run_pending_claims(&mut self, game: &mut VoxelGame) {
        if self.claims.pending.is_empty() {
            return;
        }
        let queued = std::mem::take(&mut self.claims.pending);
        for line in queued {
            #[cfg(feature = "claims")]
            match inner::run_one(&mut self.claims, game, &line) {
                Ok((msg, view)) => {
                    if let Some(web) = &self.web {
                        web.set_claims(view.rects.clone());
                    }
                    self.claims.view = view;
                    self.say_ok(msg);
                }
                Err(err) => self.say_fail(err),
            }
            #[cfg(not(feature = "claims"))]
            {
                let _ = (&game, line);
                self.say_fail("未启用领地特性");
            }
        }
    }
}
