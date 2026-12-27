//! 零外部依赖的批跑单种子 JSON 递归下降解析器（保留 64 位 [`Coord`] 与种子精度）。

use super::{AttemptOutcome, SeedResult, StageMetric};
use mw_world::Coord;
use std::collections::BTreeMap;

enum Val {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Val>),
    Obj(BTreeMap<String, Val>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some(c) if c == b => {
                self.pos += 1;
                Ok(())
            }
            other => Err(format!(
                "偏移 {} 处期待 {:?}，得到 {other:?}",
                self.pos, b as char
            )),
        }
    }

    fn parse_val(&mut self) -> Result<Val, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_str().map(Val::Str),
            Some(b'[') => self.parse_arr(),
            Some(b'{') => self.parse_obj(),
            Some(b't') => self.parse_lit(b"true", Val::Bool(true)),
            Some(b'f') => self.parse_lit(b"false", Val::Bool(false)),
            Some(b'n') => self.parse_lit(b"null", Val::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_num(),
            other => Err(format!("偏移 {} 处非法 JSON 字符：{other:?}", self.pos)),
        }
    }

    fn parse_lit(&mut self, lit: &[u8], val: Val) -> Result<Val, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("偏移 {} 处非法字面量", self.pos))
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut s = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(s);
            }
            if b == b'\\' {
                self.push_escape(&mut s)?;
            } else if b < 0x80 {
                s.push(b as char);
            } else {
                self.push_utf8(&mut s)?;
            }
        }
        Err("字符串未闭合".to_owned())
    }

    fn push_escape(&mut self, s: &mut String) -> Result<(), String> {
        let esc = *self.bytes.get(self.pos).ok_or("字符串转义未闭合")?;
        self.pos += 1;
        let ch = match esc {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'b' => '\x08',
            b'f' => '\x0c',
            b'u' => {
                let raw = self.bytes.get(self.pos..self.pos + 4);
                let hex = raw.ok_or("unicode 转义过短")?;
                self.pos += 4;
                let text = std::str::from_utf8(hex).map_err(|_| "unicode 转义无效")?;
                let code = u32::from_str_radix(text, 16).map_err(|_| "unicode 转义无效")?;
                char::from_u32(code).ok_or("unicode 码点无效")?
            }
            _ => return Err(format!("未知转义 \\{}", esc as char)),
        };
        s.push(ch);
        Ok(())
    }

    fn push_utf8(&mut self, s: &mut String) -> Result<(), String> {
        let rest = &self.bytes[self.pos - 1..];
        let end = (1..=4)
            .find(|&n| rest.len() >= n && std::str::from_utf8(&rest[..n]).is_ok())
            .ok_or("无效 UTF-8")?;
        let ch = std::str::from_utf8(&rest[..end])
            .ok()
            .and_then(|t| t.chars().next())
            .ok_or("无效 UTF-8")?;
        self.pos += ch.len_utf8() - 1;
        s.push(ch);
        Ok(())
    }

    fn parse_num(&mut self) -> Result<Val, String> {
        let start = self.pos;
        let mut is_float = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'-' | b'+') {
                self.pos += 1;
            } else if matches!(b, b'.' | b'e' | b'E') {
                is_float = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "数字编码无效")?;
        if !is_float {
            if let Ok(i) = raw.parse::<i64>() {
                return Ok(Val::Int(i));
            }
        }
        raw.parse::<f64>()
            .map(Val::Float)
            .map_err(|_| format!("无效数字：{raw}"))
    }

    fn parse_arr(&mut self) -> Result<Val, String> {
        self.expect(b'[')?;
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Val::Arr(out));
        }
        loop {
            out.push(self.parse_val()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Val::Arr(out));
                }
                _ => return Err("数组缺少逗号或 ]".to_owned()),
            }
        }
    }

    fn parse_obj(&mut self) -> Result<Val, String> {
        self.expect(b'{')?;
        let mut out = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Val::Obj(out));
        }
        loop {
            let k = self.parse_str()?;
            self.expect(b':')?;
            out.insert(k, self.parse_val()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Val::Obj(out));
                }
                _ => return Err("对象缺少逗号或 }".to_owned()),
            }
        }
    }
}

fn req<'a>(m: &'a BTreeMap<String, Val>, k: &str) -> Result<&'a Val, String> {
    m.get(k).ok_or_else(|| format!("缺少字段：{k}"))
}
macro_rules! want {
    ($v:expr, $p:pat => $e:expr, $msg:expr) => {
        match $v {
            $p => Ok($e),
            _ => Err($msg.to_owned()),
        }
    };
}
fn as_obj(v: &Val) -> Result<&BTreeMap<String, Val>, String> {
    want!(v, Val::Obj(m) => m, "期待 JSON 对象")
}
fn as_arr(v: &Val) -> Result<&[Val], String> {
    want!(v, Val::Arr(a) => a, "期待 JSON 数组")
}
fn as_str(v: &Val) -> Result<String, String> {
    want!(v, Val::Str(s) => s.clone(), "期待字符串")
}
fn as_opt_str(v: Option<&Val>) -> Result<Option<String>, String> {
    match v {
        None | Some(Val::Null) => Ok(None),
        Some(x) => as_str(x).map(Some),
    }
}
fn as_bool(v: &Val) -> Result<bool, String> {
    want!(v, Val::Bool(b) => *b, "期待布尔值")
}
fn as_i64(v: &Val) -> Result<i64, String> {
    want!(v, Val::Int(i) => *i, "期待整数")
}
fn as_f64(v: &Val) -> Result<f64, String> {
    match v {
        Val::Float(f) => Ok(*f),
        Val::Int(i) => Ok(*i as f64),
        _ => Err("期待数值".to_owned()),
    }
}
fn as_opt_pos(v: Option<&Val>) -> Result<Option<[Coord; 3]>, String> {
    match v {
        None | Some(Val::Null) => Ok(None),
        Some(Val::Arr(a)) if a.len() == 3 => {
            Ok(Some([as_i64(&a[0])?, as_i64(&a[1])?, as_i64(&a[2])?]))
        }
        _ => Err("期待 3 元整数坐标数组或 null".to_owned()),
    }
}

/// 从 JSON 文本解析单种子结果 [`SeedResult`]。
pub fn seed_from_json(text: &str) -> Result<SeedResult, String> {
    let mut p = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let root = p.parse_val()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("偏移 {} 处存在多余内容", p.pos));
    }
    let m = as_obj(&root)?;
    let mut attempts = Vec::new();
    for av in as_arr(req(m, "attempts")?)? {
        let am = as_obj(av)?;
        let mut stages = Vec::new();
        for sv in as_arr(req(am, "stages")?)? {
            let sm = as_obj(sv)?;
            stages.push(StageMetric {
                era: as_str(req(sm, "era")?)?,
                name: as_str(req(sm, "name")?)?,
                game_secs: as_f64(req(sm, "game_secs")?)?,
                wall_secs: as_f64(req(sm, "wall_secs")?)?,
                done: as_bool(req(sm, "done")?)?,
                stuck: as_opt_str(sm.get("stuck"))?,
                stuck_pos: as_opt_pos(sm.get("stuck_pos"))?,
                deaths: u32::try_from(as_i64(req(sm, "deaths")?)?).map_err(|_| "deaths")?,
                pulled: u64::try_from(as_i64(req(sm, "pulled")?)?).map_err(|_| "pulled")?,
            });
        }
        let att_no = u32::try_from(as_i64(req(am, "attempt")?)?).map_err(|_| "attempt 越界")?;
        attempts.push(AttemptOutcome {
            attempt: att_no,
            passed: as_bool(req(am, "passed")?)?,
            game_secs: as_f64(req(am, "game_secs")?)?,
            wall_secs: as_f64(req(am, "wall_secs")?)?,
            stuck_stage: as_opt_str(am.get("stuck_stage"))?,
            stuck_reason: as_opt_str(am.get("stuck_reason"))?,
            stuck_pos: as_opt_pos(am.get("stuck_pos"))?,
            stages,
        });
    }
    Ok(SeedResult {
        seed: as_i64(req(m, "seed")?)?,
        target: as_str(req(m, "target")?)?,
        passed: as_bool(req(m, "passed")?)?,
        first_try_passed: as_bool(req(m, "first_try_passed")?)?,
        attempts,
    })
}
