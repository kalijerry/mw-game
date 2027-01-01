# 街区工坊

Windows 端独立制作程序。选取 500 × 500 米范围，生成可玩的原生世界，复核通过后添加到游戏的单人列表。制作在独立进程中进行。游戏无需预先打开。

## 从选址到导入

1. 双击 `MW-District-Studio.exe`。先在“路径设置”核对游戏程序、制作缓存和单人存档根目录。常规安装优先读取 `MW_SAVE_DIR`，否则使用本地用户数据目录下的 `mw-game`。客户端与工坊应使用相同的存档根。制作目录需要可写，且应放在玩家存档之外。
2. 从已有的 14 个街区选择，或在下拉框末尾选“自定义经纬度”。填世界名称、纬度、经度，使用十进制度数，北纬和东经为正。当前中心范围为纬度 ±80°、经度 ±179°。自定义地点按真实道路和建筑轮廓生成门灯、普通街区和观察机位，没有专属地标精修。无建筑、无可通行街面或高差过大的区域可能无法生成。
3. 首次取图勾选“允许下载缺少的地图图块”。未勾选时只读本地缓存。保留 `tiles` 和 `selections`，来源版本可能下线。点击“生成世界并自动实走”，后台运行建档工具，再用实际客户端离屏生成高画质 1920 × 1080 街景、鸟瞰和夜景。
4. 实走用正式玩家移动与碰撞规则，从原生存档出生点进入一处建筑。通过后显示移动更新次数、入口净空与高度来源统计。失败会停止，不会写入游戏目录。每处只抽查一条成功路线，无法保证任意建筑和楼层均可进入。
5. 点“逐栋高度”按轮廓编号和局部中心坐标核对建筑。低可信记录优先。需要修正时选择建筑、填写米数、来源类型和出处，再点“保存并重建”。校正单独写在 `heights`，与当前轮廓摘要绑定。高度不能代表实测精度，请将目测数据标为估算。预留地标由各自的精修层负责。
6. 对照街景、鸟瞰和夜景检查穿墙、断层和遮挡，点击图片可放大。逐张确认后，点“通过复核并导入”。取消自动导入可以只生成独立包。游戏已打开时重新进入单人世界列表。相同版本重复导入保留原进度，新的内容进入另一个目录。
7. 生成失败时检查错误详情，修正路径、图块或选区后重试。先前完整的阶段可以复用。相同版本只需制作一次，请避免同时在多个窗口生成同一街区。若手动替换了游戏资源但客户端文件未变化，请另选制作目录重新验证。

## 从仓库构建

需要合入 #7624 的高度记录、#7625 的原生移动验收、#7626 的导入模块与 #7627 的制作端。使用带图形组件的 Python 3.12 和可用的客户端发布包，以下命令从仓库根目录运行。打包依赖只安装到制作环境。

```powershell
py -3.12 -m venv F:/district-tools
$py = 'F:/district-tools/Scripts/python.exe'
& $py -m pip install -r tools/real_district/regions/requirements.txt pyinstaller==6.22.3
cargo build --locked --manifest-path client/Cargo.toml -p mw-local-host --example district
$bridge = 'client/target/debug/examples/district.exe'
& $py -B -m tools.real_district.studio.package --bridge $bridge --output E:/Game-s/MW-District-Studio
```

如果设置过 `CARGO_TARGET_DIR`，按本机目录调整原生程序路径。打包器只写新目录，运行隐窗自检通过后才发布。复制程序时一并保留 `_internal`。位置偏好写入同级的 `settings.json`。直接从源码运行可用 `& $py -B -m tools.real_district.studio`。

## 复核安装

```powershell
$exe = 'E:/Game-s/MW-District-Studio/MW-District-Studio.exe'
Start-Process -FilePath $exe -ArgumentList '--check','F:/check.json','gb_towerbridge' -Wait -WindowStyle Hidden
```

报告路径应为新文件。省略末尾标识时只检查安装、界面和场景摘要。指定预设时还要有本机图块，检查生成、实走和离屏出图，不自动批准图片、不导入玩家存档。失败详情见同名追加 `.log` 的文件。

批量制作见 [生产流程](../production/README.md)，来源与适用范围见 [数据说明](../regions/SOURCES.md)。测试与制作仅供本地评估，外发前请另行复核授权。
