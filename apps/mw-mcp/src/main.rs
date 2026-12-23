//! `mw-mcp` 标准输入输出入口。

use std::io::{BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match mw_mcp::launch_opts::parse_cli_args(&args) {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("mw-mcp 参数错误：{err}");
            std::process::exit(2);
        }
    };
    let mut server = mw_mcp::rpc::Server::with_cli_opts(opts);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        for reply in server.handle_line(&line) {
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                server.manager.shutdown_all();
                return;
            }
        }
    }
    server.manager.shutdown_all();
}
