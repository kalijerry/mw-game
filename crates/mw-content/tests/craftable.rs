//! 把每条手工配方照样摆进合成格，确认玩家真的合得出来。

use mw_items::{Grid, ItemStack, Kind};

/// 照配方摆好的合成格。放不进工作台的返回 `None`。
fn arranged(kind: &Kind, small: bool) -> Option<Grid> {
    let side = if small { 2 } else { 3 };
    let mut grid = Grid::new(side, side);
    let cells: Vec<(usize, _)> = match kind {
        Kind::Shaped { w, h, cells } => {
            if *w > side || *h > side {
                return None;
            }
            let at = |(i, c): (usize, &Option<_>)| Some((i / w * side + i % w, (*c)?));
            cells.iter().enumerate().filter_map(at).collect()
        }
        Kind::Shapeless(list) => {
            if list.len() > side * side {
                return None;
            }
            list.iter().copied().enumerate().collect()
        }
        Kind::Process { .. } => return None,
    };
    for (i, item) in cells {
        grid.cells.set(i, Some(ItemStack::new(item, 1)));
    }
    Some(grid)
}

#[test]
fn every_grid_recipe_can_be_laid_out_and_crafted() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut bad = Vec::new();
    for r in recipes.all() {
        if !matches!(r.station.as_str(), "hand" | "workbench") {
            continue;
        }
        // 摆得下 2×2 的，随身格也要合得出，不只工作台。
        let sides = [
            (r.station == "hand" || r.fits_grid(2), true),
            (r.station == "workbench", false),
        ];
        for (_, small) in sides.into_iter().filter(|(on, _)| *on) {
            let got = arranged(&r.kind, small).map(|g| g.find(&recipes).cloned());
            let at = if small { "随身格" } else { "工作台" };
            match got {
                Some(Some(found)) if found.output.item == r.output.item => {}
                Some(Some(found)) => bad.push(format!("{} 在{at}摆出来却是 {}", r.id, found.id)),
                Some(None) => bad.push(format!(
                    "{} 在{at}摆好了却合不出 {}",
                    r.id,
                    items.get(r.output.item).key
                )),
                None => bad.push(format!("{} 摆不进{at}：{:?}", r.id, r.kind)),
            }
        }
    }
    assert!(bad.is_empty(), "玩家合不出来的配方：\n{}", bad.join("\n"));
}
