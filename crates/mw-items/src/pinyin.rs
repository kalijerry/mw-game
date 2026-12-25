//! 零外部依赖的中文物品/方块名拼音匹配（全拼、首字母、前缀与多音字词组读音）。
//!
//! 仅依赖标准库与本模块内置的常用字拼音表，无墙钟、无 IO、无线程。

mod phrases;
mod table;
mod table_ext;

use std::sync::OnceLock;

/// 名称或标识与查询词的匹配等级；数值越小优先级越高。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameMatch {
    /// 与显示名、原始名或键名完全相等（忽略大小写）。
    Exact = 0,
    /// 包含原始字面子串（汉字或标识，忽略大小写）。
    Literal = 1,
    /// 从某个音节边界开始匹配拼音全拼（含完整全拼或部分前缀）。
    PinyinFull = 2,
    /// 匹配拼音首字母序列的子串。
    PinyinInitials = 3,
}

fn hanzi_table() -> &'static [(char, &'static str)] {
    static TABLE: OnceLock<Vec<(char, &'static str)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = Vec::with_capacity(4096);
        for &(syl, chars) in table::SYLLABLES.iter().chain(table_ext::SYLLABLES_2.iter()) {
            for ch in chars.chars() {
                out.push((ch, syl));
            }
        }
        out.sort_unstable_by_key(|&(ch, _)| ch);
        out
    })
}

fn lookup_char(ch: char) -> Option<&'static str> {
    let tab = hanzi_table();
    tab.binary_search_by_key(&ch, |&(c, _)| c)
        .ok()
        .map(|i| tab[i].1)
}

fn tokenize(text: &str) -> (Vec<String>, bool) {
    let mut tokens = Vec::new();
    let mut has_hanzi = false;
    let mut rest = text;
    while !rest.is_empty() {
        if let Some((phrase, readings)) = phrases::PHRASES
            .iter()
            .find(|(phrase, _)| rest.starts_with(phrase))
        {
            has_hanzi = true;
            for &r in *readings {
                tokens.push(r.to_owned());
            }
            rest = &rest[phrase.len()..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        rest = &rest[ch.len_utf8()..];
        if ch.is_ascii_alphanumeric() {
            tokens.push(ch.to_ascii_lowercase().to_string());
        } else if let Some(syl) = lookup_char(ch) {
            has_hanzi = true;
            tokens.push(syl.to_owned());
        } else if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
            has_hanzi = true;
        }
    }
    (tokens, has_hanzi)
}

/// 将文本切分为拼音音节与小写 ASCII 单字符序列（用于调试与测试）。
pub fn syllables(text: &str) -> Vec<String> {
    tokenize(text).0
}

fn normalize_pinyin_query(q: &str) -> Option<String> {
    let mut out = String::with_capacity(q.len());
    for ch in q.chars() {
        if ch.is_ascii_whitespace() {
            continue;
        }
        let mapped = if ch == 'ü' { 'v' } else { ch };
        if !mapped.is_ascii_alphanumeric() {
            return None;
        }
        out.push(mapped);
    }
    (!out.is_empty()).then_some(out)
}

fn starts_with_tokens(tokens: &[String], needle: &str) -> bool {
    let mut rem = needle.as_bytes();
    for tok in tokens {
        let tb = tok.as_bytes();
        if rem.len() <= tb.len() {
            return tb.starts_with(rem);
        }
        if !rem.starts_with(tb) {
            return false;
        }
        rem = &rem[tb.len()..];
    }
    rem.is_empty()
}

/// 判断显示名是否匹配查询词，返回最高优先级的匹配等级。
pub fn match_name(name: &str, query: &str) -> Option<NameMatch> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(NameMatch::Exact);
    }
    let name_lo = name.to_lowercase();
    if name_lo == q {
        return Some(NameMatch::Exact);
    }
    if name_lo.contains(&q) {
        return Some(NameMatch::Literal);
    }
    let q_py = normalize_pinyin_query(&q)?;
    let (tokens, has_hanzi) = tokenize(name);
    if !has_hanzi || tokens.is_empty() {
        return None;
    }
    if (0..tokens.len()).any(|i| starts_with_tokens(&tokens[i..], &q_py)) {
        return Some(NameMatch::PinyinFull);
    }
    let initials: String = tokens.iter().filter_map(|t| t.chars().next()).collect();
    initials
        .contains(&q_py)
        .then_some(NameMatch::PinyinInitials)
}

/// 综合比较名称（含拼音）与内部标识（字面匹配），返回最优匹配等级。
pub fn match_name_or_key(name: &str, key: &str, query: &str) -> Option<NameMatch> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(NameMatch::Exact);
    }
    let key_lo = key.to_lowercase();
    let key_hit = if key_lo == q {
        Some(NameMatch::Exact)
    } else if key_lo.contains(&q) {
        Some(NameMatch::Literal)
    } else {
        None
    };
    let name_hit = match_name(name, &q);
    match (key_hit, name_hit) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// 便捷判断：名称是否匹配查询词（含字面、全拼与首字母）。
pub fn name_matches(name: &str, query: &str) -> bool {
    match_name(name, query).is_some()
}
