//! 从 `route` 拆出：`run`。

use super::*;

/// 返回各机位各配置的数据，和要写进报告的说明。
pub(in super::super) fn run(
    world: &mut ToolWorld,
    gpu: &mut Renderer,
    plan: &Plan,
    dir: &Path,
) -> Result<(Vec<Series>, Vec<String>), String> {
    let stations: Vec<&Station> = ROUTE
        .iter()
        .filter(|s| plan.only.is_empty() || plan.only.iter().any(|k| k == s.key))
        .collect();
    if stations.is_empty() {
        let known: Vec<_> = ROUTE.iter().map(|s| s.key).collect();
        return Err(format!("没有这个机位，可选：{}", known.join("、")));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("建立目录失败：{e}"))?;
    gpu.time_of_day = 0.45;
    let mut bench = Bench {
        world,
        gpu,
        base: Vec3::ZERO,
        now: None,
    };
    // 飞行状态下服务端不管悬空的机位。
    bench.world.command("/gamemode creative")?;
    // 先在出生点落稳，再以落脚点为基准摆机位。
    bench.settle()?;
    // 机位高度和以前的结果对齐：旧单机开局停在出生点上方一格。
    bench.base = bench.world.game.player().body.pos.as_vec3() + Vec3::Y;
    let mut series: Vec<Series> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut progress = Progress::new(plan, &stations);
    // 这台机器上开不起来的配置（多半是显存不够最高档），记一笔后跳过，其余照测。
    let mut unusable: Vec<String> = Vec::new();
    for round in 0..plan.rounds {
        for &s in &stations {
            bench.arrive(s)?;
            for case in &plan.cases {
                // 单项开关只比静止画面，移动路线留给完整配置。
                if s.walk && case.off.is_some() {
                    continue;
                }
                let frames = if s.walk { walk::FRAMES } else { plan.samples };
                if unusable.contains(&case.key()) {
                    progress.advance(frames);
                    continue;
                }
                let trial = bench.measure(s, case, frames)?;
                progress.advance(frames);
                let samples = match trial {
                    Trial::Measured(samples) => samples,
                    Trial::Skipped(why) => {
                        notes.push(format!("配置 {} 已跳过：{why}", case.key()));
                        unusable.push(case.key());
                        // 中途失败也不留半套机位或不足计划遍数的成绩。
                        series.retain(|x| x.case != *case);
                        continue;
                    }
                };
                if round > 0 {
                    let found = series
                        .iter_mut()
                        .find(|x| x.station == s.key && x.case == *case);
                    if let Some(x) = found {
                        x.rounds.push(samples);
                    }
                    continue;
                }
                let stats = bench.gpu.voxel_stats().unwrap_or_default();
                let samples_per_pixel = bench.gpu.samples();
                let counts = bench.counts(s, case)?;
                series.push(Series {
                    station: s.key,
                    title: s.title,
                    case: case.clone(),
                    drawn_chunks: stats.drawn_chunks,
                    draw_calls: stats.draw_calls,
                    samples_per_pixel,
                    counts,
                    memory: bench.gpu.gpu_memory().unwrap_or_default(),
                    pages: bench.gpu.chunk_pages().unwrap_or_default(),
                    rounds: vec![samples],
                });
            }
            if round == 0
                && bench
                    .now
                    .as_ref()
                    .is_some_and(|c| !unusable.contains(&c.key()) && c.problem(bench.gpu).is_none())
            {
                // 采样之后再截图，读回画面的开销不进数字。
                let shot = dir.join(format!("{}.png", s.key));
                bench.draw(s, 0, Some(&shot))?;
            }
            eprintln!("第 {}/{} 遍，机位 {} 完成", round + 1, plan.rounds, s.title);
        }
    }
    if series
        .iter()
        .any(|s| s.case.layered() && s.rounds.iter().flatten().any(|f| f.passes.is_empty()))
    {
        notes.push("缺少分段计时，无法逐帧核对高档和最高档的全局光照和远景通道。".into());
    }
    Ok((series, notes))
}
