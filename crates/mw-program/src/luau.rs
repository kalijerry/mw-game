//! 把程序写成固定写法的 Luau。[`crate::from_luau`] 认的就是这里写出的形式。

use crate::text::quote;
use crate::{Check, Program, Stmt, Test};

fn labels(list: &[String]) -> String {
    match list {
        [one] => quote(one),
        many => {
            let inner: Vec<String> = many.iter().map(|l| quote(l)).collect();
            format!("{{ {} }}", inner.join(", "))
        }
    }
}

fn compare(test: Test) -> &'static str {
    match test {
        Test::Less => "<",
        Test::AtLeast => ">=",
    }
}

fn condition(check: &Check) -> String {
    match check {
        Check::Stock {
            labels: l,
            filter,
            test,
            n,
        } => format!(
            "count({}, {}) {} {n}",
            labels(l),
            quote(&filter.encode()),
            compare(*test)
        ),
        Check::Stalled { labels: l, why } => {
            format!("stalled({}, {})", labels(l), quote(why.words().1))
        }
        Check::Signal { test, level } => format!("signal() {} {level}", compare(*test)),
    }
}

fn body(stmts: &[Stmt], depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    for stmt in stmts {
        match stmt {
            Stmt::Move(m) => {
                let mut options = Vec::new();
                if let Some(rule) = &m.filter {
                    options.push(format!("filter = {}", quote(&rule.encode())));
                }
                for (name, value) in [("batch", m.batch), ("keep", m.keep), ("upto", m.upto)] {
                    if let Some(v) = value {
                        options.push(format!("{name} = {v}"));
                    }
                }
                let options = if options.is_empty() {
                    String::new()
                } else {
                    format!(", {{ {} }}", options.join(", "))
                };
                let (from, to) = (labels(&m.from), labels(&m.to));
                out.push_str(&format!("{pad}move({from}, {to}{options})\n"));
            }
            Stmt::Switch { labels: l, on } => {
                let call = if *on { "start" } else { "stop" };
                out.push_str(&format!("{pad}{call}({})\n", labels(l)));
            }
            Stmt::Restock { item, upto } => {
                let item = quote(&item.encode());
                out.push_str(&format!("{pad}restock({item}, {upto})\n"));
            }
            Stmt::Feed(l) => out.push_str(&format!("{pad}feed({})\n", labels(l))),
            Stmt::Emit(level) => out.push_str(&format!("{pad}emit({level})\n")),
            Stmt::If(i) => {
                out.push_str(&format!("{pad}if {} then\n", condition(&i.check)));
                body(&i.then, depth + 1, out);
                if !i.other.is_empty() {
                    out.push_str(&format!("{pad}else\n"));
                    body(&i.other, depth + 1, out);
                }
                out.push_str(&format!("{pad}end\n"));
            }
        }
    }
}

/// 写成 Luau。`move` 与 `count` 是控制器提供给脚本的两个函数。
pub fn to_luau(program: &Program) -> String {
    let mut out = String::new();
    for t in &program.triggers {
        out.push_str(&format!("every({}, function()\n", t.every));
        body(&t.body, 1, &mut out);
        out.push_str("end)\n");
    }
    out
}
