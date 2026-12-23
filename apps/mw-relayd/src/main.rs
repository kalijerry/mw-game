//! `mw-relayd serve` 在有公网 IP 的机器上跑中继；`mw-relayd join` 在开服机器上把游戏
//! 服务端挂到中继并打印房间码与转发地址。
use mw_relay::{derive_room_code, format_room_code, RelayConfig};
use std::{
    io,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
};

const USAGE: &str = "用法：
  mw-relayd serve [--ip 0.0.0.0] [--port 4600] [--rooms 16] [--room-port 40000] [--rate 字节每秒]
  mw-relayd join 中继地址:端口 [--server 127.0.0.1:4433] [--room-file relay-room.txt]
开服口令放在环境变量 MW_RELAY_KEY，两边一致；不设则任何人都能在中继上开房间。
只转发 UDP（QUIC）。";

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, text.into())
}

/// 取 `--名字 值`，没给就用默认值。
fn flag<T: std::str::FromStr>(args: &[String], name: &str, default: &str) -> io::Result<T> {
    let text = match args.iter().position(|a| a == name) {
        Some(i) => args.get(i + 1).map(String::as_str),
        None => Some(default),
    };
    text.and_then(|t| t.parse().ok())
        .ok_or_else(|| bad(format!("{name} 的值不对\n{USAGE}")))
}

/// 房间标识存在文件里，重启后分到同一个端口和房间码。
fn room(path: &str) -> io::Result<[u8; 16]> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim();
        let id = u128::from_str_radix(text, 16).map_err(|_| bad(format!("{path} 内容不对")))?;
        return Ok(id.to_be_bytes());
    }
    let mut id = [0; 16];
    mw_relay::random_room(&mut id).map_err(io::Error::other)?;
    std::fs::write(path, format!("{:032x}\n", u128::from_be_bytes(id)))?;
    Ok(id)
}

fn run(args: &[String]) -> io::Result<()> {
    let key = std::env::var("MW_RELAY_KEY").unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("serve") => {
            let defaults = RelayConfig::default();
            let config = RelayConfig {
                rooms: flag(args, "--rooms", "16")?,
                base_port: flag(args, "--room-port", "40000")?,
                bytes_per_second: flag(args, "--rate", &defaults.bytes_per_second.to_string())?,
                key: key.into_bytes(),
                ..defaults
            };
            let ip: IpAddr = flag(args, "--ip", "0.0.0.0")?;
            mw_relayd::serve(ip, flag(args, "--port", "4600")?, config)
        }
        Some("join") => {
            let relay_text = args.get(1).ok_or_else(|| bad(USAGE))?;
            let relay = relay_text
                .to_socket_addrs()?
                .next()
                .ok_or_else(|| bad(USAGE))?;
            let server: SocketAddr = flag(args, "--server", "127.0.0.1:4433")?;
            let file: String = flag(args, "--room-file", "relay-room.txt")?;
            let room_id = room(&file)?;
            let code = format_room_code(&derive_room_code(&room_id));
            mw_relayd::join(relay, server, room_id, key, |port| {
                println!("已挂到中继。");
                println!("房间码：{code}@{relay}");
                println!("中继直填地址：{}:{port}", relay.ip());
            })
        }
        _ => Err(bad(USAGE)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
