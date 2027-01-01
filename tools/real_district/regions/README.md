# 七地独立街区制作

每个样板有 500 × 500 个地面格，东为 +X，南为 +Z。选区之外接平坦预设。仅制作端需要依赖和网络快照，游玩时不连接地图服务。上游清单独立于区域精修代码。配套 #7589、#7590。

## 从锁定输入制作

在仓库根运行，准备 Python 3.12 的独立环境。样板需要同码的 `tools/real_district/districts/<code>.py` 精修模块。首次联网取图后保存整个缓存目录；源地址有版本、有效期或可用性限制。不随意改摘要接受新文件。

```sh
python -m pip install -r tools/real_district/regions/requirements.txt
cargo build --locked --manifest-path client/Cargo.toml -p mw-local-host --example district
python -B -m tools.real_district.regions cn fetch cache
python -B -m tools.real_district.regions cn build cache client/target/debug/examples/district samples/cn
python -B -m tools.real_district.regions cn shots samples/cn path/to/mw-game shots/cn
```

若另设构建目录，请调整示例程序路径。Windows 可执行文件以 .exe 结尾。
切换代码即可制作其余样板。每次使用新的输出路径。

| 代码 | 位置 | 设计重点 |
| --- | --- | --- |
| cn | 深圳东门老街 | 步行商业街、双檐门廊 |
| tw | 台北西门町 | 骑楼、入口铺装 |
| hk | 中环至半山扶梯 | 入坡段、步道、静态梯道 |
| gb | 伦敦七街口 | 放射路口、日晷柱 |
| fr | 巴黎圣米歇尔广场 | 喷泉、桥头 |
| de | 柏林哈克市场 | 高架、市场 |
| us | 纽约苏豪区 | 铸铁立面、橱窗 |

## 保存与复验

- `inputs.json` 锁定中心、比例、每块数据地址、长度和摘要。制作时逐块复核。原始数据和成品不进源码树，署名和适用范围见 [SOURCES.md](SOURCES.md)。
- `base` 是自动层，`base-info.json` 记录体素柱摘要，`entrances.json` 记录候选门洞。保留基底，切勿在其中游玩。
- `patch.json` 记录人工设计的实际体素差异。制作会逆向回放并对比原始柱，再按底图版本校验、正向应用。可给 build 追加 `--patch path/to/patch.json` 复用已经复核的补丁；换版需重新核对。
- `world` 是独立的试玩副本。只把这个目录复制到新建的存档根目录下的 `worlds/<code>`，让客户端的 `MW_SAVE_DIR` 指向该根目录。不要覆盖旧世界。
- `result.json` 记录试玩档摘要、机位、变更柱数和从出生点到一处门内的离散路径长度。连通性检查只验证支撑和两格净空。离屏拍摄从副本读取已核验文件，在高画质档生成日景、俯视、夜景，不接收桌面输入。两者均不能替代玩家实走。

## 精度边界

瓦片缓冲在所有权边界裁切。等高相邻体块可能合并，一个轮廓也可能包含多栋楼。渲染高度没有逐栋实测保证，缺失或不高于 5 米的记录按轮廓短边估层。地势取低频起伏，用清单里的 gain 缩放相对中心的高差，压低树冠和楼体造成的异常。桥梁、门窗与店面含人工设计。水面按样板统一标高，小于 180 格的装饰池由精修处理。楼层未全部打通，梯道无自动运行动画，选区边缘在高空可见。
