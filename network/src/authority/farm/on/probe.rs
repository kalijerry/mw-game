//! 土壤探针：读数与单机同一份规则（`FarmHost::probe`），结果只发给本人。
use super::plan::bp;
use super::plant_plan::PlantCtx;
use anyhow::{bail, Result};
use mw_mod_farm::host::{crop_stage_of, Readout, Stall};

pub(super) fn probe(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    let down = i32::from(crop_stage_of(ctx.name).is_some());
    let ground = bp([ctx.pos[0], ctx.pos[1] - mw_coord::coord(down), ctx.pos[2]]);
    let Some(read) = ctx.draft.probe(ctx.grid, ctx.env, ground, ctx.now) else {
        return Ok(false);
    };
    ctx.chat.tell(ctx.player, text(read))?;
    // 读数不改任何东西，没有可提交的；和其他只给提示的右键一样按未执行回执。
    bail!("soil probe only reads")
}

fn text(r: Readout) -> String {
    let moist = if r.moist { "湿润" } else { "干燥" };
    let lit = if r.lit {
        "光照充足"
    } else {
        "光照不足"
    };
    let stall = match r.stall {
        None => "",
        Some(Stall::Dry) => "，停工：缺水",
        Some(Stall::Dark) => "，停工：缺光",
        Some(Stall::Nutrient) => "，停工：养分不足",
        Some(Stall::Climate) => "，停工：气候不适",
        Some(Stall::Substrate) => "，停工：缺基质",
    };
    format!("土壤探针：养分 {}/100，{moist}，{lit}{stall}", r.nutrient)
}
