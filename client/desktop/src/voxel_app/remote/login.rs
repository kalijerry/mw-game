//! 登录表单到远程连接配置：解析地址、认证，并记住服务器指纹与登录凭证。
//! 密码从不落盘；错误提示绝不包含密码或凭证。

mod saved;

use mw_net::{
    check_build, check_token, server_fingerprint, sign_in, AuthError, Kind, Mode, PackRequirements,
    RemoteConfig, Request, SignInError, Trust, ENGINE_VERSION,
};
use mw_ui::{i18n::tr, ConnectMode};
use std::net::{SocketAddr, ToSocketAddrs};

const DEFAULT_PORT: u16 = 28080;

/// 登录页要预填的上次服务器与账号。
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

fn resolve(text: &str) -> Result<SocketAddr, String> {
    let found = text
        .parse::<SocketAddr>()
        .ok()
        .or_else(|| text.to_socket_addrs().ok()?.next())
        .or_else(|| (text, DEFAULT_PORT).to_socket_addrs().ok()?.next());
    found.ok_or_else(|| tr("desk.net.bad_addr"))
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

/// 密码为空时先用记住的凭证，没有就直接登录（局域网开放的世界不要密码）；否则登录或注册。
/// 换到的凭证会记住。
pub(in crate::voxel_app) fn enter(
    addr: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
    choice: ConnectMode,
) -> Result<RemoteConfig, String> {
    let target = resolve(addr)?;
    let mode = match choice {
        ConnectMode::Auto => Mode::Auto,
        ConnectMode::Quic => Mode::Quic,
        ConnectMode::Tcp => Mode::Tcp,
    };
    let message = |error| message(error, choice, target.port());
    let entries = saved::load();
    // 指纹按地址记：同一服务器上的其他账号也沿用，第一次见到才现取。
    let saved_pin = entries
        .iter()
        .find(|e| e.addr == addr)
        .map(|e| e.pin.clone());
    let fetch = || server_fingerprint(target, mode).map_err(message);
    let mut pin = match &saved_pin {
        Some(pin) => pin.clone(),
        None => fetch()?,
    };
    let mut remembered = entries
        .iter()
        .find(|e| e.addr == addr && e.name == name)
        .and_then(|e| e.token);
    match check_build(target, mode, &pin, client_build()) {
        // 局域网里换一台机器开服，地址可能还是那个。没填密码时不带任何秘密过去，
        // 重新认一次；记住的凭证是给原来那台的，不能交给它。
        Err(SignInError::ServerChanged)
            if password.is_empty() && mw_local_host::is_lan(target.ip()) =>
        {
            pin = fetch()?;
            remembered = None;
            check_build(target, mode, &pin, client_build()).map_err(message)?;
        }
        other => other.map_err(message)?,
    }
    if let (Some(token), true) = (remembered, password.is_empty() && !register) {
        match check_token(target, mode, &pin, token) {
            Ok(()) => return Ok(entered(addr, name, target, pin, token, mode, choice)),
            // 过期了：局域网开放的世界不要密码，往下当第一次进。
            Err(SignInError::Expired) => saved::remember(addr, name, &pin, None, choice),
            Err(error) => return Err(message(error)),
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
    let token = sign_in(target, mode, &pin, &request).map_err(|error| match error {
        // 账号服务器：空密码只会是这个结果。
        SignInError::Rejected(AuthError::Credentials) if password.is_empty() => {
            tr("desk.net.need_password")
        }
        other => message(other),
    })?;
    Ok(entered(addr, name, target, pin, token, mode, choice))
}

/// 记住这次的登录，交出连接配置。
fn entered(
    addr: &str,
    name: &str,
    target: SocketAddr,
    pin: String,
    token: [u8; 32],
    mode: Mode,
    choice: ConnectMode,
) -> RemoteConfig {
    saved::remember(addr, name, &pin, Some(token), choice);
    RemoteConfig {
        addr: target,
        trust: Trust::Pinned(pin),
        ticket: token,
        mode,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    }
}
