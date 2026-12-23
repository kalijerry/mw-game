//! 安全有界模式匹配器：纯标准库 Thompson NFA 引擎，严禁回溯与外部正则依赖。
//!
//! 限制模式长度与最大步数，确保任意输入在严格线性时间内返回，杜绝灾难性回溯。

use std::fmt;

use super::regex_parse::compile_nfa;

/// 正则模式最大字符长度。
pub const MAX_REGEX_LEN: usize = 64;
/// 单次匹配允许推进的 NFA 状态转移上限。
pub const MAX_REGEX_STEPS: usize = 4096;
/// 编译后允许的最大 NFA 状态数。
pub(super) const MAX_REGEX_STATES: usize = 160;

/// 安全有界正则编译错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegexError {
    /// 空模式。
    Empty,
    /// 超出 [`MAX_REGEX_LEN`] 长度上限。
    TooLong,
    /// 语法错误（未闭合括号/字符类、悬空量词等）。
    InvalidSyntax,
    /// 编译后状态数超限。
    TooComplex,
}

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty regex pattern"),
            Self::TooLong => f.write_str("regex pattern exceeds max length"),
            Self::InvalidSyntax => f.write_str("invalid regex syntax"),
            Self::TooComplex => f.write_str("regex exceeds state budget"),
        }
    }
}

impl std::error::Error for RegexError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CharPred {
    Any,
    Literal(char),
    Digit,
    Word,
    Space,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

impl CharPred {
    fn matches(&self, c: char) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(target) => c == *target,
            Self::Digit => c.is_ascii_digit(),
            Self::Word => c.is_alphanumeric() || c == '_',
            Self::Space => c.is_whitespace(),
            Self::Class { negated, ranges } => {
                let hit = ranges.iter().any(|&(lo, hi)| c >= lo && c <= hi);
                if *negated {
                    !hit
                } else {
                    hit
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum State {
    Match,
    Step(CharPred, usize),
    Split(usize, usize),
    AnchorStart(usize),
    AnchorEnd(usize),
}

/// 已编译的安全有界正则自动机（大小写不敏感）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundedRegex {
    states: Vec<State>,
    start: usize,
    anchored_start: bool,
}

impl BoundedRegex {
    /// 编译正则模式；超过 [`MAX_REGEX_LEN`] 字符或语法非法时返回 [`RegexError`]。
    pub fn compile(pattern: &str) -> Result<Self, RegexError> {
        let lower: Vec<char> = pattern.to_lowercase().chars().collect();
        if lower.is_empty() {
            return Err(RegexError::Empty);
        }
        if lower.len() > MAX_REGEX_LEN {
            return Err(RegexError::TooLong);
        }
        let (states, start) = compile_nfa(&lower)?;
        let anchored_start = matches!(states.get(start), Some(State::AnchorStart(_)));
        Ok(Self {
            states,
            start,
            anchored_start,
        })
    }

    /// 以非回溯 Thompson NFA 匹配目标文本（大小写不敏感、严格步数有界）。
    pub fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.to_lowercase().chars().collect();
        let n = self.states.len();
        let mut cur = vec![false; n];
        let mut next = vec![false; n];
        let mut stack = Vec::with_capacity(n);
        let mut steps = 0usize;

        if !self.add_closure(
            self.start,
            true,
            chars.is_empty(),
            &mut cur,
            &mut stack,
            &mut steps,
        ) {
            return false;
        }
        if self.has_match(&cur) {
            return true;
        }
        for (idx, &ch) in chars.iter().enumerate() {
            next.fill(false);
            let at_end = idx + 1 == chars.len();
            for (s, active) in cur.iter().enumerate() {
                if !*active {
                    continue;
                }
                if let State::Step(pred, target) = &self.states[s] {
                    if pred.matches(ch)
                        && !self
                            .add_closure(*target, false, at_end, &mut next, &mut stack, &mut steps)
                    {
                        return false;
                    }
                }
            }
            if !self.anchored_start
                && !self.add_closure(self.start, false, at_end, &mut next, &mut stack, &mut steps)
            {
                return false;
            }
            std::mem::swap(&mut cur, &mut next);
            if self.has_match(&cur) {
                return true;
            }
        }
        false
    }

    fn add_closure(
        &self,
        start: usize,
        at_start: bool,
        at_end: bool,
        dst: &mut [bool],
        stack: &mut Vec<usize>,
        steps: &mut usize,
    ) -> bool {
        stack.clear();
        stack.push(start);
        while let Some(s) = stack.pop() {
            *steps += 1;
            if *steps > MAX_REGEX_STEPS {
                return false;
            }
            if dst[s] {
                continue;
            }
            dst[s] = true;
            match self.states[s] {
                State::Split(a, b) => {
                    stack.push(b);
                    stack.push(a);
                }
                State::AnchorStart(t) if at_start => stack.push(t),
                State::AnchorEnd(t) if at_end => stack.push(t),
                _ => {}
            }
        }
        true
    }

    fn has_match(&self, active: &[bool]) -> bool {
        active
            .iter()
            .enumerate()
            .any(|(i, &on)| on && matches!(self.states[i], State::Match))
    }
}
