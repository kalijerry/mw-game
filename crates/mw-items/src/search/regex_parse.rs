//! 安全有界正则的递归下降编译器：将受限语法编译为 Thompson NFA 状态表。

use super::regex::{CharPred, RegexError, State, MAX_REGEX_STATES};

pub(super) fn compile_nfa(chars: &[char]) -> Result<(Vec<State>, usize), RegexError> {
    let mut c = Compiler {
        chars,
        pos: 0,
        states: Vec::new(),
    };
    let frag = c.parse_alt()?;
    if c.pos != chars.len() {
        return Err(RegexError::InvalidSyntax);
    }
    let accept = c.push(State::Match)?;
    c.patch(frag.outs, accept);
    Ok((c.states, frag.start))
}

struct Frag {
    start: usize,
    outs: Vec<Patch>,
}

#[derive(Clone, Copy)]
enum Patch {
    Step(usize),
    SplitB(usize),
    Anchor(usize),
}

struct Compiler<'a> {
    chars: &'a [char],
    pos: usize,
    states: Vec<State>,
}

impl Compiler<'_> {
    fn push(&mut self, state: State) -> Result<usize, RegexError> {
        if self.states.len() >= MAX_REGEX_STATES {
            return Err(RegexError::TooComplex);
        }
        let id = self.states.len();
        self.states.push(state);
        Ok(id)
    }

    fn patch(&mut self, outs: Vec<Patch>, target: usize) {
        for p in outs {
            match p {
                Patch::Step(i) => {
                    if let State::Step(_, t) = &mut self.states[i] {
                        *t = target;
                    }
                }
                Patch::SplitB(i) => {
                    if let State::Split(_, b) = &mut self.states[i] {
                        *b = target;
                    }
                }
                Patch::Anchor(i) => match &mut self.states[i] {
                    State::AnchorStart(t) | State::AnchorEnd(t) => *t = target,
                    _ => {}
                },
            }
        }
    }

    fn parse_alt(&mut self) -> Result<Frag, RegexError> {
        let mut left = self.parse_concat()?;
        while self.pos < self.chars.len() && self.chars[self.pos] == '|' {
            self.pos += 1;
            let right = self.parse_concat()?;
            let split = self.push(State::Split(left.start, right.start))?;
            left.outs.extend(right.outs);
            left = Frag {
                start: split,
                outs: left.outs,
            };
        }
        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<Frag, RegexError> {
        let mut acc: Option<Frag> = None;
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c == ')' || c == '|' {
                break;
            }
            let next = self.parse_quantified()?;
            acc = Some(match acc {
                None => next,
                Some(prev) => {
                    self.patch(prev.outs, next.start);
                    Frag {
                        start: prev.start,
                        outs: next.outs,
                    }
                }
            });
        }
        acc.ok_or(RegexError::InvalidSyntax)
    }

    fn parse_quantified(&mut self) -> Result<Frag, RegexError> {
        let mut frag = self.parse_atom()?;
        while self.pos < self.chars.len() {
            match self.chars[self.pos] {
                '*' => {
                    self.pos += 1;
                    let split = self.push(State::Split(frag.start, 0))?;
                    self.patch(frag.outs, split);
                    frag = Frag {
                        start: split,
                        outs: vec![Patch::SplitB(split)],
                    };
                }
                '+' => {
                    self.pos += 1;
                    let split = self.push(State::Split(frag.start, 0))?;
                    self.patch(frag.outs, split);
                    frag = Frag {
                        start: frag.start,
                        outs: vec![Patch::SplitB(split)],
                    };
                }
                '?' => {
                    self.pos += 1;
                    let split = self.push(State::Split(frag.start, 0))?;
                    let mut outs = frag.outs;
                    outs.push(Patch::SplitB(split));
                    frag = Frag { start: split, outs };
                }
                _ => break,
            }
        }
        Ok(frag)
    }

    fn parse_atom(&mut self) -> Result<Frag, RegexError> {
        let c = self.chars[self.pos];
        match c {
            '*' | '+' | '?' | ')' | '|' => Err(RegexError::InvalidSyntax),
            '^' => {
                self.pos += 1;
                let id = self.push(State::AnchorStart(0))?;
                Ok(Frag {
                    start: id,
                    outs: vec![Patch::Anchor(id)],
                })
            }
            '$' => {
                self.pos += 1;
                let id = self.push(State::AnchorEnd(0))?;
                Ok(Frag {
                    start: id,
                    outs: vec![Patch::Anchor(id)],
                })
            }
            '(' => {
                self.pos += 1;
                let inner = self.parse_alt()?;
                if self.pos >= self.chars.len() || self.chars[self.pos] != ')' {
                    return Err(RegexError::InvalidSyntax);
                }
                self.pos += 1;
                Ok(inner)
            }
            '[' => self.parse_class(),
            '.' => self.push_step(CharPred::Any),
            '\\' => {
                self.pos += 1;
                let pred = self.parse_escape()?;
                self.push_step(pred)
            }
            lit => self.push_step(CharPred::Literal(lit)),
        }
    }

    fn push_step(&mut self, pred: CharPred) -> Result<Frag, RegexError> {
        if matches!(pred, CharPred::Any | CharPred::Literal(_)) {
            self.pos += 1;
        }
        let id = self.push(State::Step(pred, 0))?;
        Ok(Frag {
            start: id,
            outs: vec![Patch::Step(id)],
        })
    }

    fn parse_escape(&mut self) -> Result<CharPred, RegexError> {
        if self.pos >= self.chars.len() {
            return Err(RegexError::InvalidSyntax);
        }
        let esc = self.chars[self.pos];
        self.pos += 1;
        Ok(match esc {
            'd' => CharPred::Digit,
            'w' => CharPred::Word,
            's' => CharPred::Space,
            other => CharPred::Literal(other),
        })
    }

    fn parse_class(&mut self) -> Result<Frag, RegexError> {
        self.pos += 1;
        let negated = self.pos < self.chars.len() && self.chars[self.pos] == '^';
        if negated {
            self.pos += 1;
        }
        let mut ranges = Vec::new();
        while self.pos < self.chars.len() && self.chars[self.pos] != ']' {
            let start = self.read_class_char()?;
            if self.pos + 1 < self.chars.len()
                && self.chars[self.pos] == '-'
                && self.chars[self.pos + 1] != ']'
            {
                self.pos += 1;
                let end = self.read_class_char()?;
                ranges.push(if start <= end {
                    (start, end)
                } else {
                    (end, start)
                });
            } else {
                ranges.push((start, start));
            }
        }
        if self.pos >= self.chars.len() || self.chars[self.pos] != ']' || ranges.is_empty() {
            return Err(RegexError::InvalidSyntax);
        }
        self.pos += 1;
        let id = self.push(State::Step(CharPred::Class { negated, ranges }, 0))?;
        Ok(Frag {
            start: id,
            outs: vec![Patch::Step(id)],
        })
    }

    fn read_class_char(&mut self) -> Result<char, RegexError> {
        if self.pos >= self.chars.len() {
            return Err(RegexError::InvalidSyntax);
        }
        let c = self.chars[self.pos];
        self.pos += 1;
        if c == '\\' {
            if self.pos >= self.chars.len() {
                return Err(RegexError::InvalidSyntax);
            }
            let next = self.chars[self.pos];
            self.pos += 1;
            Ok(next)
        } else {
            Ok(c)
        }
    }
}
