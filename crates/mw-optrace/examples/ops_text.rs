//! 把操作记录文件写成 `mw-diag/1` 文本。
//!
//! `cargo run -p mw-optrace --example ops_text -- 文件.mwop [--from 秒] [--to 秒] [--where 键=值]…`

use mw_optrace::text::{Header, Limits, Redactor};
use mw_optrace::{decode, report, Query};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: ops_text FILE [--from S] [--to S] [--where k=v]")?;
    let mut query = Query::default();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or("flag needs a value")?;
        let micros = |v: &str| {
            v.trim_end_matches('s')
                .parse::<f64>()
                .map(|s| (s * 1e6) as u64)
        };
        match flag.as_str() {
            "--from" => query.from_us = Some(micros(&value)?),
            "--to" => query.to_us = Some(micros(&value)?),
            "--where" => {
                let (k, v) = value.split_once('=').ok_or("--where key=value")?;
                query.filters.push((k.to_owned(), v.to_owned()));
            }
            _ => return Err(format!("unknown flag {flag}").into()),
        }
    }
    let capture = decode(&std::fs::read(path)?)?;
    let header = Header {
        remote: true,
        ..Header::default()
    };
    let out = report(&capture, header, &query);
    print!(
        "{}",
        out.render(&Limits::default(), &Redactor::local(Vec::new()))
    );
    Ok(())
}
