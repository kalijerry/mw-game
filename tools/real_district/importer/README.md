# 把封存街区导入单人存档

`install(package, save_root, slug)` 接受当前制作流程 `production pack` 的交付目录，把所选街区放入 `save_root/worlds/`，并返回最终世界目录。`slug` 使用发布清单里的小写街区标识。导入器读取封存包和现有世界的导入记录。游戏使用复制后的文件继续游玩。

Windows 常规桌面端设置了 `MW_SAVE_DIR` 时使用该目录，否则使用 `%LOCALAPPDATA%/mw-game`。`default_save_dir(game)` 返回这个根目录。相对的 `MW_SAVE_DIR` 按客户端从程序所在目录启动解析。设置 `MW_NO_SAVE` 后无法在客户端列出存档，此时应先在客户端的启动环境中启用存档。实验版另在存档根下使用 `lab`，使用实验版时可显式选定对应的存档根。

首次导入前核对整个交付包的 `seal.json`，以及所选街区的发布、数据来源、原生读回、离屏截图、复核和世界文件记录。原生检查针对制作工具输出的主维度代文件布局，核对最新代的文件归属和校验和、出生点及本地宿主记录。封存摘要用于检查文件完整性，复核以可信制作流程为前提。实走、客户端资源兼容性和图块原件由制作流程验收。

导入在存档根下暂存已校验的文件，再原子改名到 `worlds`。Windows 和 Linux 使用系统的禁止替换操作，因此同名世界、文件或链接仍会占用原位置。复制失败时清理暂存目录；系统中断后留下的暂存目录也在世界列表之外。请使用普通目录和同一存储卷，并让交付目录在导入期间保持只读。目录链中的符号链接或目录联接，以及封存包内的链接或特殊文件会被拒绝。

相同的街区标识与原始世界文件复用有导入记录的世界，即使玩家已经编辑或重命名该世界。精修变化会分配新位置，即使底图版本相同。世界身份写在副本里的 `.district-import.json`；保留这个文件可继续识别原来的世界。

## 在隔离存档根复验

在仓库根目录运行。`$pack` 指向只读的封存交付目录，`$save` 指向专用验收目录，`$slug` 为该包内的街区标识。

```powershell
$pack = 'F:/districts/play-02'
$save = 'F:/districts/import-check'
$slug = 'cn_nantou'
py -3.12 -B -c "import sys; from pathlib import Path; from tools.real_district.importer import install; print(install(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]))" $pack $save $slug
py -3.12 -B -m unittest tools.real_district.importer.test_importer
```

相同参数重跑应返回同一目录。若要通过游戏确认列表显示，请在客户端启动进程里把 `MW_SAVE_DIR` 设成 `$save` 并进入单人列表。自动测试覆盖重复导入、玩家改名、同底图的精修新版、目标同名、损坏封存、来源记录不符、原生文件校验失败、链接、复制中断和并发导入。
