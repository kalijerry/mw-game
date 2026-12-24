//! 从 `server` 拆出：`handle`、`auth`。

use super::*;

pub(super) fn handle(
    socket: &mut TcpStream,
    (g, svc): (&Gateway, &Services),
    cfg: ServeConfig,
) -> io::Result<()> {
    let src = &*svc.view;
    let req = read_request(socket)?;
    if req.method == "GET" {
        if let Some((mime, body)) = asset(&req.path) {
            return reply(socket, "200 OK", mime, body);
        }
        if req.path == "/camera-atlas.png" {
            return reply_png(socket, CAMERA_ATLAS);
        }
    }
    if req.method == "GET" && req.path.starts_with("/api/map/") {
        let Some(map) = &svc.map else {
            return reply(socket, "404 Not Found", "text/plain", "没有地图");
        };
        return match map_http::authed(g, &req, now_ms()) {
            Ok(account) => map_http::route(socket, &req, account, map).map(|_| ()),
            Err(e) => fail(socket, e),
        };
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/mode") => reply(
            socket,
            "200 OK",
            "application/json",
            r#"{"mode":"gateway"}"#,
        ),
        ("POST", "/api/pair") => {
            let v: Value =
                serde_json::from_slice(&req.body).map_err(|_| io::ErrorKind::InvalidInput)?;
            let code = v["code"].as_str().unwrap_or("");
            let name: String = v["name"]
                .as_str()
                .unwrap_or("浏览器")
                .chars()
                .take(24)
                .collect();
            match g.pair(code, &name, now_ms()) {
                Ok(p) => reply(
                    socket,
                    "200 OK",
                    "application/json",
                    &json!({"token": p.token, "device": p.device, "account": p.account})
                        .to_string(),
                ),
                Err(e) => fail(socket, e),
            }
        }
        ("GET", "/api/overview") => match auth(g, &req) {
            Ok((account, _)) => match src.overview(account) {
                Some(v) => reply(socket, "200 OK", "application/json", &v.to_string()),
                None => reply(socket, "404 Not Found", "text/plain", "没有可见的内容"),
            },
            Err(e) => fail(socket, e),
        },
        ("GET", "/api/cameras") => match (&svc.cameras, auth(g, &req)) {
            (None, _) => reply(socket, "404 Not Found", "text/plain", "没有监控"),
            (Some(hub), Ok((account, _))) => reply(
                socket,
                "200 OK",
                "application/json",
                &hub.listing(account).to_string(),
            ),
            (_, Err(e)) => fail(socket, e),
        },
        ("GET", "/api/orders") => match (&svc.orders, auth(g, &req)) {
            (None, _) => reply(socket, "404 Not Found", "text/plain", "没有库网"),
            (Some(board), Ok((account, _))) => reply(
                socket,
                "200 OK",
                "application/json",
                &board.read(account).to_string(),
            ),
            (_, Err(e)) => fail(socket, e),
        },
        ("GET", "/api/snapshot") => match auth(g, &req) {
            Ok((account, _)) if !g.commands.snapshot_allowed(account, now_ms()) => reply(
                socket,
                "429 Too Many Requests",
                "text/plain",
                "too_frequent",
            ),
            Ok((account, _)) => match src.snapshot(account) {
                Ok(bytes) => reply_bytes(socket, "\"snapshot\"", &bytes),
                Err(reason) => reply(socket, "409 Conflict", "text/plain", &reason),
            },
            Err(e) => fail(socket, e),
        },
        ("GET", "/rehearsal.wasm") => match assets::rehearsal_wasm() {
            Some(bytes) => reply_wasm(socket, &bytes),
            None => reply(socket, "404 Not Found", "text/plain", "没有预演模块"),
        },
        ("POST", "/api/command") => command(socket, g, svc, &req, None),
        ("POST", "/api/command/confirm") => {
            let parsed: Option<(u64, String)> = serde_json::from_slice::<Value>(&req.body)
                .ok()
                .and_then(|v| Some((v["ticket"].as_u64()?, v.get("envelope")?.to_string())));
            match parsed {
                Some(p) => command(socket, g, svc, &req, Some(p)),
                None => reply(
                    socket,
                    "400 Bad Request",
                    "text/plain",
                    "需要 ticket 与 envelope",
                ),
            }
        }
        ("POST", "/api/logout") => match auth(g, &req).and_then(|(a, d)| g.revoke(a, d)) {
            Ok(()) => reply(socket, "200 OK", "text/plain", "已退出"),
            Err(e) => fail(socket, e),
        },
        ("GET", "/ws") => match &req.ws_key {
            Some(key) => subscribe(socket, g, svc, key, cfg),
            None => Err(io::ErrorKind::InvalidInput.into()),
        },
        _ => reply(socket, "404 Not Found", "text/plain", "未知路径"),
    }
}

pub(crate) fn auth(g: &Gateway, req: &Request) -> Result<(u64, u32), GatewayError> {
    let t = req.bearer.as_deref().unwrap_or("");
    g.authenticate(t, now_ms())
}
