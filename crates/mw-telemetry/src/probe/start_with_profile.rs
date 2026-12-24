//! 从 `probe` 拆出：`start_with_profile`、`drop_probe`、`serve`。

use super::*;

impl Drop for Probe {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.file);
    }
}

pub(super) fn serve(
    conn: TcpStream,
    hub: &Telemetry,
    token: &str,
    stop: &AtomicBool,
    ext: Option<&dyn Extension>,
) {
    let _ = conn.set_nonblocking(false);
    let _ = conn.set_read_timeout(Some(Duration::from_millis(500)));
    let Ok(mut out) = conn.try_clone() else {
        return;
    };
    let mut input = BufReader::new(conn);
    let mut line = String::new();
    while !stop.load(Ordering::Relaxed) {
        match (&mut input).take(MAX_LINE).read_line(&mut line) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(_) => return,
        }
        if !line.ends_with('\n') {
            if line.len() as u64 >= MAX_LINE {
                return;
            }
            continue;
        }
        let parsed = serde_json::from_str::<Value>(line.trim());
        line.clear();
        let reply = match parsed {
            Ok(req) if req.get("token").and_then(Value::as_str) == Some(token) => {
                handle_with(hub, &req, ext)
            }
            Ok(_) => json!({"ok": false, "error": "令牌错误"}),
            Err(e) => json!({"ok": false, "error": format!("请求不是合法 JSON：{e}")}),
        };
        if writeln!(out, "{reply}").is_err() {
            return;
        }
    }
}

impl Probe {
    /// 同 [`Self::start_with`]，并在 `endpoint.json` 中可选写入 `"profile"` 字段。
    pub fn start_with_profile(
        hub: Telemetry,
        port: u16,
        dir: &Path,
        ext: Option<Arc<dyn Extension>>,
        kind: &str,
        control: bool,
        profile: Option<&str>,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let (file, token) = write_endpoint(dir, addr, kind, control, profile)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("mw-probe".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            let (hub, token, flag, ext) =
                                (hub.clone(), token.clone(), flag.clone(), ext.clone());
                            let _ = std::thread::Builder::new()
                                .name("mw-probe-conn".into())
                                .spawn(move || serve(conn, &hub, &token, &flag, ext.as_deref()));
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            })?;
        Ok(Self { addr, stop, file })
    }
}
