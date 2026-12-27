//! 从固定写法的 Luau 读回程序。只认语法，不运行；别的写法一律报出所在行。

use crate::token::{lex, Tok, Tokens};
use crate::{
    validate, Check, Error, If, Move, Parsed, Program, Stall, Stmt, Test, Trigger, MAX_DEPTH,
};
use mw_filter::Rule;

const NOT_FIXED: &str = "这里不是能转回卡片和句式的固定写法";

fn string(t: &mut Tokens) -> Result<String, Error> {
    match t.peek() {
        Some(Tok::Str(s)) => {
            let s = s.clone();
            t.next();
            Ok(s)
        }
        _ => Err(t.error(NOT_FIXED)),
    }
}

fn expect(t: &mut Tokens, all: &[&str]) -> Result<(), Error> {
    for what in all {
        if !(t.word(what) || t.sym(what)) {
            return Err(t.error(NOT_FIXED));
        }
    }
    Ok(())
}

fn labels(t: &mut Tokens) -> Result<Vec<String>, Error> {
    if !t.sym("{") {
        return Ok(vec![string(t)?]);
    }
    let mut out = vec![string(t)?];
    while t.sym(",") && !matches!(t.peek(), Some(Tok::Sym("}"))) {
        out.push(string(t)?);
    }
    expect(t, &["}"])?;
    Ok(out)
}

fn rule(t: &mut Tokens) -> Result<Rule, Error> {
    let line = t.line();
    let text = string(t)?;
    Rule::parse(&text).map_err(|_| Error::new(line, "筛选规则读不懂"))
}

fn moving(t: &mut Tokens) -> Result<Move, Error> {
    expect(t, &["("])?;
    let from = labels(t)?;
    expect(t, &[","])?;
    let to = labels(t)?;
    let mut m = Move {
        from,
        to,
        filter: None,
        batch: None,
        keep: None,
        upto: None,
    };
    if t.sym(",") {
        expect(t, &["{"])?;
        while !t.sym("}") {
            let twice = if t.word("filter") {
                expect(t, &["="])?;
                m.filter.replace(rule(t)?).is_some()
            } else {
                let slot = if t.word("batch") {
                    &mut m.batch
                } else if t.word("keep") {
                    &mut m.keep
                } else if t.word("upto") {
                    &mut m.upto
                } else {
                    return Err(t.error(NOT_FIXED));
                };
                expect(t, &["="])?;
                slot.replace(t.number()?).is_some()
            };
            if twice {
                return Err(t.error("同一项写了两遍"));
            }
            if !t.sym(",") {
                expect(t, &["}"])?;
                break;
            }
        }
    }
    expect(t, &[")"])?;
    Ok(m)
}

fn compare(t: &mut Tokens) -> Result<Test, Error> {
    if t.sym("<") {
        return Ok(Test::Less);
    }
    expect(t, &[">="])?;
    Ok(Test::AtLeast)
}

fn level(t: &mut Tokens) -> Result<u8, Error> {
    let n = t.number()?;
    u8::try_from(n).map_err(|_| t.error("信号强度是 0 到 15"))
}

fn check(t: &mut Tokens) -> Result<Check, Error> {
    if t.word("signal") {
        expect(t, &["(", ")"])?;
        let test = compare(t)?;
        let level = level(t)?;
        return Ok(Check::Signal { test, level });
    }
    if t.word("stalled") {
        expect(t, &["("])?;
        let labels = labels(t)?;
        expect(t, &[","])?;
        let word = string(t)?;
        let why = Stall::WORDS.iter().find(|w| w.2 == word);
        let why = why.ok_or_else(|| t.error(NOT_FIXED))?.0;
        expect(t, &[")"])?;
        return Ok(Check::Stalled { labels, why });
    }
    expect(t, &["count", "("])?;
    let labels = labels(t)?;
    expect(t, &[","])?;
    let filter = rule(t)?;
    expect(t, &[")"])?;
    let test = compare(t)?;
    let n = t.number()?;
    Ok(Check::Stock {
        labels,
        filter,
        test,
        n,
    })
}

/// 只有调度控制器能用的单行语句。
fn dispatch(t: &mut Tokens) -> Result<Option<Stmt>, Error> {
    let on = t.word("start");
    let stmt = if on || t.word("stop") {
        expect(t, &["("])?;
        let labels = labels(t)?;
        Stmt::Switch { labels, on }
    } else if t.word("restock") {
        expect(t, &["("])?;
        let item = rule(t)?;
        expect(t, &[","])?;
        let upto = t.number()?;
        Stmt::Restock { item, upto }
    } else if t.word("feed") {
        expect(t, &["("])?;
        Stmt::Feed(labels(t)?)
    } else if t.word("emit") {
        expect(t, &["("])?;
        Stmt::Emit(level(t)?)
    } else {
        return Ok(None);
    };
    expect(t, &[")"])?;
    Ok(Some(stmt))
}

fn condition(t: &mut Tokens, depth: usize) -> Result<If, Error> {
    let check = check(t)?;
    expect(t, &["then"])?;
    let then = body(t, depth + 1)?;
    let other = if t.word("else") {
        body(t, depth + 1)?
    } else {
        Vec::new()
    };
    expect(t, &["end"])?;
    Ok(If { check, then, other })
}

/// 读到 `end` 或 `else` 之前。
fn body(t: &mut Tokens, depth: usize) -> Result<Vec<Stmt>, Error> {
    let mut out = Vec::new();
    loop {
        if matches!(t.peek(), Some(Tok::Word(w)) if w == "end" || w == "else") {
            return Ok(out);
        }
        if t.word("move") {
            out.push(Stmt::Move(moving(t)?));
        } else if t.word("if") {
            if depth >= MAX_DEPTH {
                return Err(t.error(format!("条件嵌套超过 {MAX_DEPTH} 层")));
            }
            out.push(Stmt::If(condition(t, depth)?));
        } else if let Some(stmt) = dispatch(t)? {
            out.push(stmt);
        } else {
            return Err(t.error(NOT_FIXED));
        }
    }
}

/// 读固定写法的 Luau。
pub fn from_luau(source: &str) -> Result<Parsed, Error> {
    parse(lex(source, "--")?)
}

// 第一版存档用两个字节记录规范文本长度。换行、缩进和转义可能使它超过源码上限。
fn parse_saved(source: &str) -> Result<Program, Error> {
    let tokens = crate::token::lex_limited(source, "--", usize::from(u16::MAX))?;
    Ok(parse(tokens)?.program)
}

/// 只用于控制器读档。超过源码上限时只接受写入器生成的规范形式。
pub fn from_saved_luau(source: &str) -> Result<Program, Error> {
    let program = parse_saved(source)?;
    let canonical = crate::to_luau(&program);
    if canonical != source {
        if source.len() > crate::MAX_TEXT {
            return Err(Error::new(0, "超长存档程序不是规范写法"));
        }
        // 保留原先能读的短写法，同时确认下次按规范写出仍能读回。
        check_encoding(&program, &canonical)?;
    }
    Ok(program)
}

/// 安装前检查结构和存档往返。卡片可直接构造程序，不能假定它来自限长源码。
pub fn validate_for_save(program: &Program) -> Result<(), Error> {
    validate(program)?;
    check_encoding(program, &crate::to_luau(program))
}

fn check_encoding(program: &Program, source: &str) -> Result<(), Error> {
    if parse_saved(source)? != *program {
        return Err(Error::new(0, "存档写法不能保留原程序"));
    }
    Ok(())
}

fn parse(tokens: Tokens) -> Result<Parsed, Error> {
    let comments = tokens.comments;
    let mut t = tokens.without_lines();
    let mut triggers = Vec::new();
    while t.peek().is_some() {
        expect(&mut t, &["every", "("])?;
        let every = t.number()?;
        expect(&mut t, &[",", "function", "(", ")"])?;
        let body = body(&mut t, 0)?;
        expect(&mut t, &["end", ")"])?;
        triggers.push(Trigger { every, body });
    }
    let program = Program { triggers };
    validate(&program)?;
    Ok(Parsed { program, comments })
}
