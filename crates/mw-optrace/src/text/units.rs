//! 带单位的数值写法。

/// 一段时长：`512ms`，不足 10 毫秒时留一位小数。
pub fn ms(us: u64) -> String {
    if us < 10_000 {
        format!("{:.1}ms", us as f64 / 1e3)
    } else {
        format!("{}ms", (us + 500) / 1000)
    }
}

/// 时刻（从这份记录开始算）：`12.431s`。
pub fn secs(us: u64) -> String {
    format!("{:.3}s", us as f64 / 1e6)
}

/// 距离：`4.70m`。
pub fn meters(m: f64) -> String {
    format!("{m:.2}m")
}

/// 大小：`64KiB`，向上取整。
pub fn kib(bytes: u64) -> String {
    format!("{}KiB", bytes.div_ceil(1024))
}

/// 比例（0 到 1）：`12.3%`。
pub fn percent(ratio: f64) -> String {
    format!("{:.1}%", ratio * 100.)
}

/// 坐标：`(12.30,64.00,-8.50)`。
pub fn pos([x, y, z]: [f64; 3]) -> String {
    format!("({x:.2},{y:.2},{z:.2})")
}

/// Unix 毫秒写成 `2026-12-23T23:00:00.000Z`。
pub fn utc(unix_ms: u64) -> String {
    let (secs, milli) = (unix_ms / 1000, unix_ms % 1000);
    let (day, rest) = (secs / 86_400, secs % 86_400);
    // 公历换算：以 0000-03-01 为起点，按 400 年一轮算。
    let z = day + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    let (hh, mm, ss) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.{milli:03}Z")
}
