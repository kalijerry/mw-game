//! 本机网页控制台：和旧单机一样由环境变量 `MW_WEB_CONSOLE_PORT` 打开（0 表示由系统选端口），
//! 只听回环地址。网关是服务端自带的那一套，这里只决定开不开，并把地址和配对码打到标准错误。

use mw_network::authority::{AuthorityService, OWNER};
use mw_network::web::WebSetup;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::Path;

/// 环境变量里要的端口；没设置或不是端口号为 `None`。
pub(crate) fn port_from_env() -> Option<u16> {
    std::env::var("MW_WEB_CONSOLE_PORT").ok()?.parse().ok()
}

/// 端口绑得上才开；绑不上只打日志，世界照常打开。
pub(crate) fn setup(port: Option<u16>, dir: &Path) -> Option<WebSetup> {
    let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, port?));
    let made = TcpListener::bind(bind)
        .map_err(|e| e.to_string())
        .and_then(|_| WebSetup::new(bind, false, dir));
    made.inspect_err(|e| eprintln!("网页控制台未启动：{e}"))
        .ok()
}

/// 开服后告诉玩家地址和给房主的配对码。
pub(crate) fn announce(service: &AuthorityService) {
    let code = service.web_pair_code(OWNER);
    if let (Some(addr), Some(code)) = (service.web_addr(), code) {
        eprintln!("网页控制台 http://{addr}/  配对码 {code}（5 分钟内有效，只能用一次）");
    }
}
