//! `--plan`：打印做法树。

use mw_autoplay::bot::Bot;
use std::collections::BTreeSet;
use std::fmt::Write;

const MAX_DEPTH: usize = 12;

struct PlanNode {
    cost: f64,
    how: String,
    inputs: Vec<(String, u32)>,
}

/// 打印一样东西的最省做法树。
pub(crate) fn plan(bot: &Bot, item: &str, depth: usize) {
    let text = format_plan(item, depth, &|name| {
        let best = bot.book.ways(name).iter().min_by(|a, b| {
            bot.book
                .way_cost(&bot.items, a)
                .total_cmp(&bot.book.way_cost(&bot.items, b))
        })?;
        Some(PlanNode {
            cost: bot.book.cost(name),
            how: format!("{:?}", best.how),
            inputs: best.inputs.clone(),
        })
    });
    print!("{text}");
}

fn format_plan(item: &str, depth: usize, pick: &impl Fn(&str) -> Option<PlanNode>) -> String {
    let mut out = String::new();
    let mut visiting = BTreeSet::new();
    write_plan(&mut out, item, depth, pick, &mut visiting);
    out
}

fn write_plan(
    out: &mut String,
    item: &str,
    depth: usize,
    pick: &impl Fn(&str) -> Option<PlanNode>,
    visiting: &mut BTreeSet<String>,
) {
    let pad = "  ".repeat(depth);
    if !visiting.insert(item.to_owned()) {
        let _ = writeln!(out, "{pad}{item}（检测到循环）");
        return;
    }
    let Some(node) = pick(item) else {
        let _ = writeln!(out, "{pad}{item}：没有来源");
        visiting.remove(item);
        return;
    };
    let _ = writeln!(out, "{pad}{item}（约 {:.0} 秒）← {}", node.cost, node.how);
    if depth < MAX_DEPTH {
        for (k, n) in &node.inputs {
            let _ = writeln!(out, "{pad}  ×{n}");
            write_plan(out, k, depth + 1, pick, visiting);
        }
    }
    visiting.remove(item);
}

#[cfg(test)]
mod tests {
    use super::{format_plan, PlanNode};

    #[test]
    fn detects_self_cycle() {
        let out = format_plan("a", 0, &|name| match name {
            "a" => Some(PlanNode {
                cost: 1.0,
                how: "Grid(\"self\")".to_owned(),
                inputs: vec![("a".to_owned(), 1)],
            }),
            _ => None,
        });
        assert!(out.contains("a（约 1 秒）← Grid(\"self\")"), "{out}");
        assert!(out.contains("  a（检测到循环）"), "{out}");
        assert_eq!(out.matches("检测到循环").count(), 1, "{out}");
        assert_eq!(out.matches("←").count(), 1, "{out}");
    }

    #[test]
    fn detects_mutual_cycle() {
        let out = format_plan("a", 0, &|name| match name {
            "a" => Some(PlanNode {
                cost: 2.0,
                how: "Grid(\"a_from_b\")".to_owned(),
                inputs: vec![("b".to_owned(), 2)],
            }),
            "b" => Some(PlanNode {
                cost: 3.0,
                how: "Grid(\"b_from_a\")".to_owned(),
                inputs: vec![("a".to_owned(), 1)],
            }),
            _ => None,
        });
        assert!(out.contains("a（约 2 秒）← Grid(\"a_from_b\")"), "{out}");
        assert!(out.contains("  b（约 3 秒）← Grid(\"b_from_a\")"), "{out}");
        assert!(out.contains("    a（检测到循环）"), "{out}");
        assert_eq!(out.matches("检测到循环").count(), 1, "{out}");
        assert_eq!(out.matches("←").count(), 2, "{out}");
    }

    #[test]
    fn allows_shared_acyclic_dependency() {
        let out = format_plan("a", 0, &|name| match name {
            "a" => Some(PlanNode {
                cost: 4.0,
                how: "Grid(\"a\")".to_owned(),
                inputs: vec![("b".to_owned(), 1), ("c".to_owned(), 1)],
            }),
            "b" | "c" => Some(PlanNode {
                cost: 2.0,
                how: format!("Grid(\"{name}\")"),
                inputs: vec![("d".to_owned(), 1)],
            }),
            _ => None,
        });
        assert!(!out.contains("检测到循环"), "{out}");
        assert_eq!(out.matches("d：没有来源").count(), 2, "{out}");
    }
}
