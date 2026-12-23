//! 库网数字格式化工具：数量缩写（K/M/G/T）与千位分隔符。

/// 数量缩写：不到一千写全，之后 1.2K、3.4M。
pub fn short_count(n: u64) -> String {
    let (div, unit) = match n {
        0..=999 => return n.to_string(),
        1_000..=999_999 => (1_000.0, "K"),
        1_000_000..=999_999_999 => (1_000_000.0, "M"),
        1_000_000_000..=999_999_999_999 => (1_000_000_000.0, "G"),
        _ => (1_000_000_000_000.0, "T"),
    };
    let v = n as f64 / div;
    if v >= 100.0 {
        format!("{v:.0}{unit}")
    } else {
        let s = format!("{v:.1}");
        format!("{}{unit}", s.strip_suffix(".0").unwrap_or(&s))
    }
}

/// 带千位分隔的完整数字，提示框里用。
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
