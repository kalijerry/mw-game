//! 投料开工、取成品：点名的机器（`MW_AUDIT_LIST`）里配方只要物品的，逐台接上创造电源，
//! 手持原料右键放进去，等出货，再空手潜行右键取走。停在哪一步就把机器的状态行记下来。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, Coord, AIR};

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 投料开工与取成品".into());
    a.game.set_flying(false);
    a.mode(Mode::Survival)?;
    a.shot("50-chain-before")?;
    let blocks: Vec<(BlockId, String)> = (1..a.game.registry().len() as u32)
        .map(BlockId)
        .filter_map(|id| Some((id, a.game.registry().def(id)?.name.clone())))
        .filter(|(_, n)| n.matches(':').count() == 1 && super::listed(n))
        .collect();
    for (id, name) in blocks {
        let short = name.trim_start_matches("base:").to_owned();
        let items = a.game.items();
        let Some(recipe) = a.game.recipes().all().iter().find(|r| r.station == short) else {
            continue;
        };
        let inputs: Vec<(String, u32)> = recipe
            .ingredients()
            .iter()
            .map(|s| (items.get(s.item).key.clone(), s.count))
            .collect();
        let output = items.get(recipe.output.item).key.clone();
        // 创造电源右键换档，一档一档试到不过压为止。
        for clicks in 0..9 {
            if !run(a, id, &short, &inputs, &output, clicks)? {
                break;
            }
        }
    }
    Ok(())
}

/// 这台机器此刻的状态行。
fn status(a: &mut Audit, at: BlockPos) -> Result<String, String> {
    a.link.asked = Some((at, None));
    a.link.session.query_machine([at.x, at.y, at.z]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while a.link.asked.as_ref().is_some_and(|(_, d)| d.is_none()) {
        if std::time::Instant::now() > deadline {
            return Ok("问不到机器".into());
        }
        a.idle(1);
    }
    let data = a.link.asked.take().and_then(|(_, d)| d.flatten());
    let window = data.and_then(|d| mw_play::MachineWindow::decode(&d).ok());
    let items = a.game.items();
    Ok(window.map_or_else(
        || "没有机器窗口".into(),
        |w| {
            let status = a.game.window_status(&w, items);
            format!("{status}（出料 {:?}，料仓 {:?}）", w.outputs, w.inputs)
        },
    ))
}

fn aim_at(a: &mut Audit, at: BlockPos) {
    a.aim(Vec3::new(
        at.x as f32 + 0.5,
        at.y as f32 + 0.4,
        at.z as f32 + 0.5,
    ));
    a.wait_secs(0.6);
}

fn run(
    a: &mut Audit,
    id: BlockId,
    name: &str,
    inputs: &[(String, u32)],
    output: &str,
    clicks: u32,
) -> Result<bool, String> {
    let feet = a.game.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as Coord);
    let at = BlockPos::new(x + 2, y, z);
    a.clear()?;
    a.clear_around(at)?;
    let mut body = vec![[0, 0, 0]];
    if let Some(Body::Home(cells)) = a.game.registry().body(id) {
        body.extend(cells.iter().map(|c| c.at));
    }
    // 电从背面接：最靠后的一格脚下层，再往后一格电缆、两格电源。
    let back = body
        .iter()
        .filter(|c| c[1] == 0)
        .max_by_key(|c| (c[0], -c[2].abs()))
        .copied()
        .unwrap_or_default();
    let cable = at.offset([back[0] + 1, 0, back[2]]);
    let source = at.offset([back[0] + 2, 0, back[2]]);
    let tier = name
        .rsplit_once("_t")
        .and_then(|(_, t)| t.parse::<u8>().ok())
        .unwrap_or(1)
        .clamp(1, 5);
    let lookup = |a: &Audit, key: String| a.game.registry().lookup(&key);
    if let Some(wire) = lookup(a, format!("base:cable_t{tier}")) {
        a.put(cable, wire)?;
    }
    let creative = lookup(a, "base:creative_source".into()).ok_or("缺创造电源")?;
    a.put(source, creative)?;
    a.sync();
    // 走到电源旁边换档，再回原处。
    a.command(&format!("/tp {} {} {}", source.x, source.y, source.z - 2))?;
    a.wait_secs(0.8);
    aim_at(a, source);
    for _ in 0..clicks {
        a.frame(&FrameInput {
            slot_key: Some(8),
            ..FrameInput::default()
        });
        a.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        a.sync();
        a.sync();
    }
    a.command(&format!("/tp {x} {y} {z}"))?;
    a.wait_secs(0.8);
    a.put(at, id)?;
    a.sync();
    aim_at(a, at);
    for (item, count) in inputs {
        a.clear()?;
        a.give(item, *count)?;
        a.frame(&FrameInput {
            slot_key: Some(0),
            ..FrameInput::default()
        });
        a.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        a.sync();
        a.sync();
        if a.held_count() >= *count {
            let why = status(a, at)?;
            a.fail(&format!("{name} 右键放不进 {item}：{why}"));
            return finish(a, at, cable, source).map(|()| false);
        }
    }
    a.clear()?;
    let start = std::time::Instant::now();
    let mut done = false;
    let mut last = String::new();
    // 在跑的长工序多等一会儿。
    while (start.elapsed().as_secs() < 25 || last.starts_with("运行中"))
        && start.elapsed().as_secs() < 120
        && !done
    {
        a.wait_secs(1.);
        last = status(a, at)?;
        done = !last.contains("出料 []");
        if last.contains("过压") || last.contains("电压等级不符") {
            break;
        }
    }
    let volts = last.contains("过压") || last.contains("电压等级不符");
    if !done && volts && clicks < 8 {
        return finish(a, at, cable, source).map(|()| true);
    }
    if !done {
        a.fail(&format!("{name} 放了料不出货：{last}"));
        return finish(a, at, cable, source).map(|()| false);
    }
    aim_at(a, at);
    let mut sneak = FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    };
    sneak.movement.sneak = true;
    a.frame(&sneak);
    sneak.use_pressed = true;
    a.frame(&sneak);
    a.sync();
    a.sync();
    let got = a.held_count() > 0;
    if got {
        a.ok(&format!("{name} 投料、出货、取走 {output}"));
    } else {
        let after = status(a, at)?;
        a.fail(&format!("{name} 出了货但空手潜行右键取不走：{after}"));
    }
    finish(a, at, cable, source).map(|()| false)
}

fn finish(a: &mut Audit, at: BlockPos, cable: BlockPos, source: BlockPos) -> Result<(), String> {
    for pos in [source, cable, at] {
        a.put(pos, AIR)?;
    }
    a.sync();
    a.clear()
}
