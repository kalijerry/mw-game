# 任务书章节文件

任务书由几层章节文件叠成：底座默认、各玩法包默认、世界的自定义层。后面的层按标识覆盖前面的层。规则和数据形状在 [`mw-quest`](../../crates/mw-quest/src/lib.rs)，一层对应 `Layer`。服务端接线在 `network/src/authority/quest/`，游戏内编辑在另外的单子里做，见总单 #4822。

## 一个文件

```json
{
  "chapters": [
    {"id": "base:start", "title": {"zh": "起步", "en": "Start"}, "group": "底座", "icon": "workbench", "order": 0}
  ],
  "quests": [
    {
      "id": "base:first_furnace",
      "chapter": "base:start",
      "title": {"zh": "第一座熔炉", "en": "First furnace"},
      "desc": {"zh": "熔炉解开金属。", "en": "A furnace opens up metals."},
      "pos": [2, 0],
      "requires": ["base:wooden_pick"],
      "tasks": [{"type": "craft", "item": "furnace"}],
      "rewards": [{"type": "item", "item": "coal", "count": 8}]
    }
  ]
}
```

- 标识写作 `包名:名称`，全书唯一。进度按任务标识记，改标题、位置和奖励都不丢进度。
- 物品和方块用游戏里的物品键（`furnace`、`iron_ingot`），不带 `base:`；维度写 `base:far` 这样的维度键。
- `title`、`desc`、`group` 可以只写一句话，也可以按语言分开。默认内容中英都写。
- `pos` 是节点图上的格子位置。
- `requires` 可以指向别的章节。`need` 写 1 表示任一前置即可，不写表示全部。
- `optional` 不计入章节进度；`hidden` 解锁前不显示；`repeat_ms` 是完成后隔多少游戏毫秒重新开始。

## 完成条件

一个任务的全部条件都达到才算完成。`count` 不写是 1。`item`、`block`、`mob` 可以写一个键名，也可以写几个互相顶替的键名。

| `type` | 字段 | 含义 |
| --- | --- | --- |
| `have` | `item`、`count` | 背包里同时持有，不收走；达到过就一直算数 |
| `submit` | `item`、`count` | 交出并收走，可分多次、多人凑齐 |
| `craft` | `item`、`count` | 解锁后手工合成（随身或工作台）；机器做出来的不算，改用 `place` 或 `have` |
| `place` / `break` | `block`、`count` | 解锁后放置或挖掘 |
| `kill` | `mob`、`count` | 解锁后击败 |
| `visit` | `dimension`、`at`、`radius` | 到过某维度；`at` 写 `[x, z]` 时要走到附近 |
| `signal` | `key`、`count` | 玩法包上报的计数（产量、成形、研究等），键名由上报方约定 |
| `check` | 无 | 玩家自己勾选 |

## 奖励

`{"type":"item","item":…,"count":…}`、`{"type":"xp","amount":…}`、`{"type":"coins","amount":…}`，以及多选一 `{"type":"choice","options":[{"item":…,"count":…}]}`。进度全队共享，奖励每人各领一份。工分进领奖人自己的钱袋，和村民交易用的是同一个。默认任务的奖励不要给主线下一步必须自己做出的首件。

## 质量标准

默认任务按下面几条写，完整版和轻量版相同。凑数的不算完成目标。

1. **不逐档、逐品种列。** 同一条升档链最多两条任务；作物、菜肴、染色、战利品这类合成“任意 N 种”，物品写成互相顶替。换档或换品种带来新能力的可以单列，说明写清新能力。
2. **不重复别处的条件。** 完成条件和主线或别的章节相同，玩家一进来就自动打勾。写通往那件东西的步骤，或它之后的用处。做法不同，或拿到后能做的事不同，可以各成一条。
3. **不能只有“持有”。** 要有把东西用起来的任务：放置、交付、击败、抵达，或可重复的供货。大宗供货用 `repeat_ms`。
4. **奖励用得上。** 至少一半任务给下一步用得上的少量材料；不全给经验，也不给能跳过一段的设备。
5. **前置有因果。** 每章有几处汇合，说明几条线要一起用。
6. **文字写给玩家看。** 标题写正式中英文名，不出现键名；说明写清解决什么问题、接下来通向哪里，并对照代码核实。
7. **写不满如实报数。** 空出的条数用新工序、新选择和产线补，不换材料、换档补。

`quest_data` 测试会查其中机器能判断的部分，规则在 [`quality.rs`](../../crates/mw-quest/src/quality.rs)：

| 查什么 | 门槛 |
| --- | --- |
| 完成条件重复 | 同一章里不许；和别的章节重复只提示，由统筹记账。持有和合成算同一种；数量差 8 倍以上算备料，可重复任务不查 |
| 逐档 | 抹掉档位号后条件相同的，最多两条。同一章里超过算失败，几章合起来超过只提示 |
| 文字 | 标题中英文都有，不是键名；中文说明至少 9 个字，不等于标题 |
| 奖励 | 5 条以上的章节，至少一半给物品。工分不算物品 |
| 用起来 | 8 条以上的章节，至少四分之一是放置、交付、击败、抵达、挖掘、上报计数或可重复；可重复的最多顶一半。`group` 是“主线”的章节不查，放置只在解锁后计数，不逼人拆了重摆 |

第 5 条、说明是否属实、逐品种凑数靠人看；测试另会打印条件可能重叠的任务，供人核对。已合入但不达标的记在 [`debt.txt`](../design/quests/debt.txt)，改好就划掉，漏划只提示、不算失败。写新任务时不许往里加；只有统筹同步主干时用 `MW_WRITE_QUEST_DEBT=1` 重跑 `quest_data` 自动记账。总表的“合格任务”不计名单里的章节和任务。

## 自定义层

同样的写法，多两个字段：

```json
{
  "drop_defaults": false,
  "remove": ["base:first_furnace", "industry:steam"],
  "chapters": [],
  "quests": []
}
```

- 新增：写一个新标识。
- 修改：写同一个标识，整条替换。
- 删除：标识写进 `remove`；删章节连它的任务一起删。
- 整套换掉：`drop_defaults` 写 `true`。

写错不会让世界打不开：有问题的条目会被忽略或绕开，并给出说明（缺前置则去掉该前置，前置成环则清掉环上一个任务的前置）。认不出的字段按整个文件写错处理。

## 默认章节放哪

`crates/mw-packs/data/quests/<包>/<任意名>.json`。`<包>` 是 `base` 或 `mw-packs` 的特性名（`machine`、`vault`、`magic`……），没启用的包整层不装。加文件即生效，不用登记。装载入口是 `mw_packs::quests::default_layers`。

改完跑：

```bash
MW_WRITE_QUESTS=1 cargo test --manifest-path client/Cargo.toml -p mw-play --test quest_data
```

它核对全部默认任务：断链、成环、物品不存在、生存里拿不到、重复标识，并把每个章节写成表放进 `docs/design/quests/`、打印各章节任务数。不带 `MW_WRITE_QUESTS` 时只核对，表过期会失败。

## 服务端

世界的自定义层是世界目录里的 `quests.json`，格式和默认章节相同，开服时读一次。写错时忽略整个文件并在日志里说明。

进度按队伍记在世界里，没入队的玩家各记各的，入队时并进队伍。挖掘、放置、手工合成和近战击败在命令成功时记；持有物品、到达位置和可重复任务的冷却每秒巡查一次。领奖和交付同背包改动一起写进交接日志。

服务端现在上报的信号（其他键名还不会被记上）：

- `made:<物品键>`、`made_fluid:<流体键>`：机器产出，见下一节。
- `vault:order_done`：玩家在终端下的库网订单做完时记一次。服务重启前下的单不记。
- `route:module`：往调度节点插进一块模块记一次。只算某一种时用 `route:module/<模块名>`：`receive`、`supply`、`maintain`、`desk`、`extract_t0` 至 `extract_t2`（任一档另记 `extract`）、`sweep`、`terminus`。扩位件不算。
- `plant:output/<厂名>`：一座整厂从出料口运出货，按件记，流体每 100 毫升算一件。厂名是终端方块 `plant_terminal_<…>` 对应的类型名（`steel`、`glass`、`cement`、`water`、`alum`、`copper` 等，见 `crates/mw-factory-host/src/plants/`）。加上 `/<货>`（物品或流体键，如 `plant:output/steel/ingot_steel`）只算这一种。任务用带货名的写法：不带的会把煤气、废水这类副产也算进去。
- `structure:formed/<蓝图编号>`：自家多方块每次成形记一次，重启不重复记；任务解锁前搭好的，拆一块装回去即可。编号是 `smelter`、`steam_turbine`、`brick_boiler`、`fusion_ring`、`vault_tower`、`storage_array` 等，全表见 `client/play/tests/quest_signals/`。
- 上面两项的归属和机器产出相同，按最后放置或操作终端、控制器的人认。
- `gate:segment_hoisted`、`gate:segment_checked`、`gate:trial`、`gate:calibrated`、`gate:ignited`、`gate:voyage`：跃迁门每吊上一段、每验收过一段、每次试点火成功、十二扇区校准完、点亮、每趟远航回港各记一次。
- `works:order_done`：统筹台做完一张玩家下的总单记一次；自动补的备货和供料单不算。
- `works:bottleneck`：一张总单里最慢的半成品断货、统筹台开始替它备货时记一次，每张单至多一次。
- `supply:landed`：一颗物料胶囊送到拆包器记一次。
- `hot_line:shot`、`hot_line:thick`、`hot_line:long`：重核靶站打完一块靶、打完一块冷却足够的厚靶、打满 72 秒各记一次；`hot_line:split`、`hot_line:latched`、`hot_line:fixed`：分离、锁存放行、稳定化各做完一批记一次。
- `quantum:ratio`、`quantum:route`、`quantum:schedule`、`quantum:topic`：量子机算完一道配比、路线、排产或课题题各记一次；`quantum:special` 是其中专用求解柜算的，`quantum:whole` 是通用机一段算完的排产题，`quantum:calibrated` 是校准次数。以上几样归全服，在线的每支队伍各记一份。
- `dense:slow`、`dense:fast`：分级压机三级慢压、两级快压压好一个坯；其中用普通粉的另记 `dense:ordinary`，没退火的另记 `dense:unrelieved`；裂了记 `dense:cracked`。`dense:storage`、`dense:bearing`、`dense:thermal`：约束烧结炉烧出一枚储能向、承重向、导热向的核；没回压的另记 `dense:clean`，回压过的另记 `dense:repressed`；换一次取向记 `dense:realigned`。归全服，在线的每支队伍各记一份。
- `magic:rite_grow`、`magic:rite_calm`、`magic:rite_wet`、`magic:rite_refill`、`magic:rite_harvest`、`magic:rite_tempo`、`magic:rite_echo`：环境祭台成功施一次对应仪式记一次，记给按按钮的人的队伍。`rite_wet` 是引水仪式。
- `gear:install/<名>`：把部件装进重劈刀胚、鹤嘴锄胚或穿着的护甲胚记一次。名是类别 `mattock_blade`、`cleaver_blade`、`plate`、`lining`、`fastener`、`mod`，或部件物品名（如 `armor_mod_step`）。拿回早先装好的不算。
- `village:traded`：和村民成交一次记一次。只算某一张货单时用 `village:traded/<货单标识>`，标识见 `crates/mw-village/data/offers.json`。
- `village:settled`：请来一位村民入住记一次。
- `voyage:cargo_landed`：货运到家按份数记。发射台是全服共有的，到货时在线的每个队伍各记一份。
- `park:high_steam`、`park:steam`、`park:hot_water`、`park:gas`、`park:air`：园区管廊的出口站收到这类流体时记。气柜存过半记 `park:holder_half`，放空记 `park:vented`，改分配顺序记 `park:priority`，用能账折合满 64、512 块煤记 `park:coal_64`、`park:coal_512`。管廊归全服，在线的每支队伍各记一份。
- `voyage:ice_supplied`：返程空舱捎给前哨的冰按块数记，同样发给到货时在线的队伍。
- `contract:signed`、`contract:sample`、`contract:batch`、`contract:swap`、`contract:crates`：工程合同签下一张、一套样品过检、一批过检、换购一个分项、一套成套箱封好时记一次。区域项目每期记 `contract:phase:<合同编号>:<期数>`，整张办完记 `contract:done:<合同编号>`；全表见 `crates/mw-mod-contract/src/lib.rs` 的 `SIGNALS`。合同归全服，在线的每支队伍各记一份。
- `expedition:order_done`：放入材料后废城的一张工程单（复明或排水）交齐，记给放入最后一批的人的队伍。**只在废城这张固定地图里有**，普通世界触发不了，默认任务不能用，`quest_data` 会报错。
- `combat:elite_killed`：击败带词缀的精英怪（近战或弓弩）。
- `combat:hound_tamed`：把一只没驯过的工作犬驯熟。
- `vehicle:travel_land`、`vehicle:travel_water`、`vehicle:travel_air`：开着载具走过的格数，每 32 格记一次，记给驾驶员。踩着油门或升降、进了最近没到过的地方才算。
- `vehicle:hauled`：在地面站台装车、开出 128 格以外卸到另一个站台的件数。送到过某处的货再从那一带装走不算。
- `rail:hauled`：列车在相隔至少 128 格的两站之间卸下的货，件数，流体每 100 毫升算一件。只算一种时用 `rail:hauled/<物品键或流体键>`。
- `rail:trip/steam`、`rail:trip/diesel`、`rail:trip/electric`：这种机车拉的列车在远站卸空记一趟。铁路的几样归全服，在线的每支队伍各记一份。
- `rail:on_time`：设了发车间隔的线路，起点站相邻两次发车正好差一班。间隔不超过 120 秒另记 `rail:fast`，连续 5 班另记 `rail:streak`。
- `rail:full`、`rail:mixed`、`rail:heavy`：起点站满载、混编、8 节以上满载发车。`rail:meet`：列车在路上被别的车挡过之后继续开。`rail:busy`：发车时另有两列车在跑。`rail:express`：优先线路在别的车在跑时发车。以上都只记两站相隔至少 128 格的线路。`rail:split`：带两个以上目的地的起点站发出一班载货车。`rail:demand`：往设了缺货量的目的地发车。
- `haul:delivered/<transformer|section>`：大件运到就位座交货记一批；另按走法记 `haul:road` 或 `haul:water`、`haul:whole` 或 `haul:split`，两台抬吊记 `haul:tandem`。
- `farm:breed`、`farm:synth`：温室里杂交出、合成出一粒种子记一次。
- `farm:seed_bank`：把种子存进温室种子库记一次（按放入次数，不按粒数）。
- `farm:gh_module`：给温室装上一个模块记一次，拆了再装也算。
- `kitchen:ware/cookware_icebox`、`kitchen:ware/cookware_steamer`：把冰盒、蒸笼装进灶台记一次。炊具不是方块，不能用 place。
- `bee:specimen_take`、`bee:specimen_put`：从蜂箱或实验室取出、放入一只蜂记一次。
- `farm:shift_temp`、`farm:shift_humid`：温室调一档温度、湿度记一次。
- `farm:fertilize`、`farm:water`：在温室、农场管理器或苗圃的页面上施肥、浇水成功记一次。
- `husbandry:bred`：喂饲槽或手喂让一对牲畜配上记一次。
- `husbandry:collect`：从饲槽取走产物，或给牲畜挤奶、剪毛记一次。
- `logistics:cover`、`logistics:cover/<种类>`：新贴一个机器面件记一次，种类是 `push`、`meter`、`pump`、`signal`、`switch`、`readout`。

击败类条件（`kill`）近战和弓弩都算。

### 机器产出

工厂里的机器做完一批就按这批的产量累计，物品按件，流体按毫升。写法：

```json
{"type": "signal", "key": "made_fluid:sulfur_dioxide", "count": 16000}
{"type": "signal", "key": "made:steel_ingot", "count": 64}
{"type": "signal", "key": "made_fluid:methane/waste_water", "count": 4000}
```

- 只认某一种做法时，在产物后面加 `/<用料>`：`made:<产物>/<用料>`、`made_fluid:<产物>/<用料>`。用料写这条配方吃的任一样物品或流体，挑别的做法不用的那样。数量仍按产物算。`quest_data` 会核对确有一条机器配方同时含这两样。

- 只算解锁之后做出来的。手工、工作台合成和不接工厂的炉子不算（合成用 `craft`）。
- 记给最后放置或操作那台机器的人所在的队伍；没记到人时记给所在地块的队伍，再不然全服只有一队在线就记给它。
- 全队没有人在线时不记。机器很多时分批读，计数会晚几秒到。
