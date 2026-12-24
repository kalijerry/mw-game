//! 从 `i18n` 拆出：`format_msg`、`missing_keys`、`clear_missing` 等。

use super::*;

pub(super) fn is_valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.:-".contains(&b))
}

pub(super) fn unescape(raw: &str, line_no: usize) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(c) => return Err(format!("line {line_no}: unknown escape '\\{c}'")),
            None => return Err(format!("line {line_no}: trailing backslash")),
        }
    }
    Ok(out)
}

pub(super) fn interpolate(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let token = &after[..close];
        if let Some(nested) = token.find('{') {
            out.push_str(&rest[open..open + 1 + nested]);
            rest = &after[nested..];
            continue;
        }
        let found = if token.is_empty() {
            None
        } else {
            args.iter()
                .find(|(name, _)| *name == token)
                .map(|(_, v)| *v)
                .or_else(|| {
                    token
                        .bytes()
                        .all(|b| b.is_ascii_digit())
                        .then(|| {
                            token
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| args.get(i).map(|(_, v)| *v))
                        })
                        .flatten()
                })
        };
        out.push_str(found.unwrap_or(&rest[open..=open + close + 1]));
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

impl Localizer {
    /// Translates and interpolates a structured `TextMsg`.
    pub fn format_msg(&self, msg: &TextMsg) -> String {
        let pairs: Vec<_> = msg
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        self.tr_args(&msg.key, &pairs)
    }

    /// Returns keys that fell through to the raw key during `tr`.
    pub fn missing_keys(&self) -> &BTreeSet<String> {
        &self.missing
    }

    /// Clears recorded missing keys.
    pub fn clear_missing(&mut self) {
        self.missing.clear();
    }

    pub(super) fn lookup(&self, key: &str) -> Option<&str> {
        let get = |loc: &Locale| self.layers.get(loc).and_then(|t| t.get(key));
        get(&self.active).or_else(|| {
            (self.fallback != self.active)
                .then(|| get(&self.fallback))
                .flatten()
        })
    }
}
