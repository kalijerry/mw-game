//! “任选几件”：一条无序配方声明展开成每种选法各一条普通配方，合成、查询和自动下单都不用改。

use std::collections::HashSet;

use crate::recipe_data::Entry;
use crate::DataError;

/// 一条声明最多展开出的配方数。
const MAX: usize = 64;

/// 没写 `choose` 的条目原样返回。展开出的标识是 `原标识.序号`，序号从 1 起。
pub(super) fn expand(entry: Entry) -> Result<Vec<Entry>, DataError> {
    let Some(k) = entry.choose else {
        return Ok(vec![entry]);
    };
    let fail = |why: &str| Err(DataError(format!("配方 {}：{why}", entry.id)));
    let Some(list) = entry.shapeless.as_ref() else {
        return fail("choose 只能配 shapeless");
    };
    let n = list.len();
    if list.iter().collect::<HashSet<_>>().len() != n {
        return fail("任选的配料不能重复");
    }
    if k == 0 || k > n {
        return fail("choose 须在 1 和配料种数之间");
    }
    // 按下标从小到大枚举组合。
    let mut picks: Vec<Vec<usize>> = vec![Vec::new()];
    for _ in 0..k {
        picks = picks
            .into_iter()
            .flat_map(|p| {
                let from = p.last().map_or(0, |&i| i + 1);
                (from..n).map(move |i| [p.as_slice(), &[i]].concat())
            })
            .collect();
        if picks.len() > MAX * n {
            return fail("展开的配方太多");
        }
    }
    if picks.len() > MAX {
        return fail("展开的配方太多");
    }
    Ok(picks
        .into_iter()
        .enumerate()
        .map(|(at, pick)| {
            let mut e = entry.clone();
            e.id = format!("{}.{}", entry.id, at + 1);
            e.choose = None;
            e.shapeless = Some(pick.into_iter().map(|i| list[i].clone()).collect());
            e
        })
        .collect())
}
