---
name: html-video
description: 文章 URL → 解说视频。抓正文与配图、逐段演讲稿、分句、克隆配音、裁剪静音、逐帧动效动画，产出带字幕的 final.mp4 与三种比例封面。两个人审断点与断点续跑。
disable-model-invocation: true
---

# html-video：文章 URL → 解说视频

一条流水线，两个人工断点，**只产出逐帧动效成片 `final.mp4`（已烧字幕）**。流程：`fetch` → `script` → `review-script` → `speech` → `review-speech` → `tts-text` → `tts` → `motion`（写出 `shots.json`、`motion.html`，渲染并烧字幕成 `final.mp4`，并生成三尺寸封面）。所有中间产物落盘，任何一步失败都能从断点续跑。工具用 `$HV`（`html-video-toolbox`）的 `state` / `check` / `tts` / `asr` / `motion` 子命令。

**定位：粗剪。** 分句按语义走，不为了短视频节奏硬切。唯一交付成片 `final.mp4` 交付时已带字幕。

**耗时预期**：VoxCPM2 在本机 CPU 上加载约 1.5–2 分钟，每句合成约 1–2 分钟。10 分钟成片按 1–2 小时估。先合成 1–2 句试听，再跑全量。回听校验（`asr`）另算：模型加载约 20 秒，每句再多几秒。

**人工审核点铁律**：每个审核点（`review-script`、`review-speech`）用户说"看过了/没问题"之后，**第一步必须用 `read` 重新完整读取被审文件**（`script.md` / `speech.txt`），以磁盘上的内容为准；不许用上下文里的旧副本，不许只凭"用户说没问题"就直接往下走。用户很可能直接改了文件——不重读 = 审核白做，下游全按旧内容生产。

**审核产物只读铁律**：用户审核过的文件（`script.md`、`speech.txt`）在审核点之后**一个字都不许改**——包括为了让 `$HV check` 变绿而重新断行、补标点、改标点、调语序。**审核完也无需再校验**：`check script` / `check speech` 只在 agent 写完时跑一次，人工改过的断句以人的判断为准，重跑只会报出无意义的告警。要改只能改用户没审的下游文件（`speech.tts.txt`、`shots.json`、`motion.html`）。

**`tts` / `asr` 一律丢后台跑**（`background_bash`），别占着前台等；启动后用 `read_process_output` 轮询进度，等日志出现完成标志或进程退出再看结果。

| 步骤 | 产物 | 谁做 |
|---|---|---|
| `fetch` | `url`、`article.md`、`title.md`、`images/` | agent |
| `script` | `script.md` | agent（每章节一段演讲稿） |
| `review-script` | 无（人工断点） | 人 |
| `speech` | `speech.txt` | agent（分句）+ `check speech` |
| `review-speech` | 无（人工断点） | 人 |
| `tts-text` | `speech.tts.txt` | agent（LLM 转口语稿 + 数字读法二次检查 + 多音字同音替换），替换表交人工核对后才 `state done` |
| `tts` | `voice/`、`subs/final.srt`、`voice/asr.json` | `tts`（合成 + 体检重做）+ `asr`（逐句回听校验） |
| `motion` | `shots.json`、`motion.html`、`final.ass`、`final.mp4`（**已烧字幕，唯一成片**）、`cover.html`、`cover-16x9.png`、`cover-4x3.png`、`cover-3x4.png` | agent 写画面 + `motion` 逐帧渲染 + 烧字幕 + 渲染封面 |


## 目录

```text
<slug>/
├── url                    # 一行原文 URL
├── article.md             # 原文正文，保留原文语言，无标题/导航/推荐阅读
├── title.md               # 文章标题（可译成中文）
├── images/                # 原文配图 img-01.jpg …（无图不建）
├── assets/                # 联网搜索下载的素材：logo、界面截图、产品图、照片等
├── script.md              # 每章节一段演讲稿（`## NN 标题`）
├── speech.txt             # 分句后的中文口播稿（纯文本），每章节一段，阿拉伯数字
├── speech.tts.txt         # 配音稿（纯文本），数字转中文读法，行与 speech.txt 一一对应
├── voice/
│   ├── raw/               # 模型原始输出 sent-0001.wav
│   ├── sent-0001.wav      # 裁剪静默后
│   ├── full.wav           # 拼接整轨
│   ├── baseline.json      # 体检锚：参考音频的音色/音高 + 本批语速中位数
│   ├── quality.json       # 逐句体检报告：响度 / 音高 / 音色相似度 / 偏差倍数
│   ├── ref.wav            # 参考音频标准化后（裁静音 + 响度对齐），克隆条件用它
│   ├── timeline.json      # 每句起止时间
│   ├── manifest.json      # 每条语音对应的原文 + 配音稿
│   ├── asr.json           # 逐句转录结果：原文 / 转录 / 相似度 / 是否通过
│   ├── asr-retry.json     # 待重新合成的句子，通过校验后自动移除
│   └── bad/               # 转录不一致的音频存档（排错用，不自动删）
├── subs/final.srt         # tts 产出的字幕
├── final.srt              # 烧字幕用的 SRT（来自 subs/final.srt）
├── final.ass              # 烧字幕用的带样式 ASS（白字黑描边）
├── motion.html            # 动效版画面（从 template/motion-paper.html 复制并替换数据）
├── shots.json             # 动态镜头表：{"shots":[{"from":1,"to":2},…]}，与 SCENES 一一对应
├── shots/                 # 仅在动效版确实要外部素材时才建（默认不建）
├── .motion/               # motion 的逐镜头中间产物 shot-01.mp4 …（可删，删了会重渲）
│   └── final-nosub.mp4    # 无字幕母版（重烧字幕的唯一来源，不要删）
├── cover.html             # 封面排版（从 template/cover-paper.html 复制并替换文案/素材）
├── cover-16x9.png         # 封面 16:9 · 1920×1080
├── cover-4x3.png          # 封面 4:3 · 1600×1200
├── cover-3x4.png          # 封面 3:4 · 1080×1440
├── final.mp4              # 唯一成片（**已烧字幕**，必做产物）
└── progress.json          # 断点状态
```


`$SKILL` = 本文件所在目录。`<slug>` 是文章目录路径，工具在任意目录都能执行；`mkdir` / `curl` 这类命令在文章目录里执行。

`$HV` 解析顺序（每次开工先用 `command -v html-video-toolbox` 确定一次）：系统 PATH 里的 `html-video-toolbox` → `$SKILL/tools/html-video-toolbox/target/release/html-video-toolbox` → 都没有才进依赖里的构建步骤。

## 依赖

```bash
python3 --version            # 不需要 python 脚本，仅用于临时处理
ffmpeg -version | head -1    # 需要 libx264 + aac
ffprobe -version | head -1
fc-match -f '%{family[0]}' 'sans-serif:lang=zh-cn'
ls ~/models/VoxCPM2/config.json
ls ~/models/Fun-ASR-Nano-2512/model.pt ~/models/Fun-ASR-Nano-2512/Qwen3-0.6B/tokenizer.json
ls $SKILL/assets/cloned-voice.wav
ls $HV
```

- 工具不在 "$HV" 解析顺序的任何位置时才构建（首次约 10 分钟，含 burn/wgpu 与 candle）：

  ```bash
  cd $SKILL/tools/html-video-toolbox && cargo build --release
  ```

- 截图后端是 headless Chromium，用 `CHROME_PATH` 或 `--chrome-path` 指定；找不到会直接报错，**不要再退回 firefox / playwright 截图**。没有浏览器就先装，或者让用户提供路径。
  **`command -v chromium` 有输出不代表工具找得到**：nix profile 之类的自建路径下，工具按固定名字找不到，要显式 `export CHROME_PATH=$(command -v chromium)` 再跑 `motion`。
- 字体：`$SKILL/assets/fonts/` 内置 Noto Serif CJK SC / Noto Sans CJK SC / Noto Sans Mono CJK SC，复制到 `<slug>/fonts/` 供 `motion.html` 与烧字幕（`fontsdir=fonts`）使用；缺失时回落系统字体，不阻断画面但会影响版式。
- 音色：`$SKILL/assets/cloned-voice.wav` 必须存在，**缺失就停**，提示用户补充后继续。
  `assets/cloned-voice.txt` 是它的转录，`tts --voice-text` 会把它和参考音频一起当条件用（每一句都带）；不给就只剩纯音色克隆。
  换音色直接换这个文件（或 `--voice` 指到别处），静音裁剪与响度对齐由 `tts` 每次开跑自动做。
- TTS 模型：默认 `~/models/VoxCPM2`，可用 `--model-dir` 或 `VOXCPM_MODEL_DIR` 覆盖。
- 回听模型（Fun-ASR-Nano，candle）：默认 `~/models/Fun-ASR-Nano-2512`，可用 `--model-dir` 或 `FUNASR_MODEL_DIR` 覆盖。`$HV` 内置该模型代码（`lib/fun-ast-nano`），缺失权重就直接报错，**不要拿别的 ASR 顶替**。
- 路径优先级统一为：命令行参数 > 环境变量 > 默认。

## 断点协议

**每次开工先跑：**

```bash
$HV state status <slug>
```

输出里的 `next` 就是当前该做的步骤，`paused` 非空表示在等人。完成一步立刻：

```bash
$HV state done <slug> <step>
```

- 只允许按顺序完成；前置未完成会拒绝。
- 产物被删掉时状态自动退回 `pending`。
- 回退：`$HV state reset <slug> [step]`，从该步起全部置为未完成（不删产物）。
- `review-script` / `review-speech` 只能人工确认后手动 `done`；`review-speech` 未 `done` 时 `tts` 拒绝运行。
- 自检工具本身：`$HV selftest`（不需要模型与浏览器）。

## 0 · fetch

```bash
mkdir -p <slug>
```

1. 用 `fetch_content` 抓 URL，得到 markdown。
   **站点靠 JS 渲染时抓不到正文**（`fetch_content` 返回空、`curl` 下来的 HTML 只有一个空容器 + noscript 提示）。改用 headless 浏览器 dump DOM 再抽文本：

   ```bash
   chromium --headless --no-sandbox --disable-gpu --virtual-time-budget=15000 \
     --user-agent='Mozilla/5.0' --dump-dom '<URL>' > dom.html
   ```

   按 `<p>/<h2>/<pre>` 抽成 markdown 之后，侧栏、目录、订阅框、书 promo 都会混进来，抽完逐段删干净。
2. `article.md` 逐字保留原文正文（**不翻译**）：删掉大标题、导航、作者卡片、推荐阅读、版权声明、评论区；保留段落顺序与空行分段。
3. `title.md` 写一行标题，除了特定名词，必须译成中文；`url` 写一行 URL。
4. 正文里的图片按出现顺序下载到 `images/`：

```bash
mkdir -p images
curl -L --fail -A 'Mozilla/5.0' -o images/img-01.jpg '<图片 URL>'
```

如果直连现在失败，可以尝试使用 `Socks5` 代理重新下载一次，代理地址：`127.0.0.1:1084`
403/404 的图跳过，不要为了一张图卡住；`article.md` 里不要留图片语法。

5. `$HV state done <slug> fetch`

## 1 · 章节划分

章节划分只体现在 `script.md` 的 `## NN 标题`；画面结构在 §9 直接用 `motion.html` + `shots.json` 实现。

## 2 · script

按文章章节/叙事段写 `script.md`：一个章节一段演讲稿，段前用 `## NN 标题` 标记。

- `##` 标题按叙事顺序连续；每个 `##` 下至少一段正文
- 每页一段口播稿，可以多句；不写分点、不写舞台提示；**不要使用破折号**
- 内容来自 `article.md`：原文是外文就用中文写，数字保留阿拉伯形式
- **外文原文不是一句对一句翻的。** 先读懂整段在讲什么，合上原文用中文讲一遍，再落笔。原文的从句结构、`之所以…是因为…`、`不只是…更是…` 这类框架拆开重排，句子可以合并、拆开、换顺序，只要事实和数字不丢。跟着原文的句子走，写出来的就是硬翻译
- **通篇必须是流畅的中文，不是直白翻译。** 这一段先拿中文的语序写，不要先在心里排一句英文再逐词换成汉字。判据只有一条：这句话中国人平时会不会说。不会就重写整句，不要在原句上修词（`加完之后，整个库慢了 4.4 倍` 是中文，`这使得整个库的性能出现了 4.4 倍的下降` 是翻译）。术语、人名、代码符号按原文留着，包着它们的那层话必须是中文的
- **写稿时尽量避免多音字，但不是消除多音字**：`重新` / `行业` / `一行` / `还是` / `了解` / `长大` 这类词，有别的说法就选那种写法；本来就得这么写的（人名、术语、原文结论）就留着，别为了读音干净把句子写别扭。这一步换词代价为零；下沉到 §6 再拿同音字硬凑，听到的是一句别扭的中文
- 不要跨页讲同一件事；一页只承担一个信息
- **一段是给人听的叙述，不是要点堆叠**：一句一个判断、五句排成排的写法（`该重新设计的不是模型，是规则。用扩散衡量成功。先问客户……`）念出来像提纲，要改成有主语、有承接的连续句。原文里的抽象名词（变现、撮合、协调、自利者、侧车、圈地）先想清楚它在这句里到底指什么，再用白话写；照英文直译过来、中国人不会这么说的词组（`以别的方式变现` / `没有出现任何价格` / `完成四万次撮合` / `挂在引擎旁边的侧车`）一律重写
- **说人话的四条硬指标。** 这一条比上面所有规则都容易违反：`check script` 全绿、页数全对，稿子照样会被一句「不说人话」整篇打回重写。
  - 抽象名词不许当句子的梁：`验证成了瓶颈` / `正确本身是个移动靶` / `真正的闸门变成…` 都要落到谁在做什么（`真正的门槛变成你能多快验证结果`）。原文里的抽象名词（正确性、符印、信号、闸门）只在一句里出现一次，其余地方换成动作。
  - 一句一个主语、一个动作。两个「因为」串成一条长链就断成两句：`因为模型每吐出一个 token，数据都要在两边来回跑三趟，省下来的又赔在边界上。`
  - 不用英文直译的比喻和黑话：`这类问题有个共同的形状` / `最外面一层不是代码，是散文` / `造一个足够可信的裁判` 这类，要么换成具体动作，要么整句重写。原文的引语、术语、「正确」两个字可以留，但复述它时用日常动词：`把话说死` / `压不住` / `一下就把整张报表淹了`，都好过 `settle the question`、`weight bugs differently` 的字面搬运。
  - 念一遍：像不像在给同事讲这件事。像在读要点提纲就是没写完。
- **第一稿最常被打回的不是错译，是播音腔。** 下面这类句式一眼就能看出是「写稿」而不是「讲话」，逐段 grep 一遍，命中就改：

  | 别写 | 改成 |
  |---|---|
  | 先说总的 / 先看数字 / 转到 Rapier / 另一边是 | 直接说事：`Nexus 是个物理引擎，算碰撞、算关节` |
  | 这一季度 X 都在动 / 这一季的重点是 Y | 主语先出场：`Dimforge 每季度都会写一份技术报告` |
  | 四处改动，没有一处是换算法（先给结论再摆清单） | 先抛真问题：`快在哪儿？他没有换算法，改的全是数据怎么喂给显卡` |
  | 它是……；二是……；三是…… | 一串并列靠承接词串起来：`还有一处没做：` / `至于……，排在年底` |
  | 效果是单线程快一倍 | 把动作和结果放进同一句：`同一座金字塔里面也能拆开同时算` |
  | 目的很直接 / 值得一提的是 / 有个细节挺有意思 | 删掉这些垫话，直接从事实下手 |

- **抽象句式换成能想象出画面的句子。** `物理引擎天然混乱` 是判词，`一步算错，下一步就飞到十万八千里` 才是讲解；`粒子受力在网格上算完再插回粒子` 要补出谁在动：`先把质量和速度摊到一张看不见的网格上`。
- **一页一段的结尾不要喊口号**（`这就是……的力量`）。收在事实或下一步上。
- 纯封面页也要写一句开场白，不要留空

示例（直接写正文，不要包代码块）：

    ## 01 权重空间编程的星火
    前沿大模型正在获得一种新能力：不训练，直接读写神经网络的权重。

    ## 02 大模型直接读写权重
    研究者只看原始权重，就能说出一个网络被训练来做什么。

校验：自查 `script.md` 每个 `##` 标题下都有正文、没有空段。

**写完必须逐段重读一遍做通顺检查（不能省）**，工具/人工检查只查段落与空段，查不出语病：

1. 断句与搭配：`收敛进最优`、`避免 A 和 B` 这种一半对一半错的搭配；动宾、主谓是否对得上。
2. 主语与句式：被动句里插主动动词、缓兵句里换主语（`它连训练循环都不被允许写`）。
3. 口头不顺的短语：`四猜四中`、`零数据地`、`被…来…` 这类写得出、念不出的。
4. 标点逻辑：冒号后面该是解释而不是对比一前一后两个动作；逗号后面不能是悬空同位语。
5. 指标引用是否指得清：`第 10 层第 2 号注意力头` 而不是 `十号第二头`。
6. 这一段念出来像不像人在说话：抽象名词（变现、撮合、协调、自利者、侧车）和英文直译词组（`以别的方式变现`、`没有出现任何价格`、`完成四万次撮合`）逐处换成白话；一句一个判断的短句堆叠要合并成有承接的段落。拿不准就大声念一遍，念着别扭的地方就是要改的地方。

逐段列出问题 → 改 → 重查每个 `##` 都有正文、没有空段。通顺检查之后必须再通读一遍全文找翻译腔：这一步和上面六条查的不是同一件事，任何工具校验一条都拦不住，用户只会给你四个字「不说人话」。翻译腔有个能数出来的判据：某一段的中文句子数跟原文那段几乎一样多，基本就是一句对一句搬的，那一段整段重写。改完脚本要连带重做下游：`speech.txt` 重新分句 → `check speech` → `speech.tts.txt` → `check tts-text`。

`$HV state done <slug> script`

## 3 · review-script（人工断点）

**停在这里，不要继续分句。** 把 `script.md` 交给用户审查：

- 每章节是否对应文章的正确段落
- 有没有漏段、重复、跨章节
- 事实、数字、语气是否要改

**用户确认后，第一步：用 `read` 重新读取整个 `script.md`**（不要用上下文里的旧版本，也不要只看用户贴的片段）。读到的内容与上下文不一致时，以文件为准，**不要对已审文件重跑校验**，直接同步下游（`speech.txt` → `speech.tts.txt` → `check tts-text`）。

确认与磁盘内容一致后，再：

```bash
$HV state done <slug> review-script
```

## 4 · speech

把 `script.md` 逐页分句，写 `speech.txt`：

- 每页一段，段间空行；段落数必须等于 `script.md` 的页数
- 一行一句，**分两级切**：
  1. 先在句末标点断（`。`、`！`、`？`、`……`），得到完整的一句话；行内不许再出现句末标点
  2. 这一句超过 **20 个字符**时，才在这句里面找次级断点（`，`、`；`、`：`、破折号 `—`；顿号 `、` 不算，它只分隔词组）切一次；优先选靠中间的断点，切开后两边都至少 6 字符
  3. 超过 20 字符但找不到合适的次级断点，就整句留着，不要为了凑长度硬切、也不要切出「但是，」这种碎片
- **切分要递归，别只切一刀。** 一句 55 字切一次会留下 27–47 字的超长句，`check speech` 照样报 `split_at_clause_break`；只要切出来的一段还超过 20 字且中间有合法断点，就接着切，直到每行 ≤20 字（实测 100 句靠这一步才把 `longest` 收到 27 字）。工具算长度时把标点算进去，所以 `它提醒我们，` 这种左 6 字整句刚好卡在阈值上合法
- **用脚本分句时按 `## ` 标题切段，不要按空行切。** `script.md` 的结构是 `## 标题` + 空行 + 正文，按空行 `split` 会把标题和正文分成两个块，正文被当成标题吃掉，产出一份全空行的 `speech.txt` 而且不报错
- 每行以标点结尾；只增断行、不改字，拼接后与 `script.md` 对应段逐字一致
- 不让分句跨页；数字保持阿拉伯形式；句末标点保留
- 不要产生只含标点的句子

**代码符号写真身，不写读法。** `speech.txt` 是字幕的唯一来源，屏幕上要看到 `foo.rs`、`mem::transmute`、`&str`，就在这里原样写；「点 rs」「下划线」这类念法是给模型的，只能出现在 `speech.tts.txt`（§6）。**「冒号冒号」连 `speech.tts.txt` 都不许写**：双冒号直接不读，写成空格分隔（`mem::transmute` → `mem transmute`）。写反了不会报错，成片里的字幕就会是「写成 mem 点 rs transmute」。

写完自查一遍：全文 grep `冒号|点 [A-Za-z]|下划线|星号|斜杠|空行`，命中的逐条判断是正常中文（`双冒号`、`点号`这类真在讲标点的句子）还是 TTS 读法误入，后者必须改回符号。

校验：

```bash
$HV check speech <slug>
```

`ok: true` 才算过。`mode` 为 `same-language` 时 `error` 表示拼不回原文；`mode` 为 `translated` 时只检查中文；`sentence split does not follow the two-level rule` 表示分句层次不对（`split_at_sentence_end` = 该在句末标点拆、`split_at_clause_break` = 超长该在逗号类断点二次拆）。`longest` 只是参考，不阻断。

**完成即停，不要继续 `tts-text`。** 下一步是人工审查。

`$HV state done <slug> speech`

## 5 · review-speech（人工断点）

**停在这里，不要继续配音。** 把 `speech.txt` 交给用户审查：

- 分句是否自然、有没有断在奇怪的位置
- 译文是否准确、有没有漏译或错译
- 数字是否保留阿拉伯数字、章节分段是否合理

**用户确认后，第一步：用 `read` 重新读取整个 `speech.txt`**（不要用上下文里的旧版本）。内容有变就以文件为准：**重做 `speech.tts.txt`**（它逐行对应 `speech.txt`，行数和行序都会变），再 `$HV check tts-text`。**不要再跑 `$HV check speech`**：审核版已定，工具的两级切分规则只是建议，重跑只会报出人工判断过的“错误”。

确认与磁盘内容一致后，再：

```bash
$HV state done <slug> review-speech
```

用户要求改，就改 `script.md` / `speech.txt`，同步 `speech.tts.txt`，不要跳过任何一个 review。改动后同样不对被审文件重跑校验。

## 6 · tts-text

把 `speech.txt` 逐行转成口语稿 `speech.tts.txt`：

- 行数、顺序、段落空行与 `speech.txt` **完全一致**
- `##` 标题行不进语音、不进字幕（工具按行数对齐时自动跳过），保留原样即可，不需数字转换
- 每行去掉行尾句读标点（`。，；：、！？`），TTS 读起来自然；顿号在行中间照常保留。**行尾是 `)` 时不要移除，右括号是有效字符**（例如 `foo(bar)` 这类行尾代码标识符的右括号必须保留，只删句读标点）
- 阿拉伯数字、年份、小数、百分比、金额、单位、版本号改成中文读法
- 不改语义、不增删内容；拿不准的按最自然的读法写

**符号的念法只写在这一步的文件里。** `foo.rs` → `foo 点 rs`、`mem::transmute` → `mem transmute`（**双冒号 `::` 直接略掉，不要读「冒号冒号」**）、`&str` → `引用 str`、`imports_granularity` → `imports granularity`，全部只改 `speech.tts.txt`。`speech.txt` 保持符号原样（它是字幕源），**一个字符都不动**——把读法写回 `speech.txt` 就是成片字幕里出现「写成 mem 点 rs transmute」的直接原因。

**先定读法，再动笔。** 同一个数字有两种读法，先看它在句子里指什么：

| 数字是 | 读法 | 例子 |
|---|---|---|
| 数量 / 金额 / 时长 / 比例 | **按数值**：二十、一百零五、三千五百万 | `20 人` → `二十人`；`105 次` → `一百零五次`；`3000 万` → `三千万` |
| 年份 / 编号 / 门牌 / 页码 / 型号 | **逐位**：二零二四、一九九零、一零五、GPT 四 | `2024 年` → `二零二四年`；`1990 年代` → `一九九零年代`；`GPT-4` → `GPT 四` |
| 小数 | 点前按数值、点后逐位 | `3.14` → `三点一四`；`10.5 亿` → `十点五亿` |
| 百分比 / 分数 | `%` → 百分之 + 数值；`a/b` → b 分之 a | `12.5%` → `百分之十二点五`；`1/3` → `三分之一` |
| 序数 | 第 + 读法（用二，不用两） | `第 2 章` → `第二章`；`第 20 条` → `第二十条` |
| 量词前的 2 | 用「两」 | `2 个人` → `两个人`；`2 年` → `两年` |

最典型的两个错：`20` 写成 `二零`（该是 `二十`）、`105` 写成 `一百五` 或 `一零五`（该是 `一百零五`）；另外别丢单位：`3000 万` 是 `三千万`，`3 km` 是 `三公里`。

**英文单词与标识符按形状分三类写，不要一律照抄：**

| 形态 | 写法 | 例子 |
|---|---|---|
| 全大写但小写后是个正常词 | **转小写**，按普通单词读 | `NEXT` → `next`；`ONCE` → `once`；`RUST` → `rust`；`ALL` → `all` |
| 缩写，但字母能拼成一个词 | **照原样保留**，整体当一个词读，不要拆成单个字母 | `JSON` → `JSON`；`APP` → `APP`；`RAM` → `RAM` |
| 专有名称 / 缩写，只能逐字母念 | **逐字母写开，字母间空格分隔**，不合并成词、不自然拼读 | `API` → `A P I`；`GPU` → `G P U`；`HTTP` → `H T T P`；`SDK` → `S D K`；`LLM` → `L L M`；`XML` → `X M L` |
| 函数名 / 变量名 / 驼峰名（带缩写） | **先还原缩写原词，再按单词、驼峰、连字符拆开** | `getCfg` → `get config`；`parseReqBody` → `parse request body`；`initDB` → `initialize D B`；`useMemo` → `use memo`；`srcDir` → `source directory`；`VoidZero` → `void zero`；`napi-rs` → `N API RS` |

- 缩写还原靠猜：`cfg` config、`req` request、`res` response、`ctx` context、`fn` function、`impl` implementation、`msg` message、`err` error、`arg` argument、`idx` index、`len` length、`init` initialize、`tmp` temporary、`str` string、`num` number、`env` environment、`dir` directory、`pkg` package、`repo` repository、`lib` library、`deps` dependencies、`auth` authentication。猜不准就按音节拆开写（`nginx` → `engine x`)，不要留一坨驼峰让 TTS 自己拼。
- 带符号的语言名按中文习惯写：`C++` → `C加加`、`C#` → `C sharp`；不要写 `C plus plus`，TTS 念得很怪。
- 专有名同样先拆再考虑音译：`VoidZero` → `void zero`、`napi-rs` → `N API RS`、`oxc` → `O X C`、`ts.Transformer` → `T S transformer`。拆完还读不准，才按 §7 换成中文音译。

**写完必须做一次二次检查（这一条不能省）：** 把 `speech.txt` 和 `speech.tts.txt` 并排逐行读，**只看带数字和英文的行**：数字每处过三问——① 它在这里是数量、序数还是编号/年份，读法选对了吗？② 位数丢了吗（有零位没读「零」）？③ 量词、单位、万/亿还挂着吗？英文每处过一句——大写转小写了吗、缩写展开成原词了吗、只能逐字母的有没有写开（`JSON` / `APP` / `RAM` 这类能拼成词的缩写不拆）？

- 把改过的数字逐条列出来（原文 → 读法 → 类型），有疑点的句子单独重写这一行，**不要整篇重写**（会破坏与 `speech.txt` 的行对齐）。
- 只做了阿拉伯数字清理、没做英文标识符整理或二次检查，视为这一步没做完。工具只查得出「还有阿拉伯数字」，查不出「二零」写错，也查不出 `api` 被拼成词。

**多音字必须单独过一遍（这一条同样不能省，而且只有你能做）。** 工具查不出多音字，`check tts-text` 也查不出：它只看阿拉伯数字和段落对齐。`speech.tts.txt` 是配音稿不是字幕，字幕用 `speech.txt`，所以这里只改字形，字幕不会跟着错。逐行读一遍全文，专挑「含多音字、且另一种读音在这句里也说得通」的词。

**只用同音字替换，不许换词改意思。** `speech.tts.txt` 与 `speech.txt` 逐行对齐，换词等于让配音说出一句字幕里没有的话；同音字只动形旁，听到的还是原来那个音。

**先定正确读音，再挑同音字。** 顺序反了就会把对的改错：

> **反例**：`发行版` 读 fā **xíng** bǎn，本来就对，不需要动；写成 `发航版`（háng）反而读错了。同类的坑：`银行` 读 háng、`行走` 读 xíng、`重新` 读 chóng、`重量` 读 zhòng。先查这个词在这句里读哪个音，再选同音字；拿不准就当它没风险，不要动。

| 写词 | 正确读音 | 易被读成 | 同音字替换 |
|---|---|---|---|
| `重新` / `重复` / `重做` | chóng | zhòng | `虫新` / `虫复` / `虫做` |
| `去重` | chóng | zhòng | `去虫` |
| `行业` / `银行` / `一行代码` / `多行` | háng | xíng | `航业` / `银航` / `一航代码` / `多航` |
| `数一下` / `数数` | shǔ | shù | `属一下` / `属属` |
| `钉住` / `钉到` | dìng | dīng | `定住` / `定到` |
| `长大` / `增长` | zhǎng | cháng | `掌大` / `增掌` |
| `回调` | diào | tiáo | `回吊`（实测：换完 ASR 转写回「回调」，相似度 0.91–0.95） |
| `调用` / `调另一个查询` | diào | tiáo | `吊用` / `吊另一个查询` |
| `调保留时间`（调＝调整） | tiáo | diào | `条保留时间` |
| `重写` / `重回` | chóng | zhòng | 表里没有稳妥替身：写稿阶段就改说「换语言」「改写」，别留到这一步 |
| `了解` / `了结` | liǎo | le | 没有合适的同音字：回改 `speech.txt` 前先问用户 |

`还`（hái / huán）不在表里：TTS 读它很稳，不要替换，也别写成 `孩`。

- 一次只改多音字那几个字，**不要整篇重写**（会破坏与 `speech.txt` 的行对齐）；行数、顺序、空行一律不动。
- 自查要**逐行通读**找歧义点，不是拿上面的表去搜关键词：表里没有的词一样会读错。改完对着改后那句念一遍，问自己「还是原来那个音、原来那个意思吗」。

校验：

```bash
$HV check tts-text <slug>
```

`digits_left` 必须为空，`paragraph_mismatch` 必须为空；改过数字后重跑一次。

**替换表必须交人工审核（这一环不能省）。** `speech.tts.txt` 写完后，把这一轮每一处替换列成表发给用户，用户确认了才能 `$HV state done <slug> tts-text`：

| 原文 | 正确读音 | 替换为 | 同音同调 | 第几句 |
|---|---|---|---|---|
| 一行没写 | yī háng | 一航没写 | ✓ háng | 4 |
| 都钉到 | dōu dìng dào | 都定到 | ✓ dìng | 62 |

- 这一轮没有替换就直说「没有多音字替换」，不要编一张空表。
- 用户指出某行替换错了（比如把该读 xíng 的改成了 háng）：改回原文、只重列那一行，行数不变，再 `state done`。
- 用户没确认之前不许 `state done tts-text`，`tts` 也就不会启动。

`$HV state done <slug> tts-text`

## 7 · tts

```bash
$HV tts <slug> --gpu --voice $SKILL/assets/cloned-voice.wav --voice-text $SKILL/assets/cloned-voice.txt
```

**必须先用 `--gpu` 跑；日志出现 wgpu 初始化/加载失败或进程报错退出时，才去掉 `--gpu` 回退 CPU 重跑同一条命令**（不加 `--gpu` 即默认 CPU `flex` 后端）。成功标志是日志出现 `loading model ... on wgpu/gpu`，随后逐句 `[N/M]`；回退 CPU 时对应 `on flex/cpu`。

命令耗时以十分钟计，**丢后台跑**，不要前台阻塞。

`tts` 直接按 `speech.txt` 的段落与句边界生成 `voice/timeline.json` 和 `subs/final.srt`。

可选：`--model-dir <dir>`、`--force`（全量重合成）、`--only 1,3,5`（只处理这几句）、`--retry`（只重合成 `voice/asr-retry.json` 里的句子）、`--cfg` / `--steps` / `--max-len`（生成参数）、`--rate-tolerance`（语速离群阈值，默认 0.25）、`--pitch-tolerance`（音高偏离参考音频的阈值，默认 0.15）、`--min-timbre`（音色相似度下限，默认 0 表示按参考音频自标定）。工具一次加载模型，逐句独立合成：每句都把 `voice/ref.wav` 当音色前缀、同一段音频配上 `--voice-text` 的转录当续写前缀（`Combined` 模式，模型因此知道这段音频说了什么）；没给 `--voice-text` 就退回纯 `Reference` 克隆。随后裁剪每句首尾静音（阈值 -50dB；句首留 ≤50ms、句尾留 0.2s——模型收尾的 -45dB 残响不能被当成静音删掉，否则句尾会硬切），按句间 250ms、段间 400ms、页间 800ms（给翻页音效留静默）拼接，音轨首尾各留静默（`--lead-in-ms` 默认 400、`--tail-ms` 默认 600，成片开场与结尾都先静一拍），写出 `voice/full.wav`、`voice/timeline.json`、`voice/manifest.json`、`subs/final.srt`。

**每句合成后会做三件事，顺序不能反：**

1. **参考音频标准化**（每次开跑做一次）：`--voice` 指向的克隆音频裁静音 + 响度对齐后写成 `voice/ref.wav`，模型克隆条件用 `ref.wav` 而不是原始文件——原始文件里的静音结构和电平会进条件里，音色漂移跟着变大。**每次开跑都重做**，换音色时不用记得先手工处理一遍，任意格式/采样率/位深的输入都行（ffmpeg 解码）。
2. **响度归一**：每句拉到 -20dB（有声帧均方电平），增益钳在 ±9dB、峰值压到 -1dBFS 以下。**音量问题不靠重合成解决**，但需要补超过 9dB 的句子说明这个 take 本身就是坏的（闷、破、几乎没声），会转给第 3 步重做。
3. **逐句体检 + 离群重做**：拿 `voice/baseline.json` 的锚（参考音频的音色指纹与音高、本批语速中位数）比四个指标——音色余弦相似度、基频中位数、有声时长/语速单位、响度——偏差超过阈值就换一个 take 重做（重跑同一句时上下文与采样不同，结果自然不同），最多 2 次，只留偏差最小的一次。结果写 `voice/quality.json`。

- **语速用有声时长算**（跳过句内停顿），不是文件总长：逗号停顿多的句子不会被误判成"读慢了"。少于 10 个语速单位的句子不参与语速统计和判定。
- **锚是自标定的**：把参考音频切段，量"短段 vs 整段"的音色相似度分布，取 20 分位当下限（钳在 0.80–0.95）。换音色、换参考音频都不用调参。
- **重做不重启模型**：离群句只重合成自己，每次都用同一份参考音频 + 转录当条件（与首轮同条件），不动其它句子。
- **过半句子被判离群会直接停下**，不再全量重做：那说明锚不对（音色下限太高、语速基准异常或参考音频不合格）。先看 `voice/quality.json` 的 `timbre_sim` 列调 `--min-timbre`，或换参考音频。
- 音色漂移、语速、音量的**判定与重做都在 `tts` 里完成**，不需要人耳先听一遍再返工。

**语速单位：一个汉字 = 一个英文单词 = 1**（`O X C` 算 3，`napi-rs` 算 2）。不要按字符数算：`VoidZero` 逐字符是 8 个字，一句里带几个英文标识符就会被判成语速异常，白白重合成半天。

- 音色缺失会直接报错停下，补好 `assets/cloned-voice.wav` 后重跑同一条命令（或设 `VOICE_CLONE_WAV`）。
- 断点粒度是句子：`speech.tts.txt` 某行不变就跳过该句；只改了几句就只重合成那几句。
- `manifest.json` 记录了每条语音对应的原文与配音稿，可逐条核对。

**合成完必须逐句回听校验，不能直接进 `motion`：**

```bash
$HV asr <slug>
```

工具用 Fun-ASR-Nano 逐句转录 `voice/sent-NNNN.wav`，和 `speech.tts.txt` 对应行比对（去掉标点、阿拉伯数字按位转中文读法后算相似度），写出 `voice/asr.json`。

- `--only 3,7`（逗号分隔句号）只转录这几句，不重跑全量；结果合并进 `voice/asr.json`，其余句子保留上次记录。**重查问题音频一律带 `--only`**，模型加载 20 秒一次，别为两句把整片重新转录一遍。
- 全部相似度 ≥ `--min-similarity`（默认 0.85）才 `ok: true`。
- 不一致的句子记进 `voice/asr-retry.json`，并把当前音频拷到 `voice/bad/sent-NNNN-<第几次>.wav` 存档排错，**这两样都不删**。
- 有 `mismatched` 时命令以非零退出，接着重合成，再回听，直到全部通过：

```bash
$HV tts <slug> --retry --voice $SKILL/assets/cloned-voice.wav --voice-text $SKILL/assets/cloned-voice.txt
$HV asr <slug> --only <刚重合成的句号>
```

- 退出码看的是 `voice/asr-retry.json` 整体：`--only` 没覆盖到的旧问题句仍留在里面，照样非零退出，不会被悄悄放过。
- `--retry` 只重合成 `voice/asr-retry.json` 里的句子（自动 force）；重合成后再跑 `asr`，能对上就自动从文件里移除，`entries` 清空才算过。
- 首次全量 `asr` 之后，回环只跑单句 `--only`；只有 `speech.tts.txt` 大面积重写、或 `asr.json` 缺失时才重跑全量。

**先分类，再决定要不要重合成。** 相似度不达标不等于读错了。读 `voice/asr.json` 的 `asr_text` 和原句对比：

| 现象 | 结论 | 处理 |
|---|---|---|
| 中文部分逐字对得上，只有英文标识符/单词对不上 | **ASR 英文转写缺陷，不是 TTS 读错** | 不重合成。`$HV asr <slug> --accept <句号>` 把它从 `asr-retry.json` 里划掉 |
| 中文被听成同音字（`宏展开`→`红盏开`、`沦陷`→`轮限`、`锁到`→`索道`、`载荷`→`在荷`） | 同样是 ASR 挑字，拼音对上了就是读对了 | 一样 `--accept`，不要为了这几个字改发音或换词 |
| 中文也听错、漏字、串行 | TTS 真的读糊了 | 改 `speech.tts.txt` 那一行的读法，再 `--retry` + `--only` 重查 |

```bash
$HV asr <slug> --accept 11,22     # 只接受这几句，其余仍按相似度判定
```

- **不要为了英文标识符改中文音译**（`napi-rs` → `纳皮尔斯`、`WASM` → `瓦森姆` 这类）。实测效果更差：TTS 念中文、字幕却仍是原文，且 ASR 的英文转写本来就不准，改了也过不了。
- `--accept` 只是把该句从待重做队列里移除，`voice/asr.json` 仍保留它的 `asr_text` 和 `similarity`，`accepted` 字段记下被接受的句号，事后能查。
- 中文确实读糊的：改那一行读法 → `check tts-text` → `$HV tts <slug> --retry` → `$HV asr <slug> --only <该句号>`。只改单行，不要整篇重写（会破坏与 `speech.txt` 的行对齐）。
- 反复仍不过才用 `--min-similarity` 放宽；不要直接 `state done tts` 蒙过去。
- 只有 `asr` 全绿（或剩下的句子全部 `--accept` 过、或人工逐条听过 `voice/bad/`）才能继续。

**合成完还要体检一遍，确认音色/音高/语速没有离群：**

```bash
$HV tts-audit <slug> --voice $SKILL/assets/cloned-voice.wav
```

只读体检，不改音频：逐句算响度、基频中位数、音色相似度、有声语速，和 `voice/baseline.json` 的锚比，写 `voice/quality.json`（每句 `timbre_sim` / `f0_hz` / `loudness_db` / `score` / `worst`）。有离群句就以非零退出并列出句号。

- `tts` 自己已经会重做离群句，`tts-audit` 是**最后一道确认**（尤其 `--only` / `--retry` 单句跑完之后）。
- 离群句用 `$HV tts <slug> --only <句号> --force` 重做，再 `tts-audit` 复查。
- `--pitch-tolerance`（默认 0.15）、`--rate-tolerance`（默认 0.25）放宽判定；`--min-timbre` 直接指定音色相似度下限。
- **整批都离群先别重做**：看 `quality.json` 里 `timbre_sim` 的分布，合成音频相对参考音频本来就比"参考 vs 参考"低一截，下限标太严会全军覆没——这时按实际分布调 `--min-timbre`，而不是挨句返工。
- **语速离群大多是短句的度量噪声**：`一个汉字 = 一个英文单词 = 1` 把 `cargo` / `docs` / `cpus` 都算成 1 个单位，而英文词的实际发音时长约是一个汉字的两倍，于是 4–11 个单位的短句必然被判慢。逐句算 `实际时长 / (单位数 × 全批中位数)`，落在 1.2–2.0 之间就是正常的，确认没有哪句真的拖长或赶急，再调 `--rate-tolerance`。
- 每句累计 5 个 take 还没收敛（日志 `still N.NNx the tolerance, kept the closest take`）就是模型漂移的上限了，继续重做只是浪费时间。
- 听感上确实没问题、但分数不过的句子，按 `--min-timbre` 调低阈值并记在报告里；**不要直接跳过 `tts-audit`**。

`$HV state done <slug> tts`

## 8 · 字幕（烧进唯一成片 final.mp4）

`final.srt` / `final.ass` 只用于给 `final.mp4` 烧字幕。先确保有 `final.srt`（`tts` 产出 `subs/final.srt`，拷成 `final.srt`），再生成 `final.ass`（样式固定：白字 `&H00FFFFFF`、3px 黑描边 `&H00000000`、`BorderStyle: 1`、`Alignment: 2`、左右边距 `16`、`MarginV 30`、`Fontsize 80`；折行交给 libass `WrapStyle: 0`）：

```bash
cd <slug> && cp subs/final.srt final.srt 2>/dev/null || true
cd <slug> && python3 - <<'EOF'
import re

FONT_SIZE = 80      # 字号，固定值，不得修改
MARGIN_V = 30       # 距底部，固定值，不得修改

src = open('final.srt', encoding='utf-8').read()

def conv(t):
    h, m, s, ms = re.match(r'(\d+):(\d+):(\d+),(\d+)', t).groups()
    return f"{int(h)}:{int(m):02d}:{int(s):02d}.{int(ms) // 10:02d}"

ev = []
for blk in re.split(r'\n\s*\n', src.strip()):
    lines = [l.strip() for l in blk.strip().splitlines() if l.strip()]
    ti = next((i for i, l in enumerate(lines) if '-->' in l), None)
    if ti is None:
        continue
    a, b = re.search(r'(\S+)\s*-->\s*(\S+)', lines[ti]).groups()
    text = r'\N'.join(lines[ti + 1:]) or lines[0]
    ev.append(f"Dialogue: 0,{conv(a)},{conv(b)},Default,,0,0,0,,{text}")

header = f"""[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 0
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Noto Sans CJK SC,{FONT_SIZE},&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,0,2,16,16,{MARGIN_V},1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
open('final.ass', 'w', encoding='utf-8').write(header + '\n'.join(ev) + '\n')
print(len(ev), 'events')
EOF

```

字体名必须用 `Noto Sans CJK SC`（`fonts/NotoSansCJK-VF.otf.ttc` 内含该 family），`fontsdir` 指向 `<slug>/fonts/`。烧录命令见 §9.5，只烧 `final.mp4`。

**字幕行尾的 `)` / `）` 必须保留。** `tts` 生成 `subs/final.srt` 时只删行尾句读标点 `。，；：、！？!?,.;:`，不会删除行尾的 `)` / `）`（`)。` / `)，` 会变成 `)`）。只有在旧版工具仍出现括号丢失时才需要手工重建 `subs/final.srt`：时间轴取 `voice/timeline.json` 的 `start_ms` / `end_ms`，文本按「只删行尾句读标点、保留 `)` / `）`」处理，再拷 `final.srt`、生成 `final.ass`。若 `speech.txt` 有行以 `)` / `）` 结尾，`tts` 跑完后仍要确认 `subs/final.srt` 里那个括号还在；烧完 `final.mp4` 再抽一帧看字幕末尾。

## 9 · motion：逐帧动效版

`motion` 是唯一的最终成片步骤：用 `voice/timeline.json` 与 `voice/full.wav` 逐帧渲染并合成为**唯一成片 `final.mp4`**（烧好字幕）。前置条件是 `tts` 与回听/体检已完成；`script.md` / `speech.txt` 沿用，不重写。

**画面完全重新设计。** 每个镜头独立构图，不套用固定模板版心与字号。

**动效版一律用 `template/motion-paper.html` 的纸面拼贴风格画出来：深绿黑板 / 木桌 / 米色纸张 / 牛皮纸笔记本 / 白边相纸 + 衬线中文 + 等宽英文标签 + 红笔手绘圈注（圆圈、下划线、勾、箭头、便签）。** 视觉参考 `test/test.mp4`：粉笔板与木桌交替，纸卡用轻微旋转和投影叠放，便签、回形针、铅笔作点缀，重点词句用红笔圈画，原文示意图与照片走纸面图卡/相纸卡。**禁止整镜只有标题/卡片的淡入上移**：每个镜头都必须有随台词推进的图形或图像变化（图表描线、红圈画出、卡片滑入、便签盖章、条形成长、数字计数、照片缓推、局部放大等）。**禁止底部进度条**（底部 y>900 留给烧录字幕）；**禁止把照片铺满屏当背景**；**不要暗色霓虹/发光/粒子/二进制雨/橙蓝光带**。

**原文自带的数据图表、示意图、架构图、截图是证据，要原样进画面。** 用户的原话：「如果原文有配图，生成 `final.mp4` 时就应该添加到视频中，否则很多解说都不直观」——原文图表放进纸面图卡（`.figwrap` / `.figbox`），一镜一图、原图完整显示（`object-fit:contain`，不裁切），图注写口径与来源；关键位置可叠红笔圈注/下划线；数字与原文逐格对照，不许编数。

**必须联网找真实素材补相纸卡与标志**：品牌 logo、产品图、界面截图、历史照片、仓库卡片等，下载到 `<slug>/assets/` 并用相对路径引用（GitHub OpenGraph 仓库卡片 `https://opengraph.githubassets.com/1/<owner>/<repo>`、Wikimedia Commons API、官方品牌页等，可走 §0 的 socks5 代理）。每个没有原文配图的镜头至少补 1 张外部素材（logo、照片、仓库卡片都算），整片至少 4 张；只使用可核实素材，不编造内容，下载失败就换镜像或来源，不能退回纯文字镜头。

### 9.1 分镜

先写 `shots.json`（镜头区间表，镜头粒度自己定，一句一个镜头也行）：

```json
{ "shots": [ { "from": 1, "to": 2 }, { "from": 3, "to": 3 } ] }
```

可选字段 `transition` / `fade` 逐镜头换转场（写法同 `--transition` / `--fade`，不写就用命令行那份）：

```json
{ "shots": [ { "from": 1, "to": 2 },
             { "from": 3, "to": 4, "transition": "wipeleft", "fade": 0.5 },
             { "from": 5, "to": 6, "transition": "circleopen", "fade": 0.7 } ] }
```

`transition` 写在**目标镜头**那一条上，意思是「切进这个镜头」用什么。**改逐镜头转场或 `fade` 必须加 `--force` 重渲对应镜头**：转场时长决定每段多渲的尾巴长度，尾巴不对拼接处会掉帧。

`from`/`to` 是 `speech.txt` 的句子序号，必须从 1 连续覆盖到末句，工具会校验。时长**不写**：由 `voice/timeline.json` 的句子时间反推，切镜头点 = 该镜头首句开口前 200ms，所以删掉了「手工填时长导致音画不同步」这个错误源。

### 9.2 画面：纸面拼贴，手绘圈注

一个镜头只讲一件事，从 §9.3 的纸面拼贴语言里选：黑板手写要点 + 圈注、木桌上的笔记本 + 相纸、图卡 + 便签、编号清单卡、文档页高亮、数据卡 + 条形对比、结尾牛皮纸封套 + 仓库卡片。允许自由组合 CSS/SVG 图形，但保持纸感与手绘感。

- **每个镜头至少 1 个图形/图像动画元素**（图表原图、纸卡滑入、红圈描出、条形成长、数字计数、相纸缓推都算）；文字淡入/位移不算。至少一个元素在第 1 句开口（cue 0）就出现并持续变化；禁止只有标题长时间空着。
- **原文图表与截图**进纸面图卡：一镜一图、原图 `object-fit:contain` 完整显示（可轻微缩放 0.95→1.0，不许 >1 避免裁切）；图注写「原文示意图：…」或口径；可在 `.figwrap` 上叠 `<svg class="overlay" viewBox="同原图">` 画红圈/下划线，坐标也对得上。评分表这类结构化表可重画，逐格核对原文的 ✓ / △ / ✕ 与总分。
- **照片/logo/仓库卡片**做白边相纸卡（`.photo` + 半透明胶带 `.tape`），轻微旋转与投影，图片容器内缓推（scale ≤1）或滑入；不做满屏背景。
- **红笔圈注是主语言**：重点词用红圈/下划线/箭头/勾；红迹用 SVG 路径描出（`.redraw` / `.draw`，形状带 `pathLength="1"`，由 `drawStrokes(el, p)` 按进度显示），不要只把整块颜色淡入。
- **红笔只用来说事，不画装饰波浪线**：不要在每个纸卡、便签或贴纸条顶部画无意义的红色波浪线/长下划线；红笔圈注只圈或划当前这句正在讲的具体词、数字或图上的点，没有对应台词就不画。
- **圆圈必须闭合、下划线不能压到字**：圆圈一律用 `<ellipse>` / `<circle>`，或首尾相接且带 `Z` 的闭合 `<path>`；`drawStrokes` 结算时要把 `stroke-dasharray` 设回 `none`，避免闭合处留缝。下划线的 SVG/path 要放在文字墨迹底边下方（可见描边上沿低于墨迹底边至少 2px），不要压到字形；按 §9.4 的体检脚本检查，不靠肉眼估。
- **文字只做标题、标签与数据**：标题 ≤ 2 行，一镜 2–4 个视觉元素；不要整屏只放 8–10 行字，次要句子交给旁白和字幕。
- **语义要对得上**：时间用清单/时间轴、体积对比用面积方块或条形、流程用步骤卡、文档用扫描页 + 高亮、收尾用牛皮纸封套/仓库卡片。
- 镜头里的动画全部由 `t` / `cues` 计算，禁止 `@keyframes` / `transition` / `rAF` / `Date.now` / `Math.random`。

### 9.3 场景模板（动效版只用这一个）

`template/motion-paper.html`：纸面拼贴语言 + 环境光/浮尘 + 慢速镜头推近，全部动效由 `seek(t)` 驱动。模板自带 `window.__hv` 契约与这些类：

- 台面 `surface`：`board`（深绿黑板）、`desk`（木桌）、`paper`（整页米纸）、`dark`（深绿数据底）、`scan`（扫描文档底）
- 纸面与卡片：`.sheet`（加 `.frame` 双线框 / `.graph` 方格纸 / `.kraft` 牛皮纸 / `.dark` / `.scan`）、`.sticky` 芥末便签、`.photo` + `.tape` 相纸卡、`.figwrap` + `.overlay` 原文图卡、`.perf` 洞洞打孔条、`.doc` + `.hl` 文档高亮、`.tag` 红框标签、`.chip` 小标签
- 文字：`.kicker` 红色等宽小标、`.title` 衬线大标题（深底加 `.on-dark`）、`.sub`、`.hand` 红笔手写体、`.num` 等宽大数字、`.rule` 横线、`c-red` / `c-teal` / `c-must` / `dim`
- 手绘与装饰：`.redraw` / `.draw` 红笔描边（svg 或形状上直接加，配 `drawStrokes`）、`.checkmark` / `.crossmark`；`.paperclip` / `.pencil` 必须作为纸卡的子元素，不许放在 `.scene` 顶层当独立组件
- 工具函数：`seg(t,a,b)`、`clamp`、`easeOut`、`easeInOut`、`easeBack`、`lerp`、`place(el, {x,y,rot,s,op})`、`drawStrokes(el, p)`；`defaultPaint` 可直接用 `data-cue` / `data-anim="rise|drop|left|right|stamp|draw|type"` 驱动通用元素

`SCENES` 里每个镜头写 `{ surface, html, paint(root, t, cues, dur) }`；`html` 最外层必须包 `<div class="scene">`（整镜慢推由 `seek` 对该层做）。模板里已用两镜示例演示结构；按本片台词替换 `TL` / `SHOTS` / `SCENES`。

```bash
cp $SKILL/template/motion-paper.html <slug>/motion.html
cp $SKILL/template/motion-build.sh <slug>/      # 一键重建：渲染 → 生成 ass → 烧字幕
```

填三样数据就成片：

1. `TL`：抄 `voice/timeline.json` 里每句的 `start_ms`
2. `SHOTS`：句子区间，必须从 1 连续覆盖到末句（与 `shots.json` 一致）
3. `SCENES`：一个镜头一条，`{ surface, html: 画面结构, paint(root, t, cues, dur): 逐帧动效 }`；元素出场用 `cues[k]`（本镜头第 k+1 句真实开口秒数），禁止写死秒数

这套模板特有的坑（都踩过）：

- **不画底部进度条**：底部 y>900 要留给烧录字幕；正文、卡片、图表都不进 y>900 的字幕带。
- **台面与文字颜色配对**：纸面（`.sheet`/`.sticky`/`.photo`）上用 `var(--ink)` 深墨色；`board`/`dark` 台面上的裸文字用浅色（`.on-dark` 或 `#f4eedd`），别把深墨字直接放黑板/深绿底上。
- **便签/贴纸用米白纸色（`var(--paper)` / `#f2e9d6`）配深墨字**：不要换成棕色牛皮纸或黄色/绿色底压深色字；深底卡片改用浅色字（模板 `.sticky` 与 `.sheet.kraft` 已统一米白底）。卡片与台面也要有明显色差：`paper`/`scan` 浅色纸卡别放 `paper`/`scan` 浅底上，遇到这些组合换台面为 `board` / `desk`；`--preview` 逐张确认文字清晰、卡片四边轮廓清楚。
- **装饰件必须长在纸卡里，不要当独立组件**：`paperclip`/`pencil` 等装饰直接写成纸卡的子元素（放进 `.sheet` / `.sticky` / `.photo` 的 HTML 里），用卡片自身坐标系的 `right:-24px;top:32px` 之类负偏移让本体跨过卡片边缘，随卡片一起旋转/位移；**禁止把纸夹/铅笔作为顶层 `.scene` 组件用场景坐标（left/top）摆位置**，卡片位置一改或带旋转就会对不上、反复掉到台面空白处。`--preview` 逐张核对。
- **字体路径不能改坏**：模板写 `url("fonts/…")`，复制 `<slug>/motion.html` 时确保 `<slug>/fonts/` 已从 `$SKILL/assets/fonts/` 复制齐全（Serif / Sans / Mono 三个 ttc）；缺字体会回落系统字体，字号和折行全变。
- **图片必须完整显示，不得裁切**：原文配图、截图、仓库卡片一律 `object-fit:contain`；`.figwrap img` 本身按原比例，`.photo img` 容器内缩放在 `0.92→1` 之间，不要 >1；`.figwrap` 的 `overlay` SVG 的 `viewBox` 必须与图片一致（如 760×340），红圈坐标才叠得准。
- **原文 SVG/图卡别用 CSS 改宽高比**：`.figwrap` 保持默认块宽，靠外层纸卡 padding 控制大小；字太小的原图（如 760×340 的多标注示意图）要放大到 800px 宽以上再进卡片，避免截图后看不清标注。
- **红笔描边从无到有**：给 SVG 形状加 `pathLength="1"` 与 `class="redraw"`（或父 svg 加 `class="draw"`），`drawStrokes(el, easeInOut(seg(t,start,end)))` 会在进度 0 时隐藏、1 时画完；直接写死 `stroke-dashoffset` 不随 `t` 变会冻住或全黑。`ellipse` 直接加 `class="redraw"` 也生效（模板 CSS 已覆盖）。
- **圆闭合、线不压字**：模板 `drawStrokes` 在 `p>=0.999` 时把 `stroke-dasharray` 设为 `none`；画圈只用 `ellipse`/`circle` 或带 `Z` 的闭合 path，不要用开放弧线冒充圆。下划线 path 放到文字墨迹底边以下，不能穿过字形。自定义路径圆标 `data-mark="circle"`、下划线标 `data-mark="underline"`，供 `template/motion-mark-audit.py` 识别。
- **便签/卡片别盖住图注和字幕**：`.sticky` 落在图卡右下或纸卡边缘可以，但不要压住 `.figcap` 文字；所有卡片底边留在 y≤880，`--preview` 时逐张核对。
- **不能只动透明度**：每个元素除了 `opacity` 还要有真实形态变化（卡片滑入+旋转、红圈 `drawStrokes`、条宽/比例生长、数字计数、照片缓推、便签盖章）；`--preview` 两张静帧要能看出内容/形态在变，不能只是淡入了一半。
- **镜头开场不能空等**：至少一个纸卡/图像/红圈动画元素在第 1 句（cue 0）就出现并持续运动；其余元素按台词 cues 分批出现。两个元素间隔久时，已有图形/照片必须有连续变化（相纸缓推、圈注继续画、镜头轻推）。
- **同音字替身不上屏**：`回吊`、`虫新` 这类只活在 `speech.tts.txt`，`motion.html` 只写本字 `回调` / `重新`。
- **`window.__hv` 契约**必须在页面脚本里暴露 `count / select / seek / seeked`，`motion` 工具靠它逐帧 seek；写错就报 `page does not expose window.__hv`。
- **流程箭头/连接符跟随目标条目出现**：步骤卡之间的 ↓ / → 不能从镜头开场就全部显示；每个箭头写 `data-cue` 为下一个条目（或右卡片）的 cue，配 `data-anim="drop"` / `"rise"` 与条目一起进场，由 `defaultPaint` 驱动。开场只允许当前入口条目可见。
- **一个镜头 2–4 个视觉元素**，元素出场间隔按台词走，8–15 秒正常；旁白句子不上屏（字幕会重复一遍）。
- **模板自带慢推与环境光**：`seek` 已经对 `.scene` 做小幅推近与平移，并绘制确定性的缓光/浮尘，避免长镜头被 `qa` 判 freeze；自定义 `paint` 不要再动 `.scene` 的 `transform`，也不要加 `@keyframes`/`rAF`。

### 9.4 渲染

```bash
$HV motion <slug> --preview   # 先出静帧：每镜头 2 张 PNG 落 .motion/qa，几秒
$HV motion <slug> --out .motion/final-nosub.mp4   # 再跑全片（无字幕母版）
```

**先 `--preview` 再全片。** `--preview` 只渲每镜头 25% / 70% 两个时刻的 PNG，不编码、不碰 `.motion/shot-NN.mp4`，几秒钟就能看出排版崩没崩；报告里点了名的镜头就是两张静帧完全一样（动效根本没动）。逐张看完 PNG 再开全量渲染，别用十几分钟的成片当第一份验收。

**圈注几何体检（必做，`motion.html` 写完、`--preview`/全片渲染前跑一次）。** 专门拦「圆圈没闭合」和「下划线压到字」这两类高频错误：

```bash
python3 $SKILL/template/motion-mark-audit.py <slug>
```

脚本用 headless 浏览器逐个镜头把时间线 seek 到落定状态，对每个 `.mk` / `[data-mark]` 标记做几何检查：
- **圆圈闭合**：`ellipse`/`circle` 结算时 `stroke-dashoffset` 必须 ≈0（画完）且 `stroke-dasharray` 为 `none`（否则闭合处有缝）；`path` 圆必须带 `Z` 或首尾点距离 ≤ 周长 2.5%。同时能发现 `data-cue + data-dur` 超出镜头尾巴、圆只画了半圈的情况。
- **下划线不压字**：用 Range + canvas `measureText` 算文字墨迹底边（`actualBoundingBoxDescent`），要求下划线描边的可见上沿（bbox top − strokeWidth/2）低于墨迹底边至少 1.5px；否则报 `underline_overlaps_text` 并给出超过像素数。
- 输出 `ok: true` 才允许往下走；`ok: false` 时按 `shot/cue/global/text/type` 逐条改 `motion.html`（圆换 `ellipse/circle` 或闭合 path，下划线整体下移），重跑直到 `ok: true`。脚本只做几何硬门槛，圆圈是否圈到正确对象、图上的红圈位置仍要按下面的坐标流程和抽帧人工复核。

**圈注/划线位置逐个量过再全片渲染（必做）。** 红圈/下划线不能凭感觉写坐标，`--preview` 的 25%/70% 也覆盖不到所有 `data-cue` 较晚的标记，必须按下面流程把 `motion.html` 里每一个红笔标记都验一遍：

1. **列清单**：grep `motion.html` 里所有画圈/划线的元素（`mk(...)`、`redraw`、`data-anim="draw"`、`overlay` 等），逐个记下它对应的 `data-cue` 句子以及该句要圈/划的目标文字或图表位置。
2. **量真实位置**：不要拿卡片左上角加肉眼估算的偏移当坐标。用 headless 浏览器打开一份注入测量脚本的 `motion.html` 副本，对每个目标用 `Range` 包住目标文字（或读取目标 `.hl`/`.chip`/`.tag` 等元素）取 `getBoundingClientRect()`，量出目标在 1920×1080 里的真实 x/y/w/h。测量前把 `.scene` 的 transform 清成 `none`，并让元素动画走到结束状态（`seek(999)`），量到的才是落定后的位置。
3. **坐标算法与 SVG 缩放**：按目标矩形四边各放 10–16px 余量得到圈/划线盒。若用固定 `viewBox`（如 `0 0 100 40`）的 SVG，注意默认 `preserveAspectRatio="xMidYMid meet"` 会按比例缩放并居中，实际圆心/半径不等于元素盒；要么给每个标记用像素级的 `viewBox="0 0 w h"`（`d` 直接按 `w/h` 算，盒=可见范围），要么把 meet 缩放算进去，写完拿截图核对。
4. **逐个在开口时刻抽图复核**：对每个带标记的镜头，在它那条 `data-cue` 的句子开口后 1–1.5 秒截图（用 `motion.html?shot=N&t=<相对秒>` + 浏览器 `--screenshot`，不必等全片渲染），跟该句台词逐句对照：圈/划是否完整套住目标词、数字或图上位置，是否落在空处、压到别的行、漏掉一侧、圈错对象（尤其同一屏有多个同名/同行元素时）。所有带标记的镜头全部看过、有问题改坐标重截，直到逐张通过才允许全片渲染。
5. **红线语义也要对**：标记对应的必须是当前 `data-cue` 那句台词讲的词/数字/图表点；同一句点出多个并列项（如两个 trait 声明、两个方法名）可以各画一个圈或画一个包住两者的圈，但不要圈到下一句才出现的内容。


逐镜头独立渲染：`seek(t) → 截图 → ffmpeg 编码单镜头 mp4`，编完即删帧序列，最后 `xfade` 交叉溶解拼接 + 挂 `voice/full.wav` 出 `final.mp4`。帧边界按累积毫秒算，不是每镜头各自取整，所以音画不会随镜头数漂移。

**镜头之间必须用交叉溶解，不准让画面自己淡到黑。** 每段多渲 `--fade` 秒（默认 0.4）的尾巴当作叠化源，`xfade` 在这段尾巴上溶解，总长仍是各镜头原时长之和，音画不漂。模板里的 `data-fade` 在 `motion` 流程里不要写：镜头双端淡到透明叠在一起，中间就是一段黑屏。

- `--fade 0` 关闭溶解，退回 `-c:v copy` 硬切拼接（最快，但镜头切换处会跳）。
- `--mute` 出不带音轨的成片（画面照渲，`qa.audio_seconds` 变成 `null`，时长漂移那条检查自动跳过）：只排画面时用，别为了试版式先烧一遍 TTS。
- `--transition <xfade 名>` 换转场，整片默认值，可在 `shots.json` 里逐镜头覆盖。白名单共 30 个：`fade` `fadeblack` `fadewhite` `fadegrays` `dissolve` `distance` `pixelize` `hblur` `radial` `wipeleft/right/up/down` `slideleft/right/up/down` `smoothleft/right/up/down` `circleopen` `circleclose` `circlecrop` `rectcrop` `horzopen` `vertopen` `squeezeh` `squeezev` `hlwind`。写错的名字会夹回默认值并给 warning。**只有转场名变了不用重渲镜头**（`--only` 缓存照旧有效），`fade` 秒数变了要 `--force`。
- `fadeblack` / `fadewhite` 会真的经过纯黑 / 纯白，`qa` 里那条黑场检查会把这类转场自己造的黑场放过去，不会误报成「镜头没渲出画面」。
- `--scale 2` 超采样：按 2 倍设备像素截图（CSS 布局仍是 1920×1080），lanczos 缩回 1920×1080 再编码。画质母版值得多花约一倍的截图时间；`qa.color` 里三个标签都是 `bt709` 才算写完色彩。
- 渲染中会逐镜头报 `frames · ms/frame · eta`；Ctrl-C 不再直接杀进程，当下这一镜渲完就收手，已渲好的镜头下次直接复用。
- `--only 3-5` 只重渲指定镜头，其余复用 `.motion/shot-NN.mp4`；`--force` 全部重渲。
- `--keep-frames` 保留帧序列排错。
- 耗时实测：每帧约 50ms，25fps 下**每分钟成片约 3–3.5 分钟渲染**（9 分钟成片、31 镜头全量渲一遍约 32 分钟；镜头越多 xfade 和 seek 开销越大）。渲染期间不占 GPU，可以同时干别的。
- **改一句台词就要整片重渲**：镜头时长是从句子时间反推的，一句变长变短，后面所有镜头的起止时间都漂，`--only` 能补画面、补不了时间轴。句数变了还要重排 `shots.json` 的 `from`/`to`。
- 慢到不能忍就降到 `--fps 20`，但在 25fps 编排的运镜上会有轻微顿感。

`motion` 是 `state` 状态机的最后一步（前置 `tts` 已完成）。改 `motion.html` 后重跑 `$HV motion <slug> --force` 即可；无语音试片可加 `--mute`（timeline 仍需存在，只是不挂 `voice/full.wav`）。

**渲完必须逐镜头抽帧自查，而且「划线和打圈动画帧必查」，不能只看首帧或只抽查几个时间点。** 配图加进去之后版式很容易被挤坏，而且都是局部问题：

```bash
mkdir -p /tmp/chk
for t in 35 62 88 150 265; do
  ffmpeg -v error -y -nostdin -ss $t -i final.mp4 -frames:v 1 -vf scale=700:-1 /tmp/chk/f$t.png
done
```

图上找四类问题：标题折行折到半个词（「共享指」+「针」）、标题压在卡片/配图上、卡片里的字被裁切、正文折成一行一个字的竖条。任何一条命中就改 `motion.html`，再用 `--only <出问题的镜头>` 补渲（不用全量重跑）：

```bash
$HV motion <slug> --only 3,5,7,11 --force
```

**每一个划线和打圈的动画帧都必须检查（必查，不能只抽查少数镜头）。** 先 grep `motion.html` 列出全部红笔标记（`redraw` / `data-anim="draw"` / `overlay`），逐个取它的 `data-cue` 句子时间，在 `.motion/final-nosub.mp4` 上用 `ffmpeg -ss <cue+偏移>` 抽帧：至少抽 `cue+0.15s`、`cue+0.45s`、`cue+0.75s`、`cue+1.1s`（或动画中段的 3 个以上时刻），确认该标记从无到有、笔画逐步描出，不是整条突然出现。有一处是突然出现/完全没动画，就判定不过，必须改到所有标记都有可见的逐帧描出过程。动画时长建议 `data-dur="1.1"` 左右，太短（如 0.65s）在 25fps 下看起来接近弹出。

### 9.4.1 烧字幕前复核：字幕与动效时机/位置（必做）

全片渲染拼接出 `.motion/final-nosub.mp4` 后、**烧制 `final.mp4` 之前**，必须逐镜头重新对照字幕与画面，不能直接烧字幕交付。至少覆盖每个镜头 3 个时刻（首句开口、中段、末句开口），按 `voice/timeline.json` 与 `final.srt` 的时间戳抽帧检查：

1. **圆圈闭合、下划线不压字（硬门槛）**：先跑 `python3 $SKILL/template/motion-mark-audit.py <slug>`，必须 `ok: true`；再在 `final-nosub.mp4` 上对每个标记抽 `cue+1.5s` 原尺寸帧（缩略图看不清闭合缝/压字），确认圆圈首尾合上、下划线不碰字形。脚本报 `circle_not_closed` / `circle_seam_gap` / `circle_path_not_closed` / `underline_overlaps_text` 时先改 `motion.html`，再补渲重拼。
2. **符号位置**：红笔圈注、叉号、勾、下划线、箭头是否落在正确的文字/图表位置上。`.figwrap .overlay` 的 `viewBox` 要与原图坐标一致，CSS 元素与文字实际渲染位置对得上，不偏位、不压字、不指错对象。
3. **出现时机**：符号、文字、便签、圈注不得早于对应字幕句出现。元素的 `data-cue` / `cues[k]` 必须钉在它对应的那句上，字幕还没出时不能提前显示；红圈/划线应从句开口附近才开始画。也不能晚到完全对不上。流程箭头/连接符必须与下一个条目同一 cue 进场，开场不得整条链路箭头全显。
4. **划线和打圈动画帧必查（不能只看落定帧）**：逐个红笔标记在 `final-nosub.mp4` 上抽 `cue+0.15s` / `+0.45s` / `+0.75s` / `+1.1s` 多帧，确认 `drawStrokes` 的描边逐帧推进（第一帧只有部分弧线/线段，随后补齐），不是一帧内整条跳出。所有标记都要查完，不能只抽查个别镜头。
5. 发现错位、提前或没有描出动画：改 `motion.html` → `$HV motion <slug> --only <镜头> --force` 补渲 → 重拼 `.motion/final-nosub.mp4` → 再抽帧复核通过，才能烧 `final.mp4`。

复核方式：用 `ffmpeg -ss <句起点> -i .motion/final-nosub.mp4 -frames:v 1` 抽帧对照 `final.srt` 该句时间段，或叠加 `final.ass` 试烧后抽帧看圈注与字幕的相对位置。

### 9.5 烧字幕（唯一成片 `final.mp4`）

烧制前必须完成 §9.4.1 的逐镜头复核：符号/圈注/叉号/下划线位置对得上，且文字与符号不早于对应字幕句出现。

`final.mp4` 直接就是烧好字幕的唯一交付成片（没有无字幕交付副本；无字幕母版留在 `.motion/final-nosub.mp4`）。字幕用 `final.ass`（§8：`PlayResX: 1920`、`Fontsize 80`、`MarginV 30`、**白字 `&H00FFFFFF` / 3px 黑描边 `&H00000000`**）：

```bash
# 先留存无字幕母版，再烧字幕到 final.mp4
cp .motion/final-nosub.mp4 .motion/final-nosub.keep.mp4 2>/dev/null || true
ffmpeg -hide_banner -nostdin -y -i .motion/final-nosub.mp4 \
  -vf "subtitles=final.ass:fontsdir=fonts" \
  -c:a copy -c:v libx264 -crf 21 -preset medium -pix_fmt yuv420p .burning.mp4 \
&& mv .burning.mp4 final.mp4
```

不能 `-c:v copy`（烧字幕必须重编码）。**crf 用 21，不要用 18**：源已经是 crf 20 编过的，再降到 18 只会让文件怒张两三倍、画面不会更好。日志里要有 `fontselect: (Noto Sans CJK SC, 400, 0) -> ...`；抽一帧看底部字幕区域，白字黑描边在深浅背景上都可读就过。

### 9.6 封面（16:9 / 4:3 / 3:4）

`final.mp4` 完成后生成三张封面，与成片一起交付。封面沿用纸面拼贴风格：深绿黑板/木桌 + 米色纸卡 + 衬线中文 + 等宽英文标签 + 红笔圈注/下划线 + 白边相纸卡（logo、仓库卡片或原文配图），不铺满屏照片背景，不用暗色霓虹/粒子。

```bash
cp $SKILL/template/cover-paper.html <slug>/cover.html
# 编辑 <slug>/cover.html：替换 kicker、标题、副标题、标签、便签、相纸卡图片与图注
$SKILL/template/cover-render.sh <slug>
```

- 产物固定三张：`cover-16x9.png`（1920×1080）、`cover-4x3.png`（1600×1200）、`cover-3x4.png`（1080×1440）。
- `cover.html` 的 `fonts/` 与 `assets/` 用 slug 内已复制的资源；没有 `fonts/` 就先把 `$SKILL/assets/fonts/` 复制进去。
- 稿件内容必须来自本片 `title.md` / `script.md`：主标题用文章标题或版本名，副标题用 1–3 个核心主题词，标签 2–4 个，便签写一句核心卖点；素材用本片 `assets/` 的真实图片，不编造 logo 或数据。文字不超出纸卡、不互相压字。
- 渲染后逐张打开 PNG 检查：尺寸正确（`file cover-*.png`）、字体已加载、标题/标签/便签清晰且四边不裁切。
- `cover-render.sh` 需要 `CHROME_PATH`（找不到 chromium/chrome 时显式 `export CHROME_PATH=$(command -v brave)` 或指定 Chromium 路径）。

**字幕改字不用重跑语音。** 发现字幕里是口语读法（`点 rs`、`下划线`）、或就是句子写错了，按这个顺序重做即可，`voice/full.wav` 一个字节不动：

1. 改 `speech.txt` 里那几行（只改文本，不改行数、不改断行）
2. 同步 `voice/timeline.json` 对应条目的 `text` 字段（**时间戳与 `tts_text` 不动**）；用脚本按行号配对，不要手改 JSON
3. 按 `strip_tail_punct` 规则（只删行尾句读标点 `。，；：、！？!?,.;:`；**行尾的 `)` / `）` 是有效字符，不要删**）重算 `subs/final.srt`，拷成 `final.srt`（当前 `tts` 已自动保留括号；仅手工改字时走这一步）
4. 从 `final.srt` 重生 `final.ass`（§8 的脚本，`FONT_SIZE 80` / `MARGIN_V 30`）
5. 从 `.motion/final-nosub.mp4` 重烧 `final.mp4`
6. 抽帧确认改的那两句（用 `grep -n` 从 `final.srt` 拿到行号，再按时间戳定位）

**只改一个词的读音，比改字重、比改台词轻，但链路仍是整条。** `speech.tts.txt` 换同音字之后：

1. `$HV tts <slug> --only <句号> --force --gpu ...` 重合成（`full.wav` / `timeline.json` / `subs/final.srt` 一起重生）
2. `$HV asr <slug> --only <句号>` 回听。**这一步会清空 `accepted`**，把之前 `--accept` 过的句号补回去（`asr <slug> --accept 8,18`），否则退出码仍是非零
3. `$HV tts-audit` 确认没有新的离群句
4. `$HV motion <slug> --force` 全量重渲 → 从 `.motion/final-nosub.mp4` 重烧 `final.mp4`（句子时长变了，`--only` 补不了时间轴）

实测：改 4 句的 `回调` 读音，重合成 3 分半、`asr --only` 25 秒，剩下的都是转码和 12 分钟渲染。

**改台词（连配音一起改）比改字幕重得多**，一句话要动整条链，按顺序做完再收：

1. `script.md`、`speech.txt`、`speech.tts.txt` 三处同一句一起改。断行别动，行数对不上会全线报错
2. `$HV tts <slug> --only <句号> --force --gpu ...` 重合成这一句，`timeline.json` / `full.wav` / `subs/final.srt` 一起重生
3. `$HV asr <slug> --only <句号>` 回听。**`asr` 会重写整份 `asr.json` 并把 `accepted` 列表清空**，之前 `--accept` 过的那批要重新 accept 一遍
4. 若画面文字也写了这句，同步改 `motion.html` / `shots.json`
5. `$HV motion <slug> --force` 全量重渲（时间轴漂了，`--only` 不够）→ 从 `.motion/final-nosub.mp4` 重烧 `final.mp4`
6. 抽帧确认该句字幕与画面，流程结束

## 硬规则

- `script.md` 一段章节一个 `## NN 标题`；`speech.txt` 段落数 = `script.md` 章节数（不再对应任何 slide 图片）。
- **同音字替身只活在 `speech.tts.txt` 里。** `回吊`、`虫新` 这类为了读音改的写法不许出现在 `motion.html` 的画面文字上，屏幕上永远是 `回调`、`重新`；从 `speech.tts.txt` 拷文案到画面时最容易带过去，写完 grep 一遍替换表里的词。
- **`speech.txt` 是字幕源，写符号原样；`speech.tts.txt` 是配音稿，只写读法。** `foo.rs` / `mem::transmute` / `&str` 这类必须原样出现在 `speech.txt`；「点 rs」「下划线」不许写进去；**`speech.tts.txt` 也不许出现「冒号冒号」**，`mem::transmute` 写成 `mem transmute`，双冒号直接不读。写反了不报错，成片字幕直接照抄。
- 字幕文本永远来自 `speech.txt`（中文、阿拉伯数字），行尾句读标点由 `tts` 自动去掉（屏幕上拖尾标点很突兀）；`speech.tts.txt` 只给 TTS 读，必须保留供排错。
- `article.md` 保留原文语言，不翻译；翻译只发生在 `speech.txt`。
- 数字读法分两类：数量按数值（二十），年份/编号逐位（二零二四）；`speech.tts.txt` 写完必须做二次检查，按数字类型逐处核对读法。
- 多音字只能同音替换，不许换词改义；替换前先确定这个词在这句里的正确读音（`发行版` 读 xíng，写成 `发航版` 就是把对的改错）；替换表必须经用户确认才能 `state done tts-text`。
- 不改原文、不编内容。`check speech` **只在 agent 自己写完时跑一次**；一旦过了人工审核点，被审文件（`script.md` / `speech.txt`）**不再校验**——人工改过的断句优先于工具规则，重跑只会产出无用告警。
- 每个审核点结束后必须 `read` 重读被审文件，没重读就不许 `state done`、不许往下走。
- 审核过的 `script.md` / `speech.txt` 是只读的：不许为了让校验变绿而重新断行、补标点、改语序。要动手只能改用户没审的下游（`speech.tts.txt`、`shots.json`、`motion.html`），`speech.tts.txt` 必须按审核版重新生成。
- 页时间只能落在句边界上，不按字数估算。
- 唯一交付成片是 `final.mp4`（已烧字幕）；不生成 `final-srt.mp4`。烧字幕只看 `final.srt` → `final.ass`（白字黑描边）→ `final.mp4`；`FONT_SIZE` / `MARGIN_V` 固定为 `80` / `30`，**不许改**；烧完查 `fontselect` 日志命中 `Noto Sans CJK SC`。
- 每句合成音频都要过 `$HV asr` 回听校验，并过 `$HV tts-audit` 体检（音色/音高/语速/响度）；重查只带 `--only` 跑出问题的那几句；`voice/asr-retry.json` 非空就不许 `state done tts`。英文标识符转录对不上属 ASR 缺陷，用 `--accept` 划掉，**不重合成、不改中文音译**。
- `voice/bad/` 里的存档是排错证据，校验通过也不删。
- 这是粗剪：允许句子偏长、允许停顿不完美，精修交给剪辑器。
- 动效版统一纸面拼贴（深绿黑板 / 木桌 / 米色纸张 + 衬线中文 + 等宽标签 + 红笔手绘圈注）：原文图卡与相纸卡完整显示不裁切，不画底部进度条（底部留给字幕），不用暗色霓虹/粒子/二进制雨。
- 动效版**一个镜头 2–4 个视觉元素**（纸卡、图卡、相纸、便签、清单等），标题 ≤ 2 行；讲稿里次要的句子交给人声和字幕，不把整段旁白搬上屏；元素多了就拆镜头，不要往一屏里堆。
- 动效版画面必须用图形/图像动画表达台词：**禁止整镜只有标题/卡片的淡入上移**；原文图表原样进纸面图卡（一镜一图、contain、图注写口径、可叠红圈/下划线），其余镜头用联网素材（logo、产品照片、仓库卡片、截图等）做白边相纸卡；没有原文配图的镜头至少补 1 张外部素材、整片至少 4 张；`--preview` 两帧必须能看出图形/图像内容变化。
- 动效版的 `data-cue` **只按台词内容钉，不许为了凑间隔提前**；元素间隔 8–15 秒属于正常，已有元素/相纸/镜头慢推和环境光一直在动。
- 不要在纸卡、便签、贴纸条顶部画装饰性红色波浪线/长下划线；红笔圈注必须指向当前台词对应的词、数字或图上位置。流程箭头/连接符必须绑定下一个条目的 `data-cue`，随新条目出现，不能开场全部显示。
- **每一个红笔圈注/下划线在全片渲染前都要按 §9.4 的「圈注/划线位置逐个量过」流程量坐标、在对应 cue 抽图复核**：目标文字用 DOM `Range` 量真实 bbox，SVG 用像素级 `viewBox` 或算入 meet 缩放，不能凭感觉写坐标；圈到空处、邻行、错对象或压字一律重改重截。位置对了还不够，**划线和打圈动画帧必查**：逐个标记在渲染后抽 `cue+0.15s/+0.45s/+0.75s/+1.1s` 多帧，确认逐帧描出而不是突然出现。
- **纸夹/铅笔/胶带等装饰是卡片的子元素**：直接写在对应 `.sheet` / `.sticky` / `.photo` 内部，用相对卡片的 `right/top` 负偏移压在边角；**禁止作为 `.scene` 顶层独立组件用场景 left/top 摆放**，否则卡片移动或旋转后就会掉在台面空白处。
- **红圈必须闭环、下划线不得压字**：`motion.html` 写完后、全片渲染前必须跑 `python3 $SKILL/template/motion-mark-audit.py <slug>` 直到 `ok: true`（拦截未闭合的圈和压在文字上的下划线）；圆用 `ellipse`/`circle` 或带 `Z` 的闭合 path，模板 `drawStrokes` 结算时 `stroke-dasharray:none`；下划线描边可见上沿要在文字墨迹底边以下至少 2px。烧字幕前按 §9.4.1 再确认一次。
- **烧制 `final.mp4` 前必做 §9.4.1 复核**：从 `.motion/final-nosub.mp4` 对照 `final.srt` / `timeline.json` 抽帧检查每个镜头，确认红笔圈注/叉号/勾/下划线/箭头落在正确位置，且符号与文字不早于对应字幕句出现；**每个划线和打圈的动画帧必查**（`cue+0.15s/+0.45s/+0.75s/+1.1s` 多帧确认逐帧描出，不能只抽查镜头或只看落定帧）；有错先改 `motion.html` 并 `--only <镜头> --force` 补渲重拼，复核通过才烧字幕。
- `motion` 是唯一的最终成片步骤，不是可选项：交付必须齐 `shots.json`、`motion.html`、`final.mp4`、`cover.html` 和 `cover-16x9.png` / `cover-4x3.png` / `cover-3x4.png` 三张封面（§9.6）。**动效版必须用 `template/motion-paper.html` 的纸面拼贴风格：黑板/木桌/米纸/牛皮纸 + 衬线中文 + 等宽英文标签 + 红笔手绘圈注（圆圈、下划线、勾、便签）；原文图表/截图走纸面图卡（一镜一图、contain、图注写口径、数字逐格核对），照片/仓库卡片走白边相纸卡，不铺满屏照片背景、不用暗色霓虹/粒子/二进制雨/扫描光条**；每镜 2–4 个视觉元素、不能整镜只有文字淡入；不画底部进度条，正文避开 y>900 的字幕带；禁止同音字替身上屏。渲完必须逐镜头抽帧看图，且每个划线和打圈标记都要抽动画中段多帧确认逐帧描出（划线和打圈帧必查，不允许只抽查镜头），发现问题用 `--only <镜头> --force` 补渲。
- 任何一步失败先看 `$HV state status`，不要从头重跑。

## 故障处理

| 现象 | 处理 |
|---|---|
| `找不到 Chromium/Chrome` | `command -v chromium` 有输出就直接 `export CHROME_PATH=$(command -v chromium)`；真没装再装，或用 `--chrome-path` 指定 |
| `缺少克隆音色参考音频` | 把参考音频放到 `$SKILL/assets/cloned-voice.wav`，或 `--voice` 指定 |
| `模型目录无效` | `--model-dir ~/models/VoxCPM2` 或设 `VOXCPM_MODEL_DIR` |
| `invalid asr model directory` | 缺 `~/models/Fun-ASR-Nano-2512/model.pt` 或 `Qwen3-0.6B/tokenizer.json`，补齐或 `--model-dir` / `FUNASR_MODEL_DIR` |
| `sentences do not match the script` | 先看 `asr.json` 的 `asr_text`：只有英文对不上就用 `$HV asr <slug> --accept <句号>` 划掉；中文也听错才 `$HV tts <slug> --retry` 重合成，再 `$HV asr <slug> --only <报出的句号>` |
| `no sentence queued in voice/asr-retry.json` | 先跑 `$HV asr`，还没校验就没有待重合成的句子 |
| `review-speech 未完成` | 先人工审完 `speech.txt`，再 `$HV state done <slug> review-speech` |
| `sentence split does not follow the two-level rule` | 按两级切分重排：先把一行里多出来的 `。！？` 拆开（`split_at_sentence_end`），再把超过 20 字符、且有合适逗号类断点的句子拆开（`split_at_clause_break`，顿号不算）；**一次切完还报，就递归切到每行 ≤20 字**（长度把标点算进去） |
| 生成的 `speech.txt` 全是空行 | 分句脚本按空行切了段：`script.md` 是 `## 标题` + 空行 + 正文，要按 `## ` 切段、标题后面的行才是正文 |
| `分句拼不回 article.md` | 仅同语言时出现：`article.md` 混进了标题/导航，或分句时改了字 |
| `有句子不是中文` | `speech.txt` 漏译或出现了纯标点行 |
| `speech.txt and speech.tts.txt line counts differ` | 违反审核点铁律：用户在 `review-speech` 改过 `speech.txt`，但没重读重做 `speech.tts.txt`。重读 `speech.txt` → 重做 `speech.tts.txt` → `check tts-text` |
| `digits_left` 非空 | `speech.tts.txt` 还有阿拉伯数字，改中文读法 |
| 数字读法念错（如 `20` 变 `二零`、`105` 变 `一百五`） | `check tts-text` 查不出来；回 §6 做二次检查，按数量/编号分类重写那几行，再重跑 `check tts-text` |
| `asr` 卡在英文标识符句（`napi-rs`、`WASM`、`ts.Transformer` 相似度低） | ASR 英文转写缺陷，不是读错，**不要重合成、不要改中文音译**；`$HV asr <slug> --accept <句号>` 划掉即可（中文部分对得上就不管英文） |
| `score` 镜头的勾叉或总分对不上原文 | 重画评分表时逐格抄原文的 ✓ / △ / ✕ 与总分；抄错一个数，成片里就是个没人查得出来的假数据 |
| 动效版一屏堆了 8–10 行字 | 违反「一镜 2–4 个视觉元素」：次要句子留给人声和字幕，或按句拆镜头 |
| 动效版有 5–10 秒画面完全不动 | 相邻元素的 cue 间隔太长；在中间那个 cue 补一个真在讲当前句的元素（总数不超 4），或把这个镜头拆成两个 |
| 画面文字与语音差半句以上 | `data-cue` 是按"第几句"数出来的，先把该镜头每句台词列出来，逐元素标"它对应第几句"再填；不要凭感觉数 |
| 动效版一屏堆了 8–10 行字 | 违反「一镜 2–4 个视觉元素」：把讲稿的次要句子留给人声和字幕，或按句拆镜头，不要删原句只上屏一小半 |
| 画面图片被截断、四边文字显示不全 | 图片卡没写 `object-fit:contain`，或 `img` 上 `transform: scale(>1)` 在 `overflow:hidden` 容器里裁切；改 `contain`，缩放限制 ≤1（如 0.95→1.0），改完 `--only <镜头> --force` 补渲并重新拼接烧字幕 |
| 动效版整镜只有文字淡入/上移，或全程纯色块+文字、缺少纸面素材 | 缺图形/图像动画：原文图表进纸面图卡并叠红笔圈注；其余镜头联网下载 logo/产品照片/仓库卡片等素材到 `assets/`（无原文配图镜头至少 1 张、整片至少 4 张），做白边相纸卡/缓推/便签盖章动画；`--preview` 两帧确认内容在变，改完 `--only N --force` 补渲 |
| 画面串上「回吊」「虫新」这类字 | 同音字替身从 `speech.tts.txt` 拷进了画面文字；改回本字，替身只留在配音稿里 |
| 圈注/下划线飘在空处、圈错行或压到别的字 | 违反 §9.4「圈注/划线位置逐个量过」：用 DOM `Range` 量目标文字真实 bbox 重算坐标，`viewBox` 改成像素级 `0 0 w h`，在对应 cue+1.5s 用 `?shot=N&t=` 截图复核通过后再重渲该镜头并重拼重烧 |
| 红圈没有闭合（留小口、差一段弧、只画了半圈） | ① 圆只用 `<ellipse>` / `<circle>` 或带 `Z` 且首尾相接的 `<path>`，不要用开放弧线；② `drawStrokes` 在 `p>=0.999` 时把 `stroke-dasharray` 设回 `none`（旧版留 `1` 会在闭合处留缝）；③ 查 `data-cue + data-dur` 是否超过镜头尾巴、圆还没画到 p=1。改完跑 `python3 $SKILL/template/motion-mark-audit.py <slug>`，`circle_not_closed` / `circle_seam_gap` / `circle_path_not_closed` 清零才能重渲 |
| 下划线画到文字上（穿过字形或压住字脚） | 下划线 SVG/path 的定位或 y 太高：用 Range + canvas `measureText` 算文字墨迹底边（`actualBoundingBoxDescent`），把描边可见上沿（bbox top − strokeWidth/2）移到墨迹底边以下至少 2px；跑 `python3 $SKILL/template/motion-mark-audit.py <slug>` 确认没有 `underline_overlaps_text`，再按 §9.4.1 抽帧复核 |
| 红笔圈注/叉号/下划线/箭头位置不对，或符号/文本早于对应字幕出现 | 按 §9.4.1 对照 `final.srt` / `timeline.json` 抽帧复核：改 `motion.html` 的坐标、`viewBox` 与 `data-cue`/`cues[k]`，`--only <镜头> --force` 补渲并重拼 `.motion/final-nosub.mp4`，复查通过再烧 `final.mp4` |
| 每个纸卡/便签上有一条装饰性红色波浪线或长下划线 | 删掉不指向具体内容的红线，只保留对应这句台词的红圈/下划线；改完 `--only <镜头> --force` 补渲并重拼重烧 |
| 流程箭头一开场全部显示，或比对应条目早出现 | 每个箭头写 `data-cue` 等于下一个条目（或右卡片）的 cue，并用 `data-anim="drop"` / `"rise"`；改完 `--only <镜头> --force` 补渲并重拼重烧 |
| 图片上的红圈/下划线画偏或全黑 | `.figwrap .overlay` 的 `viewBox` 没和原图一致（如 760×340），或形状漏了 `pathLength="1"` 导致描边填充；改 overlay 坐标系并给形状加 `class="redraw"` + `pathLength="1"`，用 `drawStrokes` 驱动 |
| 划线/打圈没有描出动画，整条突然出现 | ① 标记直接写在 `<ellipse>`/`<path>` 上时 `drawStrokes` 只遍历子节点、漏掉元素自身（只改了 opacity），补 `el.matches('path,line,polyline,polygon,ellipse,circle,rect')` 把自身纳入；② `data-dur` 太短（<1s），改 `data-dur="1.1"`；改完按 §9.4 对每个标记抽 `cue+0.15s/+0.45s/+0.75s/+1.1s` 多帧复核通过再重渲 |
| 图注、便签或清单互相压字 | 按 §9.3 重新排纸卡坐标，卡片底边留在 y≤880，且便签不要压住 `.figcap`；`--preview` 复核后 `--only <镜头> --force` 补渲 |
| 纸夹/铅笔等装饰掉在台面空白处或不在纸卡边角 | 根因是装饰被写成 `.scene` 顶层独立组件、用场景坐标猜位置；把 `.paperclip`/`.pencil` 移进对应大卡片内部作为子元素，用相对卡片的 `right/top` 负偏移压在边角并随卡片一起变换；`--preview` 复核后 `--only <镜头> --force` 补渲 |
| 便签/纸卡上的字看不清，或卡片与台面同色 | 便签/黑字卡片用了棕色或黄绿色底（深色字压深底），或卡片与台面色差不够（浅色纸卡放浅色 `paper`/`scan` 台面）；按 §9.3 换成米白纸色底配深墨字（或深底配浅色字）并拉开卡片与台面色差，`--preview` 逐张确认文字清晰、四边轮廓清楚后 `--only <镜头> --force` 补渲 |
| `state done speech` 报 `prerequisite steps not done: review-script` | 先 `state done review-script`；`speech.txt` 可以先写，状态只能按顺序推 |
| 5–8 字短句的音色分数反复不收敛 | 短句的音色指纹本身不稳（5 个字只够提一点点特征），5 个 take 后按实测分布调 `--min-timbre`（如 0.73）并写进报告，不要无限重做 |
| `asr --only` 跑完之后 `asr.json` 的 `accepted` 空了 | 该命令会重写整份 `asr.json`。重跑一次 `--accept` 把之前的句号补回来；只要 `asr-retry.json` 是空的就不阻断后续 |
| `script.md` 某章节缺少正文/出现空段 | 回 §2 补齐该 `##` 标题下的正文（仅限 agent 自己写的稿；审核后不再改动） |
| 脚本念着别扭、有语病 | 自动校验查不出来；回 §2 的通顺检查逐段重读，改完连带重做 `speech.txt` → `speech.tts.txt` |
| `speech.txt 段落数与 script.md 不一致` | 按 `##` 章节重新分句对齐，再重做 `speech.tts.txt` |
| `ffmpeg 合成失败` | 看 stderr；多半是 `motion` 中间帧或音频路径问题 |
| `motion.html has N .shot but the timeline defines M shots` | `shots.json` 的镜头数与 `motion.html` 里 `SCENES` 的条数不一致，对齐后再跑 |
| `page does not expose window.__hv` | `motion.html` 不是从 `$SKILL/template/motion-paper.html` 复制的，或里面的 `<script>` 被删了；重拷模板 |
| `shots not rendered yet: [3, 4]` | 上一次只成功了部分镜头；不带 `--only` 重跑（已渲的镜头会跳过）|
| 改了 `motion.html` 跑 `--only N` 却 `rendered: 0` | `.motion/shot-N.mp4` 已存在时工具认为它是最新的，`--only` 必须配 `--force` 才会重渲 |
| `tts --only 1,2` 报 `missing synthesis output: sent-0003.wav` | 局部合成的收尾阶段要找未合成句对不上号；全量不带 `--only` 直接跑，或先用 `--only` 只验 GPU 能起来 |
| 动效版的节点全挤在左上角、下半屏一片空 | `flow` 的 `lane` 摆大了。换 `split`（一发多）或 `four`（并列动线），别硬调坐标 |
| `four` 镜头的三个点最后叠成一个黑疙瘩 | `mode` 用了 `converge`。要表达快慢或落后改成 `race`，改完 `--only <镜头> --force` 补渲 |
| `--only 8 --force` 补渲完，成片还是老的 | 单独补渲只更新 `.motion/shot-08.mp4`，还要不带 `--only` 再跑一次 `$HV motion <slug> --out …` 重新拼接（会打印 `rendered: 0`，正常），然后重烧字幕 |
| 封面缺少某张 PNG 或尺寸不对 | 跑 `$SKILL/template/cover-render.sh <slug>` 生成 `cover-16x9.png` / `cover-4x3.png` / `cover-3x4.png`（1920×1080 / 1600×1200 / 1080×1440），用 `file cover-*.png` 核对 |
| 封面字体回退或文字被裁切 | 确认 `<slug>/fonts/` 已有三个 ttc、`cover.html` 用 `url("fonts/…")`；调整 `cover-paper.html` 对应比例的 `.title` / `.sub` 字号或换行后重渲 |
| `motion` 渲染很慢 | 正常：每帧约 50ms。`--only` 分段渲，或 `--fps 20` 换速度 |
| `motion` 成片比音轨短 0.4s | `xfade` 的 offset 没把最后一段多渲染的尾巴算进去；检查 `motion.rs` 的 `tail` 是否对所有镜头（含末镜）都生效 |
| 旁白在念曲线/时序图，画面只有数字条或行表 | 缺纸面图卡镜头：原文有数据图表、示意图、架构图就必须放原图（一镜一图 + 图注口径 + 红圈/下划线按句画） |
| 同一份 `motion.html` 渲两次画面不一样 | 模板里混进了读时钟的动画（`@keyframes` / `transition` / `rAF` / `Date.now` / `Math.random`），改回只用 `t` 与 `cues` 计算 |
| 烧字幕时 ffmpeg 前台卡住不动 | 不是转码慢：缺 `-nostdin` 时 ffmpeg 卡在等 stdin。加 `-nostdin` 并丢 `background_bash` 重跑；同样命令后台几十秒完成 |
| 字幕行尾的 `)` / `）` 被吞掉（如 `.work(1).returns(2`） | 旧版 `tts` 的 `strip_tail_punct` 会删行尾括号；当前工具已修复，只删行尾句读标点并保留 `)` / `）`。若仍出现，先确认二进制是新版；必须手工修时按 §8 规则重建 `subs/final.srt`、拷贝 `final.srt`、重生 `final.ass`、重烧 `final.mp4`，不要重跑语音 |
| 字幕里出现「冒号冒号」「点 rs」「下划线」这类口语读法 | `speech.txt` 混进了 TTS 读法（它是字幕源，应写符号原样）。按 §9.5 的「字幕改字不用重跑语音」流程重做，`voice/full.wav` 不动 |
| `speech.tts.txt` 里出现「冒号冒号」 | 双冒号不该读出来：删掉「冒号冒号」，改成空格分隔（`mem::transmute` → `mem transmute`）；`check tts-text` 后重合成涉及的那几句 |
| 烧字幕字号/边距离谱（巨大或贴角） | SRT 直接进 `subtitles` 滤镜时按 384×288 默认 PlayRes 缩放，`force_style` 数值失真。走 `final.srt` → `final.ass` 转换，显式写 `PlayResX: 1920` / `PlayResY: 1080` |
| 烧字幕后文件怒张两三倍 | `-crf` 降得太低（如 18）。源已是 crf 20 编的，再降只涨体积不提画质；烧字幕一律用 `-crf 21` |
| 烧出来的字幕字体不对 | 日志查 `fontselect` 行；确认 `fontsdir=fonts` 指向含 `NotoSansCJK-VF.otf.ttc` 的目录，family 名用 `Noto Sans CJK SC` |
| `wgpu` 后端加载/初始化失败 | 去掉 `--gpu` 回退 CPU 重跑同一命令；已合成的句子不重跑 |
| 合成太慢 | 正常：CPU 推理 4.3GB 模型；已合成的句子不会重跑 |
