//! 重放执行器：还原起点切片，打开干净本地权威服务，按游戏时间重放并复用 `mw_trace_model::states::Part` 比对。

use anyhow::{bail, ensure, Context, Result};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
    PlayerMove, PlayerPose,
};
use mw_network::Mode;
use mw_optrace::bundle::replay::{compare_steps, ReplayBundle, ReplayComparison};
use mw_optrace::ServerOp;
use mw_session::{OpId, PlayerId};
use mw_trace_model::states::{Part, Track};
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::sync::Arc;

/// 一次重放的综合结果。
pub struct ReplayOutcome {
    pub comparison: ReplayComparison,
    pub domain_matched: bool,
    pub domain_summary: Option<String>,
}

impl ReplayOutcome {
    pub fn matched(&self) -> bool {
        self.comparison.matched && self.domain_matched
    }
}

fn resolve_packs(ids: &[String]) -> Result<Vec<mw_runtime::PackManifest>> {
    let builtin = mw_packs::builtin().manifests();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(manifest) = builtin.iter().find(|m| m.id == *id) else {
            bail!("未知玩法包：{id}");
        };
        out.push(*manifest);
    }
    Ok(out)
}

fn default_chunks(spawn: [i64; 3]) -> Vec<ChunkPos> {
    let [cx, cy, cz] = spawn.map(|v| v.div_euclid(16));
    (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dz| ChunkPos::new(cx + dx, cy, cz + dz)))
        .collect()
}

fn format_domain_part(part: &Part) -> (bool, String) {
    let Some((at, rows)) = part.first() else {
        return (
            true,
            format!(
                "状态域一致：{} 个系统，核对 {} 个时间点。",
                part.rows.len(),
                part.times.len()
            ),
        );
    };
    let mut out = format!("状态域不一致：game_ms={at} 首次出现分歧：\n");
    let size = |s: Option<usize>| s.map_or("缺失".to_owned(), |n| format!("{n} 字节"));
    for r in rows {
        if let Some(f) = r.first {
            let [a, b] = f.sizes.map(size);
            out.push_str(&format!(
                "  {}：预期 {a} / 实际 {b}，从第 {} 字节起不同\n",
                r.name, f.offset
            ));
        }
    }
    (false, out)
}

/// 在临时目录还原切片，启动干净本地权威服务并按游戏时间逐条重放命令。
pub async fn replay_bundle(bundle: &ReplayBundle) -> Result<ReplayOutcome> {
    let home = tempfile::tempdir().context("创建临时重放目录失败")?;
    let save_dir = home.path().join("save");
    bundle
        .materialize_slice(&save_dir)
        .context("还原起点世界切片失败")?;

    let ticket = [0x52u8; 32];
    let digest = hash_ticket(&ticket);
    let player = PlayerId(bundle.player_id);
    let chunks: Vec<ChunkPos> = if bundle.chunks.is_empty() {
        default_chunks(bundle.spawn)
    } else {
        bundle
            .chunks
            .iter()
            .map(|&[x, y, z]| ChunkPos::new(x, y, z))
            .collect()
    };
    let mut grants = AuthorityGrants::new();
    let mut seen = BTreeSet::new();
    for pos in chunks {
        if seen.insert(pos) {
            grants.grant(digest, player, 1, pos)?;
        }
    }

    let mut cfg = if bundle.packs.is_empty() {
        AuthorityConfig::from_saved(&save_dir, grants)
    } else {
        let mut c = AuthorityConfig::new(&save_dir, grants);
        c.packs = resolve_packs(&bundle.packs)?;
        c
    };
    cfg.tick_ms = bundle.tick_ms;

    let auth: Arc<AuthorityService> =
        AuthorityService::open(cfg).context("启动本地权威服务失败")?;
    auth.share_op_records(true);
    let client = LiveClient::local(auth.clone(), ticket);

    // 报到出生点，使玩家租约在线（与真实客户端一致）。
    let (_, spawn) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await
        .context("玩家入场失败")?;
    let mut seq = 1u64;
    let first = PlayerMove {
        lease: spawn.lease,
        sequence: seq,
        pose: Some(spawn.pose),
    };
    client
        .update_presence(Mode::Tcp, first)
        .await
        .context("初始化玩家位姿失败")?;

    let mut actual_ops: Vec<ServerOp> = Vec::with_capacity(bundle.steps.len());
    let mut expected_track = Track::new();
    let mut actual_track = Track::new();

    for step in &bundle.steps {
        let now_ms = auth.stage(|s| Ok(s.now_ms()))?;
        if step.game_ms > now_ms {
            let ticks = (step.game_ms - now_ms) / u64::from(bundle.tick_ms);
            for _ in 0..ticks {
                auth.tick()?;
            }
        }
        if let Some(p) = &step.presence {
            seq += 1;
            let mv = PlayerMove {
                lease: spawn.lease,
                sequence: seq,
                pose: Some(PlayerPose {
                    feet: p.feet,
                    yaw: p.yaw,
                    pitch: p.pitch,
                    ..PlayerPose::default()
                }),
            };
            client
                .update_presence(Mode::Tcp, mv)
                .await
                .context("重放玩家位姿失败")?;
        }
        let cmd = AuthorityCommand::decode(&step.cmd_bytes).context("解码重放命令失败")?;
        let _ = client.submit_command(Mode::Tcp, OpId(step.op), &cmd).await;
        let records = client
            .fetch_op_records(Mode::Tcp, &[step.op])
            .await
            .context("读取重放服务端记录失败")?
            .unwrap_or_default();
        ensure!(
            records.len() == 1,
            "重放操作 op={} 应产出 1 条服务端记录，实际 {} 条",
            step.op,
            records.len()
        );
        actual_ops.push(records[0]);

        if let Some(exp) = &step.expected {
            if !exp.domains.is_empty() {
                let actual_domains = auth.stage(|s| s.state_domains())?;
                expected_track.push((step.game_ms, exp.domains.clone()));
                actual_track.push((step.game_ms, actual_domains));
            }
        }
    }

    auth.close();
    let comparison = compare_steps(&bundle.steps, &actual_ops);
    let (domain_matched, domain_summary) = if expected_track.is_empty() {
        (true, None)
    } else {
        let part = Part::new(&expected_track, &actual_track);
        let (ok, text) = format_domain_part(&part);
        (ok, Some(text))
    };
    Ok(ReplayOutcome {
        comparison,
        domain_matched,
        domain_summary,
    })
}
