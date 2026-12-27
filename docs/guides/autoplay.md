# 自动代玩

`mw-autoplay` 不开窗口，从空手开始一局生存，按配方表自己排目标往后做，记下每一步的用时、卡住原因和坐标。用来验证多种子下的稳定可通关性，不用人从头玩到尾。

```sh
cd client
cargo run --release --locked -p mw-autoplay -- --seed 2026 --out /tmp/autoplay.md
```

| 参数 | 作用 |
| --- | --- |
| `--seed N` | 单种子运行时的世界种子，默认 `2026` |
| `--seeds default\|s1,s2,...` | 多种子批跑（`default` 为 `2026,1337,4242,7777,9001`） |
| `--retries N` | 每个种子的最大尝试次数（单种子默认 `1`，批跑默认 `2`） |
| `--min-pass-rate R` | 多种子最终通过率门禁阈值（`0.0..=1.0`，默认 `0.8`） |
| `--min-first-try-rate R` | 多种子首次成功率门禁阈值（`0.0..=1.0`，默认 `0.6`） |
| `--out 文件` | Markdown 报告输出路径（单种子每做完一步更新，批跑/汇总写汇总报告）；不给就打印 |
| `--json-out 文件` | 结构化 JSON 输出路径（单种子或汇总报告，失败时同样落盘） |
| `--aggregate-dir 目录` | 递归汇总已有单种子 JSON 文件，输出 Markdown/JSON 并按阈值判定门禁 |
| `--until 里程碑` | 做到这一步就停 |
| `--need 里程碑` | 这一步没做到就以失败退出 |
| `--plan 物品` | 只打印这样东西最省的做法 |
| `--save 目录` | 把存档留在这个新目录，并写下设备清单 `places.txt`（仅单种子且 `--retries 1`） |
| `--from 里程碑` | 成品开局：前面里程碑的东西直接发下来（开作弊用 `/give`），从这步做起；用时不能和空手跑的比 |
| `--loud` | 边玩边打印在做什么 |
| `--works 项,项` | 不跑里程碑，只在超平坦世界里建厂并试着投产（见下节） |
| `--rate N` | 最多按 N 倍速跑；不给就能多快就多快 |

## 建整座厂

`--works chip_shop` 走玩家的入口建一座厂房：把料放进工程仓和箱子，在终端上照图纸开工，飞行机搭完后在墙外摆水泵、蒸馏釜、电解机、发电机和管线，往进料口投料，等出料口出成品。代码在 `client/autoplay/src/works/`，每座厂墙外怎么接写在 `outside.rs` 的 `SPECS` 里。

`--works` 可以用逗号连着跑几项，每项开一个超平坦世界。现在有四项：

| 项 | 做到哪一步 |
| --- | --- |
| `tungsten_plate` | 发机器、创造电源、钨精矿和硫粉，代玩自己摆泵接管，做出钨板（见下节） |
| `chip_shop` | 照图纸建成芯片车间，蒸馏水和氢气送进厂；出不了裸片，氧气送不进去（#5074） |
| `particle_collector` | 摆收集器、接电，取到星际微粒 |
| `catalyst_forge` | 搭小型催化熔炉、酿催化液、投料，炼出星熔合金 |

出明细表（写进 `docs/design/content/volume/autoplay/`）：

```sh
cargo run --release --locked -p mw-autoplay -- --mode factory --works chip_shop,particle_collector,catalyst_forge --json-out /tmp/works/seed.json
cd .. && python3 -B tools/playtest/autoplay_table.py /tmp/works --name works --title "整座厂（建厂料、机器和投料开作弊发放）"
```

最近一次结果见[整座厂明细表](../design/content/volume/autoplay/works.md)。

看结果时要记着：

- 建厂的料、机器、煤和进料是开作弊直接发的，电源用创造电源（默认四档，代玩会右键调到要的档），用时不能当游戏时长。
- 水泵只有装在地下水脉上才出水；代玩按世界种子算出水脉位置，玩家要靠勘探。
- 五档以上的变压器是占地很大的整件，代玩还不会给它留地方，所以没走生存里的供电。
- 长时间干等时代玩夜里会被怪打死，死亡和用时会因此偏高。

## 流体配方

代玩做流体配方（`client/autoplay/src/fluid/`）时把机器摆成一行：源头在西头，中间接流体管，每台机器身后单独接一列电。投料、取到成品后整行拆掉，罐里剩下的流体不会堵住下一种做法，机器也能接着用。进料流体缺多少，上游几级就按比例多跑几次。

现在不会的：

- 一台机器进两种流体；
- 从第二个输出罐取流体（要贴泵件）；
- 零档取水机（要紧挨天然水面），取水一律用抽地下水脉的；
- 给五档以上的机器接生存里的电（变压器是占地很大的整件），只有发了创造电源时能开。

`--works tungsten_plate` 是这套摆线的验收：浸出、还原、烧结、浇铸四步都走到，料和机器是作弊发的。

## 多种子验收与工作流

里程碑在 `client/autoplay/src/goals.rs`，加一行就多跑一步。工作流 `autoplay.yml`（打版本标签或手动触发）拆分为三个任务：

1. `plan`：校验种子列表、目标里程碑、重试次数、通过率与首次成功率阈值，以及单种子超时上限。
2. `play`：按种子矩阵并行运行（`fail-fast: false`），单种子默认做到“铁粉”。即使超时或异常退出未产生 JSON，也会写出占位失败 JSON 便于汇总。
3. `gate`：收集全部单种子 JSON，调用 `--aggregate-dir` 输出汇总 Markdown/JSON，打印到任务日志并上传 `autoplay-summary` 产物，未达门禁阈值则失败退出。

汇总报告包含：

- 门禁结论、多种子最终通过率与首次成功率；
- 逐种子通过/失败、首次通过状态、尝试次数、耗时与失败原因/坐标；
- 各已完成里程碑的游戏时间与墙钟时间分布（P50 / P99 / 最大值）；
- 卡死/失败阶段分布与逐条失败坐标明细（64 位 `Coord`）。

## 给一个时代加里程碑

默认模式的里程碑表在 `client/autoplay/src/goals.rs`，`--mode factory` 的在 `goals_factory.rs`。一步一行：

```rust
goal("蒸汽", "黄铜锭", &[("ingot_brass", 4)], 60),
```

依次是时代、里程碑名、要拿到手的物品键和数量、游戏内分钟时限。怎么做出来不用写：来源表从方块掉落和配方里自动翻。
加完用 `--from 里程碑名 --until 里程碑名` 单独验这一步；做不出时报告的“结果”一栏写着缺什么。
整座厂的产物代玩还建不出来（#4997）。

## 明细表入库

批跑的单种子 JSON 汇成表，写到 `docs/design/content/volume/autoplay/`（时代、里程碑、做成率、游戏内用时、死亡、
卡点、种子和版本）：

```sh
for s in 2026 1337 4242 7777; do
  client/target/release/mw-autoplay --mode factory --from 里程碑 --seed $s --json-out /tmp/era/$s.json --out /tmp/era/$s.md &
done; wait
python3 -B tools/playtest/autoplay_table.py /tmp/era --name 06-info --title 信息时代 --write-measured
```

`--write-measured` 同时改内容总表里对应行的“代玩实测”栏并重写总表。

## 怎么跑

世界由进程内服务开，走单机和联机同一条路：动作发成命令，箱子、熔炉和机器的内容向服务端要，服务端的世界由它
一拍一拍地推。服务端用虚拟时钟核对走路速度：时钟只随服务端的拍子走，跑多快都按游戏时间算，不会被判超速。
2026-12-27 在 4 核云端机器上量得：单开一个种子约 28 倍速，4 个并行时各约 17 到 22 倍。耗时主要在模拟本身和
几个线程之间的往返等待，没有固定的睡眠。报告里“拉回”一列记被服务端改位置的次数。

## 轻量版

`--edition light` 开轻量版世界，走 `client/autoplay/src/goals_light.rs` 的里程碑表，目标是“第一次自动下单”：

```sh
cargo run --release --manifest-path client/Cargo.toml -p mw-autoplay -- \
  --edition light --seed 2026 --out light.md
```

里程碑的件数照轻量版第一章主线的持有条件给，`goals_light/tests.rs` 核对订单任务的全部前置都有里程碑覆盖。最后一步摆一排库网、写一张木棍的工艺卡、下单，只认任务书记下的 `light:first_order`，手里拿到东西不算。`--from 里程碑` 在这张表上不能用来直接测最后一步：成品一次发完时背包放不下，有些持有条件记不上。

## 它守的规矩

- 只用玩家有的入口：每帧键鼠输入、背包点击、机器窗口上的按钮。不发物品，不传送，不改世界。
- 看得见的矿才算知道。地下的矿要挖开才看得见。
- 点一下要等服务端回话才算完；走路、挖掘、烧炼都按游戏时间算。
- 会饿、会受伤、会死，死了自己去捡遗物箱。
- 背包快满就做箱子存起来，要用再回去取。
- 存档放在系统临时目录，跑完就删。不存档的局走远了会忘掉改过的方块，不能用来代玩。

## 截图看画面

```sh
cargo run --release --locked -p mw-autoplay -- --seed 2026 --until 熔化机和铸造机 --save /tmp/play
MW_AUDIT_SAVE=/tmp/play cargo run --release --locked -p mw-desktop -- --audit /tmp/tour
```

真实客户端打开这份存档，走到每种设备跟前截一张外观，再右键开窗截一张。没有显卡时的设置见[试玩自查](self-audit.md)。

## 怎么看结果

- 种子相同，两次运行也会有出入，因为区块载入的先后不固定；因此门禁同时考核最终通过率与首次成功率。
- 用时是下限。它不看教程、不迷路，也不停下来想，真人要慢得多。
- 它不会判断画面好不好看、手感好不好，这些仍要人看。
- 找矿时间随种子变化很大，其余各步比较稳定。
