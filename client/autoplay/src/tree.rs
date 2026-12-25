//! `--plan`：打印做法树。

use mw_autoplay::bot::Bot;

/// 打印一样东西的最省做法树。
pub(crate) fn plan(bot: &Bot, item: &str, depth: usize) {
    let pad = "  ".repeat(depth);
    let best = bot.book.ways(item).iter().min_by(|a, b| {
        bot.book
            .way_cost(&bot.items, a)
            .total_cmp(&bot.book.way_cost(&bot.items, b))
    });
    let Some(w) = best else {
        println!("{pad}{item}：没有来源");
        return;
    };
    println!(
        "{pad}{item}（约 {:.0} 秒）← {:?}",
        bot.book.cost(item),
        w.how
    );
    if depth < 12 {
        for (k, n) in &w.inputs {
            println!("{pad}  ×{n}");
            plan(bot, k, depth + 1);
        }
    }
}
