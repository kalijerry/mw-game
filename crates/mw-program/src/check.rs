//! 结构限额与名字检查，三种写法共用。

use crate::{Check, Error, Program, Stmt, MAX_DEPTH, MAX_LABEL, MAX_STATEMENTS, MAX_TRIGGERS};
use mw_filter::{Cond, Join, Mode, Rule, MAX_CARDS};

fn label(name: &str) -> Result<(), Error> {
    let bad = |c: char| c.is_whitespace() || c.is_control() || "\",，、\\#".contains(c);
    if name.is_empty() || name.chars().count() > MAX_LABEL || name.chars().any(bad) {
        return Err(Error::new(0, format!("名字“{name}”不能用")));
    }
    Ok(())
}

fn labels(list: &[String]) -> Result<(), Error> {
    if list.is_empty() {
        return Err(Error::new(0, "缺少名字"));
    }
    list.iter().try_for_each(|l| label(l))
}

fn rule(rule: &Rule) -> Result<(), Error> {
    if rule.cards.is_empty() || rule.cards.len() > MAX_CARDS {
        return Err(Error::new(0, "筛选条件的个数不对"));
    }
    if rule.cards.len() == 1 && rule.join != Join::All {
        return Err(Error::new(0, "只有一个条件时组合方式固定为全部"));
    }
    Ok(())
}

fn level(level: u8) -> Result<(), Error> {
    if level > 15 {
        return Err(Error::new(0, "信号强度是 0 到 15"));
    }
    Ok(())
}

fn condition(check: &Check) -> Result<(), Error> {
    match check {
        Check::Stock {
            labels: l, filter, ..
        } => labels(l).and_then(|()| rule(filter)),
        Check::Stalled { labels: l, .. } => labels(l),
        Check::Signal { level: n, .. } => level(*n),
    }
}

fn body(list: &[Stmt], depth: usize, count: &mut usize) -> Result<(), Error> {
    for stmt in list {
        *count += 1;
        if *count > MAX_STATEMENTS {
            return Err(Error::new(0, format!("语句超过 {MAX_STATEMENTS} 条")));
        }
        match stmt {
            Stmt::Move(m) => {
                labels(&m.from)?;
                labels(&m.to)?;
                m.filter.as_ref().map_or(Ok(()), rule)?;
                if m.batch == Some(0) || m.upto == Some(0) {
                    return Err(Error::new(0, "每次数量和补到数量要大于 0"));
                }
            }
            Stmt::If(i) => {
                if depth >= MAX_DEPTH {
                    return Err(Error::new(0, format!("条件嵌套超过 {MAX_DEPTH} 层")));
                }
                condition(&i.check)?;
                body(&i.then, depth + 1, count)?;
                body(&i.other, depth + 1, count)?;
            }
            Stmt::Switch { labels: l, .. } | Stmt::Feed(l) => labels(l)?,
            Stmt::Restock { item, upto } => {
                rule(item)?;
                let single = item.mode == Mode::White && item.cards.len() == 1;
                if !single || item.cards[0].not || !matches!(item.cards[0].cond, Cond::Item(_)) {
                    return Err(Error::new(0, "补单只能指一种物品"));
                }
                if *upto == 0 {
                    return Err(Error::new(0, "补到数量要大于 0"));
                }
            }
            Stmt::Emit(n) => level(*n)?,
        }
    }
    Ok(())
}

/// 检查一份程序是否在限额内。卡片界面保存前也要过这一关。
pub fn validate(program: &Program) -> Result<(), Error> {
    if program.triggers.len() > MAX_TRIGGERS {
        return Err(Error::new(0, format!("定时超过 {MAX_TRIGGERS} 个")));
    }
    let mut count = 0;
    for t in &program.triggers {
        if t.every == 0 {
            return Err(Error::new(0, "间隔至少 1 秒"));
        }
        body(&t.body, 0, &mut count)?;
    }
    Ok(())
}
