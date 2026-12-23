//! 登录表单到远程连接配置：支持按地址直连与按房间码（先打洞直连，失败回退中继），
//! 并记住服务器指纹与登录凭证。密码从不落盘；错误提示绝不包含密码或凭证。

mod saved;

use super::room::{self, DirectTunnel, RoomRoute};
use mw_net::{
    check_build, check_token, server_fingerprint, sign_in, AuthError, Kind, Mode, PackRequirements,
    RemoteConfig, Request, SignInError, Trust, ENGINE_VERSION,
};
use mw_relay::{format_room_code, split_room_target};
use mw_ui::{i18n::tr, ConnectMode};
use std::net::{SocketAddr, ToSocketAddrs};

const DEFAULT_PORT: u16 = 28080;
const DEFAULT_RELAY_PORT: u16 = 4600;

/// 登录页要预填的上次服务器（或 `room:...` 房间码键）与账号。
pub(in crate::voxel_app) fn last_login() -> Option<(String, String)> {
    saved::load()
        .into_iter()
        .find(|e| e.token.is_some())
        .map(|e| (e.addr, e.name))
}

/// 记住过的服务器上次用的协议，最近用过的账号优先。
pub(in crate::voxel_app) fn server_modes() -> Vec<(String, ConnectMode)> {
    saved::load()
        .into_iter()
        .map(|e| (e.addr, e.mode))
        .collect()
}

/// 连不上时说清是哪种协议、哪个端口。
fn unreachable(mode: ConnectMode, port: u16) -> String {
    let key = match mode {
        ConnectMode::Auto => "desk.net.unreachable",
        ConnectMode::Quic => "desk.net.unreachable_quic",
        ConnectMode::Tcp => "desk.net.unreachable_tcp",
    };
    tr(key).replace("{port}", &port.to_string())
}

fn resolve_with_port(text: &str, default_port: u16, err_key: &str) -> Result<SocketAddr, String> {
    let found = text
        .parse::<SocketAddr>()
        .ok()
        .or_else(|| text.to_socket_addrs().ok()?.next())
        .or_else(|| (text, default_port).to_socket_addrs().ok()?.next());
    found.ok_or_else(|| tr(err_key))
}

fn message(error: SignInError, mode: ConnectMode, port: u16) -> String {
    let key = match error {
        SignInError::Protocol => "desk.net.protocol",
        SignInError::Build(server) => {
            let text = tr("desk.net.build");
            return text
                .replace("{client}", client_build())
                .replace("{server}", &server);
        }
        SignInError::Unreachable(detail) => {
            eprintln!("sign in: {detail}");
            return unreachable(mode, port);
        }
        SignInError::ServerChanged => "desk.net.server_changed",
        SignInError::Expired => "desk.net.expired",
        SignInError::Rejected(reason) => match reason {
            AuthError::Credentials => "desk.net.credentials",
            AuthError::NameTaken => "desk.net.name_taken",
            AuthError::BadName => "desk.net.bad_name",
            AuthError::BadPassword => "desk.net.bad_password",
            AuthError::Invite => "desk.net.invite",
            AuthError::Locked => "desk.net.locked",
            AuthError::Full => "desk.net.full",
            AuthError::Storage => "desk.net.storage",
        },
    };
    tr(key)
}

fn client_build() -> &'static str {
    option_env!("MW_BUILD").unwrap_or_default()
}

fn to_net_mode(choice: ConnectMode) -> Mode {
    match choice {
        ConnectMode::Auto => Mode::Auto,
        ConnectMode::Quic => Mode::Quic,
        ConnectMode::Tcp => Mode::Tcp,
    }
}

fn authenticate(
    target: SocketAddr,
    save_key: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
    choice: ConnectMode,
) -> Result<RemoteConfig, SignInError> {
    let mode = to_net_mode(choice);
    let entries = saved::load();
    // 指纹按地址或房间码键记：同一服务器上的其他账号也沿用，第一次见到才现取。
    let pin = match entries.iter().find(|e| e.addr == save_key) {
        Some(entry) => entry.pin.clone(),
        None => server_fingerprint(target, mode)?,
    };
    check_build(target, mode, &pin, client_build())?;
    let token = if password.is_empty() && !register {
        let token = entries
            .iter()
            .find(|e| e.addr == save_key && e.name == name)
            .and_then(|e| e.token)
            .ok_or(SignInError::Expired)?;
        if let Err(error) = check_token(target, mode, &pin, token) {
            if error == SignInError::Expired {
                saved::remember(save_key, name, &pin, None, choice);
            }
            return Err(error);
        }
        token
    } else {
        let kind = if register {
            Kind::Register
        } else {
            Kind::Login
        };
        let request = Request {
            kind,
            name,
            password,
            invite,
        };
        sign_in(target, mode, &pin, &request)?
    };
    saved::remember(save_key, name, &pin, Some(token), choice);
    Ok(RemoteConfig {
        addr: target,
        trust: Trust::Pinned(pin),
        ticket: token,
        mode,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    })
}

/// 密码为空时用记住的凭证；否则登录或注册，并记住换到的凭证。
/// 房间码非空时优先走房间码（先尝试打洞直连，失败自动回退中继转发端口）。
#[allow(clippy::too_many_arguments)]
pub(in crate::voxel_app) fn enter(
    addr: &str,
    room_code: &str,
    relay_addr: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
    choice: ConnectMode,
) -> Result<(RemoteConfig, Option<DirectTunnel>), String> {
    if !room_code.trim().is_empty() {
        return enter_room(room_code, relay_addr, name, password, invite, register);
    }
    let target = resolve_with_port(addr, DEFAULT_PORT, "desk.net.bad_addr")?;
    let cfg = authenticate(target, addr, name, password, invite, register, choice)
        .map_err(|e| message(e, choice, target.port()))?;
    Ok((cfg, None))
}

fn enter_room(
    room_code: &str,
    relay_addr: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
) -> Result<(RemoteConfig, Option<DirectTunnel>), String> {
    let (code, inline_relay) =
        split_room_target(room_code).ok_or_else(|| tr("desk.net.bad_room"))?;
    let env_relay = std::env::var("MW_RELAY_ADDR").ok();
    let relay_text = inline_relay
        .or_else(|| (!relay_addr.trim().is_empty()).then_some(relay_addr.trim()))
        .or_else(|| env_relay.as_deref().filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| tr("desk.net.no_relay"))?;
    let relay = resolve_with_port(relay_text, DEFAULT_RELAY_PORT, "desk.net.bad_addr")?;
    let save_key = format!("room:{}@{relay}", format_room_code(&code));
    let allow_punch = std::env::var("MW_RELAY_NO_PUNCH").as_deref() != Ok("1");
    let resolved = room::resolve_room(relay, code, allow_punch)?;
    let mode = ConnectMode::Quic;
    match authenticate(
        resolved.addr,
        &save_key,
        name,
        password,
        invite,
        register,
        mode,
    ) {
        Ok(cfg) => Ok((cfg, resolved.tunnel)),
        Err(SignInError::Unreachable(_)) if resolved.route == RoomRoute::Direct => {
            // 直连探测通过但 QUIC 握手不通时，释放隧道并自动退回中继转发端口。
            drop(resolved.tunnel);
            let cfg = authenticate(
                resolved.relay_fallback,
                &save_key,
                name,
                password,
                invite,
                register,
                mode,
            )
            .map_err(|e| message(e, mode, resolved.relay_fallback.port()))?;
            Ok((cfg, None))
        }
        Err(err) => Err(message(err, mode, resolved.addr.port())),
    }
}
