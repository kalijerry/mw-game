//! 走查用的弱网转发：`cargo run --example weak_line -- 服务端地址 往返毫秒`。
//! 打印客户端应当连接的地址，之后一直转发，直到进程被结束。
use mw_network::netsim::{self, Line};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [server, rtt] = args.as_slice() else {
        return Err(std::io::Error::other("用法：weak_line 服务端地址 往返毫秒"));
    };
    let line = Line {
        rtt_ms: rtt.parse().map_err(std::io::Error::other)?,
        ..Line::default()
    };
    let server = server.parse().map_err(std::io::Error::other)?;
    let proxy = netsim::udp(server, line).await?;
    println!("{}", proxy.addr);
    std::future::pending().await
}
