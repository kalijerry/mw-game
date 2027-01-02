//! 不带参数启动（双击即开服）：在程序旁边建配置和世界，之后就是一次账号开服。

use crate::host_cli;
use anyhow::{bail, Context, Result};
use aws_lc_rs::rand::{SecureRandom as _, SystemRandom};
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_packs::Edition;
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};

const SETTINGS: &str = "server.txt";
const DEFAULT_BACKUP_MINUTES: u32 = 30;
const TEMPLATE: &str = "# 服务器设置。改完关掉窗口重新启动。以 # 开头的行不生效。
# 第一次建世界时用的版本：full 完整版，light 轻量版。世界建好后改这里不起作用
edition = full
# 仅首次建档读取：是否启用铁甲蒸汽海战可选玩法包（on 启用，off 关闭）
naval = off
# 仅首次建档读取。留空使用默认地形，山海大陆填 ranges:presets/grand
landscape =
# 监听地址和端口
listen = 0.0.0.0:28080
# 邀请码：填了以后，只有知道它的人能注册新账号。留空表示谁都能注册。
invite =
# 管理员账号名，多个用逗号隔开
admin =
# 开服时自动请路由器开端口（UPnP / NAT-PMP），关服时撤掉。off 表示不开
portmap = on
# 每隔多少分钟自动存档并备份一次，0 表示只在关服时存档
backup_minutes = 30
# 把世界种子发给进服的玩家，他们才看得到远处地形和俯视地图。off 表示不发。
# 开着时，改过客户端的人能推算矿和遗迹的位置，公开服建议改成 off
share_seed = on
# 关掉玩家的地图功能，可填 minimap、radar、waypoints、caves，多个用逗号隔开
map_off =
# 快捷栏或装备栏里带着这件物品才显示小地图（填物品标准名，如 base:stone），留空不要求
map_item =
";

#[derive(Debug, Default, PartialEq)]
struct Settings {
    edition: Edition,
    naval: bool,
    landscape: Option<String>,
    listen: Option<String>,
    invite: Option<String>,
    admins: Vec<String>,
    backup_minutes: Option<u32>,
    portmap: Option<String>,
    share_seed: Option<String>,
    map_off: Option<String>,
    map_item: Option<String>,
}

fn parse(text: &str) -> Result<Settings> {
    let mut settings = Settings::default();
    for (number, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            bail!("{SETTINGS} 第 {} 行缺少“=”", number + 1);
        };
        let value = value.trim();
        match key.trim() {
            "edition" if value.is_empty() => {}
            "edition" => {
                settings.edition = Edition::from_id(value).with_context(|| {
                    format!("{SETTINGS} 第 {} 行只能填 full 或 light", number + 1)
                })?;
            }
            "naval" if matches!(value, "on" | "off") => settings.naval = value == "on",
            "naval" => bail!("{SETTINGS} 第 {} 行只能填 on 或 off", number + 1),
            "landscape" if value.is_empty() => {}
            "landscape" if value.contains(":presets/") => {
                settings.landscape = Some(value.into());
            }
            "landscape" => bail!("{SETTINGS} 第 {} 行需要地形预设 ID", number + 1),
            "listen" if !value.is_empty() => settings.listen = Some(value.into()),
            "invite" if !value.is_empty() => settings.invite = Some(value.into()),
            "admin" => settings.admins.extend(
                value
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned),
            ),
            "backup_minutes" => {
                settings.backup_minutes = Some(
                    value
                        .parse()
                        .with_context(|| format!("{SETTINGS} 第 {} 行要填分钟数", number + 1))?,
                );
            }
            "portmap" if matches!(value, "on" | "off") => settings.portmap = Some(value.into()),
            "portmap" => bail!("{SETTINGS} 第 {} 行只能填 on 或 off", number + 1),
            "share_seed" if matches!(value, "on" | "off") => {
                settings.share_seed = Some(value.into());
            }
            "share_seed" => bail!("{SETTINGS} 第 {} 行只能填 on 或 off", number + 1),
            "map_off" if !value.is_empty() => settings.map_off = Some(value.into()),
            "map_item" if !value.is_empty() => settings.map_item = Some(value.into()),
            "listen" | "invite" | "map_off" | "map_item" => {}
            other => bail!("{SETTINGS} 第 {} 行的“{other}”不认识", number + 1),
        }
    }
    Ok(settings)
}

/// 首次运行建好配置和世界，返回交给 `host` 的参数。
fn prepare(dir: &Path) -> Result<Vec<String>> {
    let settings = dir.join(SETTINGS);
    if !settings.exists() {
        std::fs::write(&settings, TEMPLATE).with_context(|| format!("写不进 {}", dir.display()))?;
        println!("已生成设置文件 {}", settings.display());
    }
    let settings = parse(&std::fs::read_to_string(&settings).context("读设置文件")?)?;
    let world = dir.join("world");
    if !world.join("world.txt").is_file() {
        let mut seed = [0; 8];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| anyhow::anyhow!("取随机种子失败"))?;
        println!("第一次启动，正在建新世界……");
        let base_seed = i64::from_le_bytes(seed);
        let mut spec = if settings.naval {
            NewWorldSpec::naval(base_seed)
        } else {
            NewWorldSpec::new(base_seed)
        };
        spec.edition = settings.edition;
        if let Some(id) = settings.landscape {
            spec.preset = id;
        }
        create_world_with(&world, &spec)?;
        println!("世界建在 {}", world.display());
    }
    let mut args = vec![world.to_str().context("路径含无法识别的字符")?.to_owned()];
    if let Some(listen) = settings.listen {
        args.extend(["--listen".into(), listen]);
    }
    if let Some(invite) = settings.invite {
        args.extend(["--invite".into(), invite]);
    }
    // 设置文件里没写这一行也按默认值备份。
    let minutes = settings.backup_minutes.unwrap_or(DEFAULT_BACKUP_MINUTES);
    if minutes > 0 {
        args.extend(["--backup-every".into(), minutes.to_string()]);
    }
    if let Some(portmap) = settings.portmap {
        args.extend(["--portmap".into(), portmap]);
    }
    if let Some(share) = settings.share_seed {
        args.extend(["--share-seed".into(), share]);
    }
    if let Some(off) = settings.map_off {
        args.extend(["--map-off".into(), off]);
    }
    if let Some(item) = settings.map_item {
        args.extend(["--map-item".into(), item]);
    }
    for admin in settings.admins {
        args.extend(["--admin".into(), admin]);
    }
    Ok(args)
}

fn folder(args: &[String]) -> Result<PathBuf> {
    match args {
        [] => Ok(std::env::current_exe()?
            .parent()
            .context("找不到程序所在目录")?
            .to_owned()),
        [dir] => Ok(PathBuf::from(dir)),
        _ => bail!("{}", crate::USAGE),
    }
}

pub(super) async fn start(args: &[String]) -> Result<()> {
    let result = async {
        let dir = folder(args)?;
        std::fs::create_dir_all(&dir)?;
        host_cli::host(&prepare(&dir)?).await
    }
    .await;
    // 双击打开时出错窗口会立刻消失，停住让人看清。
    if let Err(error) = &result {
        if std::io::stdin().is_terminal() {
            eprintln!("开服失败：{error:#}");
            eprintln!("按回车键关闭。");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_parses_to_defaults_and_values_are_read() {
        let settings = parse(TEMPLATE).unwrap();
        assert_eq!(settings.listen.as_deref(), Some("0.0.0.0:28080"));
        assert_eq!((settings.invite, settings.admins.len()), (None, 0));
        assert_eq!(settings.backup_minutes, Some(DEFAULT_BACKUP_MINUTES));
        let settings = parse("\u{feff}invite= abc \nadmin=a, b，c\n").unwrap();
        assert_eq!(settings.invite.as_deref(), Some("abc"));
        assert_eq!(settings.admins, ["a", "b", "c"]);
        assert_eq!(parse(TEMPLATE).unwrap().share_seed.as_deref(), Some("on"));
        let off = parse("share_seed = off").unwrap();
        assert_eq!(off.share_seed.as_deref(), Some("off"));
        assert!(parse("share_seed = maybe").is_err());
        assert!(parse("port = 1").is_err());
        assert_eq!(parse(TEMPLATE).unwrap().edition, Edition::Full);
        assert_eq!(parse("edition = light").unwrap().edition, Edition::Light);
        assert!(parse("edition = heavy").is_err());
        assert!(!parse(TEMPLATE).unwrap().naval);
        assert!(parse("naval = on").unwrap().naval);
        assert!(parse("naval = maybe").is_err());
        assert!(parse(TEMPLATE).unwrap().landscape.is_none());
        let choice = parse("landscape = ranges:presets/grand").unwrap();
        assert_eq!(choice.landscape.as_deref(), Some("ranges:presets/grand"));
        assert!(parse("landscape = ./pack.txt").is_err());
    }
}
