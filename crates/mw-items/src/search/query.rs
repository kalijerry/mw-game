//! 组合检索语法解析器与纯函数求值。
//!
//! 支持大小写不敏感隐式与（空格）、逻辑或（`|`）、精确短语（`"..."`）、取反（`-term`）、
//! 内容包（`@pack`）、标签/类别（`#tag`）、提示说明（`$tooltip`）、加工工位（`=station`）
//! 以及安全有界模式匹配（`/regex/`）。

use super::meta::ItemSearchMeta;
use super::regex::BoundedRegex;
use crate::item::ItemDef;

/// 单个条件谓词。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Predicate {
    /// 匹配本地化展示名与稳定键名。
    Text(String),
    /// `@<pack>`：匹配内容包/命名空间。
    Pack(String),
    /// `#<tag>`：匹配物品类别与标签组。
    Tag(String),
    /// `$<tooltip>`：匹配描述与属性提示文本。
    Tooltip(String),
    /// `=<station>`：匹配产出该物品的加工工位。
    Station(String),
    /// `/<pattern>/`：安全有界模式匹配。
    Regex(BoundedRegex),
    /// 语法非法或超长的 `/regex/` 优雅降级态（线性时间返回不命中）。
    DegradedRegex,
}

/// 可取反的单条查询子句。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    /// 是否由 `-` 前缀取反。
    pub negated: bool,
    /// 条件谓词。
    pub predicate: Predicate,
}

impl Clause {
    /// 判断某物品是否满足该子句。
    pub fn matches(&self, def: &ItemDef, meta: &ItemSearchMeta) -> bool {
        let hit = match &self.predicate {
            Predicate::Text(needle) => {
                meta.display_name.to_lowercase().contains(needle)
                    || def.name.to_lowercase().contains(needle)
                    || def.key.to_lowercase().contains(needle)
            }
            Predicate::Pack(needle) => meta.pack.to_lowercase().contains(needle),
            Predicate::Tag(needle) => meta.tags.iter().any(|t| t.to_lowercase().contains(needle)),
            Predicate::Tooltip(needle) => meta.tooltip.to_lowercase().contains(needle),
            Predicate::Station(needle) => meta
                .stations
                .iter()
                .any(|s| s.to_lowercase().contains(needle)),
            Predicate::Regex(re) => {
                re.is_match(&meta.display_name) || re.is_match(&def.name) || re.is_match(&def.key)
            }
            Predicate::DegradedRegex => false,
        };
        if self.negated {
            !hit
        } else {
            hit
        }
    }
}

/// 解析后的高级检索表达式：外层为 OR 分支，内层为隐式 AND 子句。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    branches: Vec<Vec<Clause>>,
    plain_exact: Option<String>,
}

impl SearchQuery {
    /// 解析检索字符串；异常输入（未闭合引号、空子句、超长正则）优雅降级且不 panic。
    pub fn parse(raw: &str) -> Self {
        let mut parser = Parser::new(raw);
        let branches = parser.parse_branches();
        let plain_exact = match branches.as_slice() {
            [single] => match single.as_slice() {
                [Clause {
                    negated: false,
                    predicate: Predicate::Text(t),
                }] => Some(t.clone()),
                _ => None,
            },
            _ => None,
        };
        Self {
            branches,
            plain_exact,
        }
    }

    /// 是否为空查询（命中全部条目）。
    pub fn is_empty(&self) -> bool {
        self.branches.is_empty()
    }

    /// 全部 OR 分支（只读检查与测试用）。
    pub fn branches(&self) -> &[Vec<Clause>] {
        &self.branches
    }

    /// 若查询为单个正向文本词，返回归一化后的精确词用于排前。
    pub fn plain_exact(&self) -> Option<&str> {
        self.plain_exact.as_deref()
    }

    /// 评估物品是否命中当前组合查询。
    pub fn matches(&self, def: &ItemDef, meta: &ItemSearchMeta) -> bool {
        if self.branches.is_empty() {
            return true;
        }
        self.branches
            .iter()
            .any(|clauses| clauses.iter().all(|c| c.matches(def, meta)))
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn new(raw: &str) -> Self {
        Self {
            chars: raw.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    fn parse_branches(&mut self) -> Vec<Vec<Clause>> {
        let mut branches = Vec::new();
        let mut current = Vec::new();
        loop {
            self.skip_ws();
            let Some(ch) = self.peek() else { break };
            if ch == '|' {
                self.pos += 1;
                if !current.is_empty() {
                    branches.push(std::mem::take(&mut current));
                }
                continue;
            }
            if let Some(clause) = self.parse_clause() {
                current.push(clause);
            }
        }
        if !current.is_empty() {
            branches.push(current);
        }
        branches
    }

    fn parse_clause(&mut self) -> Option<Clause> {
        let negated = if self.peek() == Some('-') {
            self.pos += 1;
            true
        } else {
            false
        };
        let ch = self.peek()?;
        if ch.is_whitespace() || ch == '|' {
            return None;
        }
        if ch == '/' {
            return self.parse_regex(negated);
        }
        let sigil = match ch {
            '@' | '#' | '$' | '=' => {
                self.pos += 1;
                Some(ch)
            }
            _ => None,
        };
        let value = self.read_word_or_quote().to_lowercase();
        if value.is_empty() {
            return None;
        }
        let predicate = match sigil {
            Some('@') => Predicate::Pack(value),
            Some('#') => Predicate::Tag(value),
            Some('$') => Predicate::Tooltip(value),
            Some('=') => Predicate::Station(value),
            _ => Predicate::Text(value),
        };
        Some(Clause { negated, predicate })
    }

    fn read_word_or_quote(&mut self) -> String {
        if self.peek() == Some('"') {
            self.pos += 1;
            let mut out = String::new();
            while let Some(c) = self.peek() {
                self.pos += 1;
                if c == '"' {
                    break;
                }
                if c == '\\' && self.peek().is_some_and(|n| n == '"' || n == '\\') {
                    out.push(self.chars[self.pos]);
                    self.pos += 1;
                } else {
                    out.push(c);
                }
            }
            return out.trim().to_owned();
        }
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c.is_whitespace() || c == '|' {
                break;
            }
            out.push(c);
            self.pos += 1;
        }
        out
    }

    fn parse_regex(&mut self, negated: bool) -> Option<Clause> {
        self.pos += 1;
        let mut pattern = String::new();
        let mut closed = false;
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == '/' {
                closed = true;
                break;
            }
            if c == '\\' && self.peek() == Some('/') {
                pattern.push('/');
                self.pos += 1;
            } else {
                pattern.push(c);
            }
        }
        if pattern.is_empty() {
            return None;
        }
        let predicate = if closed {
            match BoundedRegex::compile(&pattern) {
                Ok(re) => Predicate::Regex(re),
                Err(_) => Predicate::DegradedRegex,
            }
        } else {
            Predicate::Text(pattern.to_lowercase())
        };
        Some(Clause { negated, predicate })
    }
}
