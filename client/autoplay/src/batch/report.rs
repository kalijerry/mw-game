//! 将多种子批跑汇总渲染为 Markdown 报告。

use super::BatchSummary;
use crate::diary::clock;
use std::fmt::Write;

/// 渲染多种子批跑 Markdown 汇总报告。
pub fn summary_markdown(sum: &BatchSummary) -> String {
    let verdict = if sum.gate_passed {
        "通过"
    } else {
        "未通过"
    };
    let mut out = String::new();
    let _ = writeln!(out, "# 自动代玩多种子验收报告\n");
    let _ = writeln!(out, "- 门禁结论：**{verdict}**");
    let _ = writeln!(
        out,
        "- 最终通过：{}/{}（{:.1}%，阈值 {:.1}%）",
        sum.passed_seeds,
        sum.total_seeds,
        sum.pass_rate * 100.0,
        sum.gate.min_pass_rate * 100.0
    );
    let _ = writeln!(
        out,
        "- 首次成功：{}/{}（{:.1}%，阈值 {:.1}%）\n",
        sum.first_try_passed_seeds,
        sum.total_seeds,
        sum.first_try_rate * 100.0,
        sum.gate.min_first_try_rate * 100.0
    );

    out += "## 逐种子结果\n\n";
    out += "| 种子 | 目标 | 结论 | 首次通过 | 尝试次数 | 首轮游戏耗时 | 首轮墙钟耗时 | 失败阶段与位置 |\n";
    out += "| --- | --- | --- | --- | --- | --- | --- | --- |\n";
    for sr in &sum.seeds {
        let first = sr.attempts.first();
        let game = first.map_or(0.0, |a| a.game_secs);
        let wall = first.map_or(0.0, |a| a.wall_secs);
        let detail = if sr.passed {
            "—".to_owned()
        } else if let Some(last) = sr.attempts.last() {
            let stage = last.stuck_stage.as_deref().unwrap_or("未知");
            let reason = last.stuck_reason.as_deref().unwrap_or("失败");
            match last.stuck_pos {
                Some([x, y, z]) => format!("{stage}：{reason} @ ({x},{y},{z})"),
                None => format!("{stage}：{reason}"),
            }
        } else {
            "无尝试记录".to_owned()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {:.0}s | {} |",
            sr.seed,
            sr.target,
            if sr.passed { "通过" } else { "失败" },
            if sr.first_try_passed { "是" } else { "否" },
            sr.attempts.len(),
            clock(game),
            wall,
            detail
        );
    }

    out += "\n## 阶段耗时分布（已完成样本）\n\n";
    out += "| 时代 | 里程碑 | 样本 | 游戏 P50 | 游戏 P99 | 游戏最大 | 墙钟 P50 | 墙钟 P99 | 墙钟最大 |\n";
    out += "| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n";
    for d in &sum.stages {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {:.0}s | {:.0}s | {:.0}s |",
            d.era,
            d.name,
            d.samples,
            clock(d.game_p50),
            clock(d.game_p99),
            clock(d.game_max),
            d.wall_p50,
            d.wall_p99,
            d.wall_max
        );
    }

    out += "\n## 卡死/失败阶段分布\n\n";
    if sum.stuck_by_stage.is_empty() {
        out += "无失败记录。\n";
    } else {
        out += "| 阶段 | 失败次数 |\n| --- | --- |\n";
        for (stage, count) in &sum.stuck_by_stage {
            let _ = writeln!(out, "| {stage} | {count} |");
        }
        out += "\n### 卡死/失败坐标明细\n\n";
        for p in &sum.stuck_points {
            let pos = match p.pos {
                Some([x, y, z]) => format!("({x},{y},{z})"),
                None => "未知坐标".to_owned(),
            };
            let _ = writeln!(
                out,
                "- 种子 {} 第 {} 次 · {} · {} · {}",
                p.seed, p.attempt, p.stage, pos, p.reason
            );
        }
    }
    out
}
