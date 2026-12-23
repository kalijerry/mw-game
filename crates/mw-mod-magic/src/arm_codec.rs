//! 注谐机械臂的二进制存档。

use crate::arm::{materials, InfusionArm, Job};
use crate::table_craft::INFUSION_RECIPES;
use crate::tuning::ARM_TIERS;

const VERSION: u8 = 2;
/// 存档里表示“没有”的配方序号。
const NONE: u8 = u8::MAX;
const BAD: &str = "机械臂存档无效";

pub(crate) fn encode(arm: &InfusionArm) -> Vec<u8> {
    let mut out = vec![VERSION, arm.tier, u8::from(arm.powered)];
    out.push(arm.recipe.map_or(NONE, |i| i as u8));
    out.extend(arm.batch.to_le_bytes());
    match arm.job {
        Some(j) => {
            out.extend([j.recipe as u8, j.step as u8]);
            out.extend(j.waited_ms.to_le_bytes());
        }
        None => out.push(NONE),
    }
    out
}

pub(crate) fn decode(bytes: &[u8]) -> Result<InfusionArm, String> {
    let [VERSION, tier, powered, recipe, rest @ ..] = bytes else {
        return Err(BAD.into());
    };
    let (place_ms, _) = *ARM_TIERS.get(usize::from(*tier)).ok_or(BAD)?;
    let known = |i: u8| (usize::from(i) < INFUSION_RECIPES.len()).then(|| usize::from(i));
    let recipe = match *recipe {
        NONE => None,
        i => Some(known(i).ok_or(BAD)?),
    };
    let (batch, rest) = rest.split_first_chunk::<4>().ok_or(BAD)?;
    let job = match rest {
        [NONE] => None,
        [r, step, waited @ ..] => {
            let recipe = known(*r).ok_or(BAD)?;
            let step = usize::from(*step);
            let waited_ms = u64::from_le_bytes(waited.try_into().map_err(|_| BAD)?);
            if step > materials(&INFUSION_RECIPES[recipe]).len() || waited_ms > place_ms {
                return Err(BAD.into());
            }
            Some(Job {
                recipe,
                step,
                waited_ms,
            })
        }
        _ => return Err(BAD.into()),
    };
    Ok(InfusionArm {
        tier: *tier,
        recipe,
        job,
        batch: u32::from_le_bytes(*batch),
        powered: *powered != 0,
    })
}
