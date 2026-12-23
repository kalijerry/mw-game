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

/// 空密码被账号服务器拒绝时，直接说要填密码。
fn refused(error: SignInError, password: &str, mode: ConnectMode, port: u16) -> String {
    match error {
        SignInError::Rejected(AuthError::Credentials) if password.is_empty() => {
            tr("desk.net.need_password")
        }
        other => message(other, mode, port),
    }
}

#[allow(clippy::too_many_arguments)]
fn authenticate(
    target: SocketAddr,
    save_key: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
    choice: ConnectMode,
    lan: bool,
) -> Result<RemoteConfig, SignInError> {
    let mode = to_net_mode(choice);
    let entries = saved::load();
    // 指纹按地址或房间码键记：同一服务器上的其他账号也沿用，第一次见到才现取。
    let saved_pin = entries
        .iter()
        .find(|e| e.addr == save_key)
        .map(|e| e.pin.clone());
    let mut pin = match &saved_pin {
        Some(pin) => pin.clone(),
        None => server_fingerprint(target, mode)?,
    };
    let mut remembered = entries
        .iter()
        .find(|e| e.addr == save_key && e.name == name)
        .and_then(|e| e.token);
    match check_build(target, mode, &pin, client_build()) {
        // 局域网里换一台机器开服，地址可能还是那个。没填密码时不带任何秘密过去，
        // 重新认一次；记住的凭证是给原来那台的，不能交给它。
        Err(SignInError::ServerChanged) if lan && password.is_empty() => {
            pin = server_fingerprint(target, mode)?;
            remembered = None;
            check_build(target, mode, &pin, client_build())?;
        }
        other => other?,
    }
    if let (Some(token), true) = (remembered, password.is_empty() && !register) {
        match check_token(target, mode, &pin, token) {
            Ok(()) => return Ok(entered(save_key, name, target, pin, token, mode, choice)),
            // 过期了：局域网开放的世界不要密码，往下当第一次进。
            Err(SignInError::Expired) => saved::remember(save_key, name, &pin, None, choice),
            Err(error) => return Err(error),
        }
    }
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
    let token = sign_in(target, mode, &pin, &request)?;
    Ok(entered(save_key, name, target, pin, token, mode, choice))
}

/// 记住这次的登录，交出连接配置。
fn entered(
    save_key: &str,
    name: &str,
    target: SocketAddr,
    pin: String,
    token: [u8; 32],
    mode: Mode,
    choice: ConnectMode,
) -> RemoteConfig {
    saved::remember(save_key, name, &pin, Some(token), choice);
    RemoteConfig {
        addr: target,
        trust: Trust::Pinned(pin),
        ticket: token,
        mode,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    }
}

/// 密码为空时先用记住的凭证，没有就直接登录（局域网开放的世界不要密码）；
/// 否则登录或注册。换到的凭证会记住。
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
    let lan = mw_local_host::is_lan(target.ip());
    let cfg = authenticate(target, addr, name, password, invite, register, choice, lan)
        .map_err(|e| refused(e, password, choice, target.port()))?;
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
        false,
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
                false,
            )
            .map_err(|e| refused(e, password, mode, resolved.relay_fallback.port()))?;
            Ok((cfg, None))
        }
        Err(err) => Err(refused(err, password, mode, resolved.addr.port())),
    }
}
