//! 领地视图的刷新与联机领地命令的排队（`/team`、`/claim`、`/unclaim`）。命令由服务端执行，
//! 这里只读存档里的领地矩形与队伍摘要，供大地图和本机网页控制台显示。

use super::map_claims::ClaimsView;
use super::Overlay;
use mw_play::VoxelGame;

/// 联机领地命令排队与领地视图缓存。
#[derive(Default)]
pub(super) struct ClaimsEntry {
    remote_pending: Vec<String>,
    view: ClaimsView,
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
    pub(super) fn queue_remote(&mut self, line: String) {
        self.remote_pending.push(line);
    }
    pub(super) fn take_remote(&mut self) -> Vec<String> {
        std::mem::take(&mut self.remote_pending)
    }
}

#[cfg(feature = "claims")]
mod inner {
    use super::super::map_claims::{ClaimRow, TeamSummary};
    use super::ClaimsView;
    use mw_mod_claims::{ClaimRect, ClaimsModule, ClaimsSnapshot, Registry, LOCAL_PLAYER};
    use mw_play::VoxelGame;
    use mw_runtime::{ModuleSet, World, WorldConfig};
    use mw_world::BlockPos;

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

    fn view_of(store: &mut mw_save::DirStore) -> Result<ClaimsView, String> {
        let claims = build_world(store)?;
        let view = claims
            .snapshot::<ClaimsSnapshot>()
            .map(|(_, s)| build_view(&s.permissions, s.permissions.visible_claims(LOCAL_PLAYER)))
            .unwrap_or_default();
        Ok(view)
    }

    pub(super) fn refresh(game: &mut VoxelGame) -> ClaimsView {
        game.with_save_store(view_of)
            .and_then(Result::ok)
            .unwrap_or_default()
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
            let view = inner::refresh(game);
            if let Some(web) = &self.web {
                web.set_claims(view.rects.clone());
            }
            self.claims.view = view;
        }
        #[cfg(not(feature = "claims"))]
        let _ = game;
    }
}
