---
name: html-video
description: 文章 URL → 解说视频。抓正文与配图、组件搭 slides、逐页演讲稿、分句、克隆配音、裁剪静音、合成 MP4，再出带字幕的 final-srt.mp4 与逐帧动效的 final-dyn.mp4。两个人审断点与断点续跑。
disable-model-invocation: true
---

# html-video：文章 URL → 解说视频

一条流水线，十二步，两个人工断点。静态版与逐帧动效版（`motion`）是并列的两条成片路径，**两条都要出**。所有中间产物落盘，任何一步失败都能从断点续跑。整条流水线由一个工具包办：`$HV`（`html-video-toolbox`）的 `screenshot` / `state` / `check` / `pages` / `tts` / `asr` / `compose` / `verify` / `motion` 子命令。

**定位：粗剪。** 分句按语义走，不为了短视频节奏硬切。静态版 `final.mp4` 不烧字幕，字幕交剪辑器精修；动效版 `final-dyn.mp4` 交付时已带字幕。

**耗时预期**：VoxCPM2 在本机 CPU 上加载约 1.5–2 分钟，每句合成约 1–2 分钟。10 分钟成片按 1–2 小时估。先合成 1–2 句试听，再跑全量。回听校验（`asr`）另算：模型加载约 20 秒，每句再多几秒。

**人工审核点铁律**：每个审核点（`review-script`、`review-speech`）用户说"看过了/没问题"之后，**第一步必须用 `read` 重新完整读取被审文件**（`script.md` / `speech.txt`），以磁盘上的内容为准；不许用上下文里的旧副本，不许只凭"用户说没问题"就直接往下走。用户很可能直接改了文件——不重读 = 审核白做，下游全按旧内容生产。

**审核产物只读铁律**：用户审核过的文件（`script.md`、`speech.txt`）在审核点之后**一个字都不许改**——包括为了让 `$HV check` 变绿而重新断行、补标点、改标点、调语序。**审核完也无需再校验**：`check script` / `check speech` 只在 agent 写完时跑一次，人工改过的断句以人的判断为准，重跑只会报出无意义的告警。要改只能改用户没审的下游文件（`speech.tts.txt`、`index.html`、`cover.html`）。

**`tts` / `asr` 一律丢后台跑**（`background_bash`），别占着前台等；启动后用 `read_process_output` 轮询进度，等日志出现完成标志或进程退出再看结果。

| 步骤 | 产物 | 谁做 |
|---|---|---|
| `fetch` | `url`、`article.md`、`title.md`、`images/` | agent |
| `slides` | `index.html`、`slides/slide-01.png …` | agent + `screenshot` |
| `covers` | `covers/cover-16x9.png`、`cover-4x3.png`、`cover-3x4.png` | agent + `screenshot --covers` |
| `script` | `script.md` | agent（每页一段演讲稿） |
| `review-script` | 无（人工断点） | 人 |
| `speech` | `speech.txt`、`slides/pages.json` | agent（分句）+ `pages` |
| `review-speech` | 无（人工断点） | 人 |
| `tts-text` | `speech.tts.txt` | agent（LLM 转口语稿 + 数字读法二次检查 + 多音字同音替换），替换表交人工核对后才 `state done` |
| `tts` | `voice/`、`subs/final.srt`、`voice/asr.json` | `tts`（合成 + 体检重做）+ `asr`（逐句回听校验） |
| `compose` | `final.mp4`、`final.srt` | `compose`（ffmpeg） |
| `verify` | 无（验收报告） | `verify` |
| `burn-subs` | `final.ass`、`final-srt.mp4` | agent（必须，`verify` 过后必做） |
| `motion` | `shots.json`、`motion.html`、`final-dyn.mp4`（**烧字幕**） | agent 写画面 + `motion` 逐帧渲染 + 烧字幕 |

## 目录

```text
<slug>/
├── url                    # 一行原文 URL
├── article.md             # 原文正文，保留原文语言，无标题/导航/推荐阅读
├── title.md               # 文章标题（可译成中文）
├── images/                # 配图 img-01.jpg …（无图不建）
├── script.md              # 每页一段演讲稿（页数 = slides 数）
├── index.html             # 960×540 幻灯片（组件搭积木）
├── slides/                # slide-01.png … 1920×1080
│   └── pages.json         # 句子 → 页 映射
├── cover.html             # 三张平台封面（从 template/cover.html 复制）
├── covers/                # cover-16x9.png / cover-4x3.png / cover-3x4.png（`slides` 步的必备产物）
├── speech.txt              # 分句后的中文口播稿（纯文本），每页一段，阿拉伯数字
├── speech.tts.txt          # 配音稿（纯文本），数字转中文读法，行与 speech.txt 一一对应（agent 自己二次检查读法，不入人工审）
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
├── subs/final.srt
├── final.mp4
├── final.srt              # 外挂字幕
├── final.ass              # 烧字幕用的带样式 ASS（burn-subs 生成）
├── final-srt.mp4          # 烧好字幕的成片（burn-subs 产物，可选）
├── motion.html            # 动效版画面（与 index.html 无关，重新设计）
├── shots.json             # 动态镜头表：{"shots":[{"from":1,"to":2},…]}，与 pages.json 同构
├── shots/                 # 动态版配图 img-01.jpg …
├── .motion/               # motion 的逐镜头中间产物 shot-01.mp4 …（可删，删了会重渲）
│   └── final-dyn-nosub.mp4 # 无字幕母版（重烧字幕的唯一来源，不要删）
├── final-dyn.mp4          # 动效版成片（**已烧字幕**，必做产物）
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
  **`command -v chromium` 有输出不代表工具找得到**：nix profile 之类的自建路径下，工具按固定名字找不到，要显式 `export CHROME_PATH=$(command -v chromium)` 再跑 `screenshot` / `motion`。
- 字体：`$SKILL/assets/fonts/` 内置 Noto Sans CJK SC / Mono / Serif，生成 deck 时复制到 `<slug>/fonts/`；缺失时回落系统字体，不阻断。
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

## 1 · slides

用 `$SKILL/template/` 里的组件搭 `index.html`，视觉与 `html-ppt` 的非代码模板保持一致：

1. 读 `$SKILL/template/COMPONENTS.md`，按内容选组件
2. `cp $SKILL/template/skeleton.html <slug>/index.html && cp -r $SKILL/assets/fonts <slug>/fonts`（字体随 index.html 的相对路径 `fonts/OOO.ttc` 加载，避免依赖系统字体；不复制也能跑，只是回落系统字体）
3. 把 `$SKILL/template/components/*.html` 的 `<section>` 按叙事顺序粘进去，替换文案与序号；关键数字/结论包 `<span class="hl">`
4. 要贴代码就用 `code.html`（纯代码页）或 `code-image.html`（代码 + 输出图）：一页 12–16 行，`<pre><code class="language-rust">` 里的 `&` 和 `<` 写成 `&amp;` / `&lt;`，行号由 `skeleton.html` 脚本自动加，不要手写；全篇最多两三页

**必须为全文生成全部页面**，8–14 页（短文 5 页起），第一页 `cover`、最后一页 `closing`，不允许只生成前几页。配图用相对路径 `images/img-XX.jpg`。不要写页面局部样式，只用 `base.css` 里的类。每页必须是 `class="slide"` 的 `<section>`，`skeleton.html` 自带的居中样式、←→ 键盘翻页与幻灯片下方圆点页码脚本不要删。关键信息（数字、结论、核心术语）用 `<span class="hl">` 打品牌色，每页 1–3 处；图文页正文区自动铺满，图片随剩余高度伸缩。**`<em>` 不是高亮**：`base.css` 里 `h1 em` 是排印用的弱化灰（`color: var(--muted)`、`font-weight: 500`），标题里要品牌色一律用 `<span class="hl">`，拿 `<em>` 当强调截出来是灰字，不是橙色。**品牌色只给关键数据与重点文字**：箭头、连接符（`<span class="arrow">` 的 `→` / `×` 等）一律用中性色（`--muted` / `--soft`），不许染品牌色，也不许把品牌色铺到装饰元素、边框、图标上。

代码页的语法着色靠 `skeleton.html` 里的 hljs CDN（`highlight.min.js`）；没网时自动退化成纯文本代码块，行号和布局不变，**不要因为本地预览没颜色就改成手写 `<span>` 上色**。

截图（1920×1080）：

```bash
$HV screenshot <slug>/index.html -o <slug>/slides
```

- `-r 1080` 是默认档位：长边 = 档位 × 16 / 9 = 1920px，短边按页面比例。
- 产物 `slides/slide-01.png …`，数量与页数一致；只截部分页用 `-n 1-3`。
- 浏览器路径：`--chrome-path /path/to/chromium` 或 `CHROME_PATH`。

**截图后必须逐张自查**：用 `read` 打开 `slides/slide-*.png` 每一张，确认 ① `<span class="hl">` 高亮颜色正常显示（品牌橙，不是黑/白/灰/透明、同一页不混用两种高亮色），且标题里没有 `<em>` 冒充高亮（`h1 em` 是灰色弱化，标题里出现灰字就是漏改）；② 布局没塌——无文字溢出、无重叠、无被裁切、无大片空白、图片没变形、标题与正文没贴边。任何一张不合格就回改 `index.html`，重跑 `$HV screenshot`，直到全部通过。不许凭记忆认为「应该没问题」。

这一步**不写** `pages.json`，它要等分句完成（文件名零填充由 `pages` / `compose` 统一处理）。

**平台封面（必须做）**：用 `$SKILL/template/cover.html` 同一套视觉出三张。`covers/` 是 `slides` 步的必备产物，缺了 `$HV state done <slug> slides` 会一直不生效：

```bash
cp $SKILL/template/cover.html <slug>/cover.html
$HV screenshot <slug>/cover.html --covers -o <slug>/covers
```

- 产物 `covers/cover-16x9.png`（1920×1080）、`covers/cover-4x3.png`（1440×1080）、`covers/cover-3x4.png`（1080×1440），按短边 1080 出图。三个 `<section class="slide">` 的宽高比必须是 16:9 / 4:3 / 3:4，改尺寸或删页都直接报错。
- 只改三个 `<section>` 里的文案，不动 `cover.html` 的布局样式。
- **居中硬规则**：kicker、标题、导语、分隔线、署名这整块内容，在画面里必须**水平居中且垂直居中**。不许偏左、不许压底、不许改成左对齐或上下分栏。截完逐张 `read` 看图，确认居中、无溢出、`<span class="hl">` 颜色正常；不合格就改文案或换更短的标题重截。
- 封面是三张，缺一张都不算完成；不是断点步骤，不单独 `state done`，但必须先出完三张才能 `state done <slug> slides`。

`$HV state done <slug> slides`

## 2 · script

按 slides 的页数写 `script.md`：一页一段演讲稿，段前用 `## NN 标题` 标记。

- `##` 标题数量必须等于 `slides/slide-*.png` 数量，顺序与页面一致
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

校验：

```bash
$HV check script <slug>
```

`ok: true` 要求 `pages` 与 `slides` 数量一致、每页都有正文。

**写完必须逐段重读一遍做通顺检查（不能省）**，`check script` 只查页数与空段，查不出语病：

1. 断句与搭配：`收敛进最优`、`避免 A 和 B` 这种一半对一半错的搭配；动宾、主谓是否对得上。
2. 主语与句式：被动句里插主动动词、缓兵句里换主语（`它连训练循环都不被允许写`）。
3. 口头不顺的短语：`四猜四中`、`零数据地`、`被…来…` 这类写得出、念不出的。
4. 标点逻辑：冒号后面该是解释而不是对比一前一后两个动作；逗号后面不能是悬空同位语。
5. 指标引用是否指得清：`第 10 层第 2 号注意力头` 而不是 `十号第二头`。
6. 这一段念出来像不像人在说话：抽象名词（变现、撮合、协调、自利者、侧车）和英文直译词组（`以别的方式变现`、`没有出现任何价格`、`完成四万次撮合`）逐处换成白话；一句一个判断的短句堆叠要合并成有承接的段落。拿不准就大声念一遍，念着别扭的地方就是要改的地方。

逐段列出问题 → 改 → 重跑 `$HV check script`。通顺检查之后必须再通读一遍全文找翻译腔：这一步和上面六条查的不是同一件事，`check script` 一条都拦不住，用户只会给你四个字「不说人话」。翻译腔有个能数出来的判据：某一段的中文句子数跟原文那段几乎一样多，基本就是一句对一句搬的，那一段整段重写。改完脚本要连带重做下游：`speech.txt` 重新分句 → `pages` → `check speech` → `speech.tts.txt` → `check tts-text`。

`$HV state done <slug> script`

## 3 · review-script（人工断点）

**停在这里，不要继续分句。** 把 `script.md` 交给用户审查：

- 每页是否对应正确的 slide
- 有没有漏页、重复、跨页
- 事实、数字、语气是否要改

**用户确认后，第一步：用 `read` 重新读取整个 `script.md`**（不要用上下文里的旧版本，也不要只看用户贴的片段）。读到的内容与上下文不一致时，以文件为准，**不要重跑 `$HV check script`**（审核后不再校验被审文件），直接同步下游（`speech.txt` → `pages` → `speech.tts.txt` → `check tts-text`）。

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

**代码符号写真身，不写读法。** `speech.txt` 是字幕的唯一来源，屏幕上要看到 `foo.rs`、`mem::transmute`、`&str`，就在这里原样写；「点 rs」「冒号冒号」「下划线」这类念法是给模型的，只能出现在 `speech.tts.txt`（§6）。写反了不会报错，成片里的字幕就会是「写成 mem 冒号冒号 transmute」。

写完自查一遍：全文 grep `冒号|点 [A-Za-z]|下划线|星号|斜杠|空行`，命中的逐条判断是正常中文（`双冒号`、`点号`这类真在讲标点的句子）还是 TTS 读法误入，后者必须改回符号。

然后生成 `pages.json`：

```bash
$HV pages <slug>
```

工具按 `script.md` 的页标题和 `speech.txt` 的段落边界生成 `slides/pages.json`，并校验 script 页数、speech 段落数、slides 图片数三者一致。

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
- 数字是否保留阿拉伯数字、`pages.json` 的页边界是否合理

**用户确认后，第一步：用 `read` 重新读取整个 `speech.txt`**（不要用上下文里的旧版本）。内容有变就以文件为准：重跑 `$HV pages`，并**重做 `speech.tts.txt`**（它逐行对应 `speech.txt`，行数和行序都会变），再 `$HV check tts-text`。**不要再跑 `$HV check speech`**：审核版已定，工具的两级切分规则只是建议，重跑只会报出人工判断过的“错误”。

确认与磁盘内容一致后，再：

```bash
$HV state done <slug> review-speech
```

用户要求改，就改 `script.md` / `speech.txt`，重跑 `pages`，不要跳过任何一个 review。改动后同样不对被审文件跑 `check script` / `check speech`。

## 6 · tts-text

把 `speech.txt` 逐行转成口语稿 `speech.tts.txt`：

- 行数、顺序、段落空行与 `speech.txt` **完全一致**
- `##` 标题行不进语音、不进字幕（工具按行数对齐时自动跳过），保留原样即可，不需数字转换
- 每行去掉行尾句读标点（`。，；：、！？`），TTS 读起来自然；顿号在行中间照常保留
- 阿拉伯数字、年份、小数、百分比、金额、单位、版本号改成中文读法
- 不改语义、不增删内容；拿不准的按最自然的读法写

**符号的念法只写在这一步的文件里。** `foo.rs` → `foo 点 rs`、`mem::transmute` → `mem 冒号冒号 transmute`、`&str` → `引用 str`、`imports_granularity` → `imports granularity`，全部只改 `speech.tts.txt`。`speech.txt` 保持符号原样（它是字幕源），**一个字符都不动**——把读法写回 `speech.txt` 就是成片字幕里出现「写成 mem 冒号冒号 transmute」的直接原因。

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

**开跑前必须确认 `slides/pages.json` 是最新的**：页间 800ms 静默的位置由它决定（不是 `speech.txt` 的段落）。`$HV pages` 必须在最终版 `speech.txt` 定稿后跑过，`pages.json` 最后一条的 `to` 要等于句子总数。`pages.json` 比 `speech.txt` 旧，800ms 就会落在错的句子上，`compose` 时翻页音效会叠进人声。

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

**合成完必须逐句回听校验，不能直接进 `compose`：**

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

## 8 · compose

```bash
$HV compose <slug>
```

按 `pages.json` 每页图显示到「下一页第一句开始前 200ms」，首页从 0、末页到音轨结束（含 `tts` 留的 600ms 尾静默，画面停住再收尾）；挂 `voice/full.wav`，导出**不带字幕**的 `final.mp4`，同时把 `subs/final.srt` 复制成 `final.srt`。每次翻页（除首页外每页切点）叠一次 `assets/page-flip.mp3` 翻页音效（音量 `--flip-gain`，默认 0.5，0 关闭）：音效末尾对齐切页点、整段落在 `tts` 留的页间静默里，不盖人声；页间静默不足 0.55s 时报警告：先查 `slides/pages.json` 是不是最新的（`to` 等于句子总数、与 `voice/timeline.json` 的 800ms 位置对得上），不是就先 `$HV pages <slug>` 再重跑 `$HV tts`（**不加 `--force`**，句子没变就跳过合成，只重拼接、只改静默，几分钟完事）；确认 `pages.json` 没问题才考虑 `--force`。`--flip-gain` 调低只是把重叠变小，不算修好。音效内置在二进制里，混音写临时轨、不改 `voice/full.wav`，音轨总长与字幕时间轴不变（页间静默本来就写进 `timeline.json` 与 `subs/final.srt`）。用户随后在剪辑器里自行导入字幕并精修。

`$HV state done <slug> compose`

## 9 · verify

```bash
$HV verify <slug>
```

必须 `ok: true`。硬检查：页覆盖完整、字幕条数与句子数一致且文本等于 `speech.txt`、音轨与成片时长差 < 0.5s。逐句语速异常（同样按「一个汉字 = 一个英文单词 = 1」算，0.08–0.60 秒/单位）和 `voice/quality.json` 里的体检离群只进 `warnings`，不阻断——阻断发生在 `tts` / `tts-audit`。

`$HV state done <slug> verify`

## 10 · burn-subs（必须）

`verify` 通过后**必须继续做这一步**，把 `final.srt` 烧进视频；产出独立的 `final-srt.mp4`，**不动 `final.mp4`**，`final.srt` 仍保留给剪辑器。没产出 `final-srt.mp4` 就不算整条流水线完成。

**1. `final.srt` → `final.ass`**（不能直接 `subtitles=final.srt` + `force_style`：SRT 被 libass 按 384×288 的默认 PlayRes 缩放，字号和边距数值全部失真；必须落成显式 `PlayResX: 1920 / PlayResY: 1080` 的 ASS）。用 python 生成，样式硬编码：黑字、3px 白描边、`BorderStyle: 1`、`Alignment: 2`（底部居中）、左右边距 `16`、底部边距 `MarginV`、字号 `Fontsize`，折行交给 libass（`WrapStyle: 0`，放不下自动两行居中）：

```bash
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
Style: Default,Noto Sans CJK SC,{FONT_SIZE},&H00000000,&H00000000,&H00FFFFFF,&H00000000,0,0,0,0,100,100,0,0,1,3,0,2,16,16,{MARGIN_V},1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
open('final.ass', 'w', encoding='utf-8').write(header + '\n'.join(ev) + '\n')
print(len(ev), 'events')
EOF
```

字体名必须用 `Noto Sans CJK SC`（`fonts/NotoSansCJK-VF.otf.ttc` 内含该 family，`fc-query` 可验证），`fontsdir` 指向 `<slug>/fonts/`，由 libass 解析，**不要依赖系统 fontconfig 命中别的字体**。

**2. 烧录**（必须带 `-nostdin`，并丢后台跑——ffmpeg 在某些前端环境里前台会卡在等 stdin，后台同样命令几十秒就完）：

```bash
ffmpeg -hide_banner -nostdin -y -i final.mp4 -vf "subtitles=final.ass:fontsdir=fonts" -c:a copy final-srt.mp4
```

**3. 自查**：只在日志里找 `fontselect: (Noto Sans CJK SC, 400, 0) -> .../NotoSansCJK-VF.otf.ttc` 确认字体命中。**不要改 `FONT_SIZE` / `MARGIN_V`**：这两个值固定，精修交给剪辑器。抽帧只在两种情况下做：字幕文字内容不对（回到 §11.5 的字幕返工流程），或要确认字幕在深色背景上是否可读。

这一步不是断点步骤，不进 `state`，`burn-subs` 重跑只花一次转码时间。

## 11 · motion：逐帧动效版

前面的 `compose` 是静态画面：一张张 PNG 按 `pages.json` 的时长硬拼，画面 0 运动。想要真正的动态成片，另开一程，**产物独立（`final-dyn.mp4`），不覆盖 `final.mp4`**。前置条件是 `tts` 已完成（要 `voice/timeline.json` 与 `voice/full.wav`）；`script.md` / `speech.txt` 沿用，不重写。

**画面完全重新设计，不是把 slides 加个 Ken Burns。** 不要拿 `index.html` 改，不要沿用 `.slide` 的版心与字号。

### 11.1 分镜

先写 `shots.json`，与 `pages.json` 同构，但镜头粒度自己定（一句一个镜头也行）：

```json
{ "shots": [ { "from": 1, "to": 2 }, { "from": 3, "to": 3 } ] }
```

`from`/`to` 是 `speech.txt` 的句子序号，必须从 1 连续覆盖到末句，工具会校验。时长**不写**：由 `voice/timeline.json` 的句子时间反推，切镜头点 = 该镜头首句开口前 200ms，所以删掉了「手工填时长导致音画不同步」这个错误源。

### 11.2 配图

每个镜头都要有画面。图分两种用法，别混：**`images/` 里的原文配图是插图，搜索来的图才是背景。**

#### 原文配图（`images/`）= 插图，不是背景

`fetch` 抓下来的原文配图是文章自己的证据（截图、基准图、作者拍的现场图）。一律当右侧插图卡片用：白底页面 + `.figure` 卡片，正文版心收窄到左边、图占剩下那块。这类镜头**不要**再铺满屏背景——分不清哪张是文章自带的、哪张是你找的，读者就没法判断哪句有原文撑腰。

```html
<div class="body" style="bottom:auto; top:50%; transform:translateY(-50%); right:1010px">
  <div class="kicker" data-anim="rise" data-cue="1">09 · 代价</div>
  <h2 class="title sm" data-anim="rise" data-cue="1">…</h2>
</div>
<figure class="figure" data-anim="rise" data-cue="2" data-dur="0.7"
        style="right:88px; top:341px; width:840px; height:398px">
  <img src="images/img-02.jpg" alt="…" style="object-fit:contain" />
</figure>
<div class="caption" data-anim="fade" data-cue="2"
     style="right:88px; top:757px; width:840px; text-align:right; color:rgba(17,20,19,.5); font-size:22px">原文配图 · Figure 2</div>
```

- **插图不画边框。** `.figure` 自带投影，再叠一层 `border:2px solid rgba(17,20,19,.16)` 在投影上就是一圈多余的灰框（用户会直接说「插图不要有边框」）。图靠自己的底色分块，`box-shadow` 也一并去掉（`box-shadow:none`）。
- **卡片必须右侧垂直居中。** 高度按图片原始比例算：`H = 840 × h / w`，超过 600 就反过来定 `H = 600, W = 600 × w / h`；`top = 540 − H/2`。不要写死 `top:240px; height:400px`——那样按比例缩完图卡会偏上，上下留白不对称。图注贴在卡片底 +18px（`top + H + 18`）。
- **正文右边界跟着卡片宽度走**：`right = 1920 − 88 − W − 56`。固定一个 `right:960px` 时，宽卡会和正文贴住、窄卡（竖版截图）留一大条缝。
- **标题别折出孤字。** 文本列宽就是上面那个 `right` 撑出来的宽度，宽卡配长标题会折成两行、第二行只剩一个字（`脚本归组，agent 认领` → 只剩「领」）。标题按列宽写短，渲完抽帧发现孤字就改短再 `--only <镜头>` 补渲。

- 图表（`.svg` / 线图、柱图）用 `object-fit: contain`，不许裁；照片用 `cover`。SVG 直接丢进 `<img src>`，Chromium 能渲染，不用先转 PNG。
- 卡片和正文一样按 `data-cue` 淡入（`.figure` 连同容器一起 fade，别只 fade 里面的 `<img>`）。
- `caption` 用暗色（`color:rgba(17,20,19,.5)`）写明「原文配图」/「原文基准图」+ 出处，别让人以为素材是你找的。
- `images/` 有几张就用几张，一张都不许落下；用不上说明分镜设计错了，回去重排 `shots.json`。
- **任何没有插图的镜头都要配满屏背景图，不只是「原文一张图都没有」的时候。** 有 16 张原文图的片子里，数字块页、纯排版页、收尾页仍然是白底静止画面，用户会说「没有背景图片」。这类镜头用 `.side-img`（白色渐变蒙版托住文字）或满屏图 + `.scrim`（首尾呼应用同一张、换运镜）。按镜头语义各搜一张：机房对应运行时、示波器对应每个 tick、实验室对应 MIL/SIL、电机试验台对应工程模型、电路板对应数字页、记录仪对应观测成本、齿轮对应层级结构。一套七张就够复用，不要每个镜头都重新搜。

#### 搜索来的图 = 满屏背景

不够的画面再去搜。免 key 源里 Wikimedia Commons 最好用，API 一次就能拿到可直接下载的 1920px 缩略图：

```bash
curl -sS --socks5-hostname 127.0.0.1:1084 -A 'Mozilla/5.0' \
  "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=<关键词>&gsrnamespace=6&gsrlimit=8&prop=imageinfo&iiprop=url%7Csize&iiurlwidth=1920&format=json"
```

从结果里挑宽高比最接近 16:9、宽度 ≥ 1200 的，拷 `thumburl` 下载。直连超时就走 `--socks5-hostname 127.0.0.1:1084`（带 `-hostname`，让 DNS 也走代理）。
**不要在 python 里 `subprocess.run(['curl', ...])` 发请求**，会被网络沙箱拦成超时；用 python 生成 URL 列表，下载交给 shell 的 `curl` 循环。
`gsrsearch` 选词决定成败：`data center server room` 能出机房，`blueprint` 会出一堆 PDF 扫描件。看到 PDF / `.webm` 海报缩略图就换词。
有 `PEXELS_API_KEY` / `UNSPLASH_ACCESS_KEY` 就用 API，画质与相关性更好；没有就回落免 key 源，**不阻断**。

搜索结果宽高比尽量贴近 16:9，窄图/方图让模板用模糊放大的副本垫底。403/404 就换一张，不为一张图卡住。

**搜索结果当满屏背景，不是右半边竖条。** 不要把图缩成右侧 52% 的竖条、把正文挤进剩下的 48%——那样每个镜头都是右边一张图、左边挤成一团，全片一个样。正确做法是满屏铺底 + 白色渐变蒙版（模板的 `.side-img`）：

```css
.side-img { position: absolute; inset: 0; overflow: hidden; }
.side-img img { width: 100%; height: 100%; object-fit: cover; filter: saturate(.85) blur(1px); }
.side-img::after { /* 左 97% → 右 68% 的白色蒙版，右侧透出图、左侧托住文字 */
  background: linear-gradient(100deg, rgba(255,255,255,.97) 0%, ... , rgba(255,255,255,.68) 100%); }
```

背景图镜头用模板默认的满宽版心（`left/right: 128px`），**不要为了避图加 `right:52%`**；只有在放原文插图的那几页才把正文收到左边（`right:960px` 左右）。蒙版浓度统一给一个值就够；确实需要图更显眼时按镜头单独调这一处渐变，不要回到左右分栏。

图与内容要贴题，不是随便一张照片堆上就行：图书馆对应「库代码」、理线槽对应「通配导入」、齿轮对应「trait 是能力」、挂锁对应「不变量」。语义对不上宁可换图。

### 11.3 画面

```bash
cp $SKILL/template/motion.html <slug>/motion.html
cp -r $SKILL/assets/fonts <slug>/fonts    # 已经复制过就跳过
```

`motion.html` 是 1920×1080 的舞台，一个 `<section class="shot">` 一个镜头，**数量必须等于 `shots.json` 的镜头数**，顺序一致。因为画面是重新设计的，可以自由用模板里的构件：`.layer` 视差层、`.scrim` 压暗、`.title/.lede/.kicker` 排版、`.metrics` 指标块、`.figure` 图文卡片、`.cols/.col` 对比栏、`.code` 代码块、`.flow/.node` 流水线、`.list/.item` 要点。

**卡片要和白底拉开对比。** 浅色卡片的底色（`#eceeed`）在白底页面上几乎看不见，必须配 `2px solid rgba(17,20,19,.16)` 描边；只靠底色深浅区分，投影上一看就是两团白。

**正文垂直居中，水平仍然靠左。** 每个镜头的 `.body` 都挂 `mid`（模板 `motion.html` 自带：`top:50%; transform:translateY(-50%)`），让**整块文字**的中线落在画面中线上（kicker 在上、结论在下，一起居中；不是让第一行居中、整块往下垂）；**不要**把版心改成水平居中（`align-items:center` / `text-align:center` / 左右各顶 0 的对称留白）——那是把大标题当封面用，实测观众会当成另一套版式。左边距仍是 128px，代码块、目录树、要点一律左对齐。

**标题和正文必须同属一条 flex 流。** `kicker → 标题 → 正文档` 放在同一个 `.body` 里，间距交给 `gap`；**不要**用「`.body top` 放标题 + `.cols` 绝对定位 `top:300px` 放卡片」两套独立坐标系——标题一旦折行就压在卡片上。

**不要加装饰横条。** 顶部或底部一条纯色 `band` 在投影上只会变成一条莫名其妙的色块，与内容无关。

**一个镜头最多 1–2 行要点，不是八行。** 典型结构是「kicker + 一句标题 + 一到两行支撑」，加起来不超过 3 个文字元素（代码块、配图各算一个）。把讲稿每句话都搬上屏（实测干过一屏 10 行）在投影上就是一大坨字，观众一个字也不会读，审片直接打回。要点写成普通文本行，不要带边框的 `.tag`——一排小方块像加载失败的标签云。句子多就**拆镜头**：一个 20 秒的密集镜头拆成两个 10 秒镜头，每个只讲一件事，比往一屏里塞十条强。没上屏的句子照样有人声和字幕兜着。判据有两条，命中一条就拆：**文字元素超过 3 个**，或者**整块内容顶到画框**（抽帧看到标题被上沿切掉、或正文压到字幕带）。

**动效只能写成 `--p` 的函数**（`p` = 该元素在本镜头内的进度 0→1），靠 `data-anim` 声明：

| `data-anim` | 效果 |
|---|---|
| `zoom-in` / `zoom-out` | Ken Burns 推近 / 拉远（配 `data-dur` = 镜头时长，整段匀速）|
| `pan-left` / `pan-right` / `tilt-up` | 横移 / 上摇 |
| `rise` / `sink` / `fade` / `slide-left` | 入场：上浮 / 下沉 / 淡入 / 侧推 |
| `wipe` / `wipe-up` | 遮罩揭示 |
| `grow` | 线条横向生长（`transform-origin: left`）|
| `count` | 数字滚动，配 `data-from` / `data-to` / `data-decimals` / `data-suffix` |

每个动效元素都用 `data-cue="N"` 定位：N 是本镜头第几句话（从 1 数），工具把 `voice/timeline.json` 的真实开口时间注进页面，**配音与动效天然对齐**。`data-dur` 是入场时长（默认 0.9），微调用 `data-delay` 加偏移（秒）。

**`data-cue` 要按「这句画面文字转述哪句台词」来钉，不是按「大概第几句」估。** 估出来的 cue 会让元素早出或晚出十几秒（实测差了 5–15 秒，用户一眼就看出来）。写完之后跑一遍核对，把该镜头的台词逐句打出来、每条元素标上「它对应第几句」再填：

```bash
python3 - <<'EOF'
import json, re
tl = {s['index']: s for s in json.load(open('voice/timeline.json'))['sentences']}
shots = json.load(open('shots.json'))['shots']
html = open('motion.html', encoding='utf-8').read()
secs = re.findall(r'<section class="shot[^"]*">(.*?)</section>', html, re.S)
for i, (sec, sh) in enumerate(zip(secs, shots), 1):
    first = sh['from']
    print(f'== 镜头 {i}  s{first}-{sh["to"]}')
    for s in range(sh['from'], sh['to'] + 1):
        print(f'   {s - first + 1:>2}. +{(tl[s]["start_ms"] - tl[first]["start_ms"]) / 1000:>5.1f}s {tl[s]["text"]}')
    for m in re.finditer(r'data-cue="(\d+)"[^>]*>([^<]{0,40})', sec):
        print(f'   cue {m.group(1):>2}  {m.group(2).strip()}')
EOF
```

对不上号就改 cue：元素文字在讲第 7 句的事，就填 7；首元素永远是 1。

**每个镜头的第一个动效元素必须落在 `data-cue="1"`。** 首元素挂到第 2、3 句，开头几秒就是一张空背景配人声，审片一定被打回——实测的头号返工源。

**元素间隔以 8–15 秒为正常，判据是「有没有新信息」，不是「有没有新像素」。** 一镜只有 2–3 个元素，标题停十几秒是这套版式的常态，背景一直有 Ken Burns，不算静止图。**绝对不许为了缩短间隔把 `data-cue` 往前挪**——那是音画不同步的直接来源（实测一次挪了 4–5 秒，用户立刻看出来）。想更密只有两条路：给这一镜补一句**真的**在讲当前那句话的文字（且总元素不超过 3 个），或者把它拆成两个镜头——拆出来的新镜头要有自己的 kicker 和标题，机械对半切会得到一堆单句镜头和错配标题。

**多个数字横向比较用条形图，条长与数值成正比。** 模板没有这个构件时自己加 `.bars`：

```css
.bars { display: flex; flex-direction: column; gap: 20px; }
.bar { display: grid; grid-template-columns: 320px 1fr 200px; align-items: center; gap: 24px; }
.bar .track { height: 32px; background: rgba(17,20,19,.09); border-radius: 4px; overflow: hidden; }
.bar .fill { display: block; height: 100%; background: var(--ink); transform-origin: left center; }
.bar.hot .fill { background: var(--signal); }
```

```html
<div class="bar hot" data-anim="fade" data-cue="4" data-dur="0.3">
  <span class="name">MIL 执行</span>
  <div class="track"><i class="fill" data-anim="grow" data-cue="4" data-dur="1.2" style="width:18%"></i></div>
  <span class="val">8.60×</span>
</div>
```

`grow` 挂在 `.fill` 上，**`fade` 必须挂在整行 `.bar` 上并同 cue**：只 fade 里面的 fill 时，还没开口的几条会先露出空灰轨道，看着像加载失败的骨架屏。

**数字必须带单位。** `count` 只滚数字，`8.60` 少了 `×`、`678` 少了 `毫秒`，观众看到的是裸数；用 `data-suffix`。

**`count` 数字在开口前会先露出一个 `0`。** 给整个 `.metric` 容器补一条同 cue 的 `data-anim="fade"`，开口前整块透明；`.figure`（带 `box-shadow` 的卡片）同理要 fade 容器，不能只 fade 里面的 `<img>`，否则开口前一个空白阴影盒子悬在那儿。

**正文版心要避开字幕带。** 底部字幕占 y≈940–1050（`Fontsize 80` + `MarginV 30`），`.body` 的 `bottom` 用模板默认的 `240px`；压到 128px 就会和字幕叠在一起。

**不要用 `data-delay` 手写绝对秒数。** 那是凭感觉拍的，跟真实语速无关，也没法验证：镜头里第 7 句可能到 17 秒才开口，你拍个 9 秒就提前 7 秒弹出来。只有装饰件、背景运镜这类不绑台词的才用纯 `data-delay`。

**绝对不写** `@keyframes`、`transition`、`requestAnimationFrame`、`Date.now()`、`Math.random()`：渲染器按帧 seek，读时钟的动画每帧画面都不一样，同一份输入渲两次得到两个视频。

镜头之间不写 `data-fade`。两头淡到透明叠在一起，中间就是一段黑屏；过渡由渲染器的 `xfade` 交叉溶解处理。

### 11.4 渲染

```bash
$HV motion <slug>
```

逐镜头独立渲染：`seek(t) → 截图 → ffmpeg 编码单镜头 mp4`，编完即删帧序列，最后 `xfade` 交叉溶解拼接 + 挂 `voice/full.wav` 出 `final-dyn.mp4`。帧边界按累积毫秒算，不是每镜头各自取整，所以音画不会随镜头数漂移。

**镜头之间必须用交叉溶解，不准让画面自己淡到黑。** 每段多渲 `--fade` 秒（默认 0.4）的尾巴当作叠化源，`xfade` 在这段尾巴上溶解，总长仍是各镜头原时长之和，音画不漂。模板里的 `data-fade` 在 `motion` 流程里不要写：镜头双端淡到透明叠在一起，中间就是一段黑屏。

- `--fade 0` 关闭溶解，退回 `-c:v copy` 硬切拼接（最快，但镜头切换处会跳）。
- `--only 3-5` 只重渲指定镜头，其余复用 `.motion/shot-NN.mp4`；`--force` 全部重渲。
- `--keep-frames` 保留帧序列排错。
- 耗时实测：每帧约 50ms，25fps 下**每分钟成片约 3–3.5 分钟渲染**（9 分钟成片、31 镜头全量渲一遍约 32 分钟；镜头越多 xfade 和 seek 开销越大）。渲染期间不占 GPU，可以同时干别的。
- **改一句台词就要整片重渲**：镜头时长是从句子时间反推的，一句变长变短，后面所有镜头的起止时间都漂，`--only` 能补画面、补不了时间轴。句数变了还要重排 `shots.json` 的 `from`/`to`。
- 慢到不能忍就降到 `--fps 20`，但在 25fps 编排的运镜上会有轻微顿感。

`motion` 不进 `state` 状态机（它和静态版并行，谁的产物都不该卡住对方）。改 `motion.html` 后重跑 `$HV motion <slug> --force` 即可。

**渲完必须逐镜头抽帧自查，不能只看首帧。** 配图加进去之后版式很容易被挤坏，而且都是局部问题：

```bash
mkdir -p /tmp/chk
for t in 35 62 88 150 265; do
  ffmpeg -v error -y -nostdin -ss $t -i final-dyn.mp4 -frames:v 1 -vf scale=700:-1 /tmp/chk/f$t.png
done
```

图上找四类问题：标题折行折到半个词（「共享指」+「针」）、标题压在卡片/配图上、卡片里的字被裁切、正文折成一行一个字的竖条。任何一条命中就改 `motion.html`，再用 `--only <出问题的镜头>` 补渲（不用全量重跑）：

```bash
$HV motion <slug> --only 3,5,7,11 --force
```

### 11.5 烧字幕（两个成片都要烧）

动态版和静态版交付要求不同：`final.mp4` 保持无字幕给剪辑器（另出 `final-srt.mp4`），**`final-dyn.mp4` 直接就是烧好字幕的版本**（没有无字幕副本作为交付物，母版按下面放在 `.motion/`）。

字幕用现成的 `final.ass`（`tts` 生成，`PlayResX: 1920`、`Fontsize 80`、`MarginV 30`），不用重新生成：

```bash
# 动态版：先留存无字幕母版，再烧
cp final-dyn.mp4 .motion/final-dyn-nosub.mp4
ffmpeg -hide_banner -nostdin -y -i .motion/final-dyn-nosub.mp4 \
  -vf "subtitles=final.ass:fontsdir=fonts" \
  -c:a copy -c:v libx264 -crf 21 -preset medium -pix_fmt yuv420p .burning.mp4 \
&& mv .burning.mp4 final-dyn.mp4

# 静态版
ffmpeg -hide_banner -nostdin -y -i final.mp4 \
  -vf "subtitles=final.ass:fontsdir=fonts" \
  -c:a copy -c:v libx264 -crf 21 -preset medium -pix_fmt yuv420p final-srt.mp4
```

不能 `-c:v copy`（烧字幕必须重编码）。**crf 用 21，不要用 18**：源已经是 crf 20 编过的，再降到 18 只会让文件怒张两三倍、画面不会更好。抽一帧看底部字幕区域，黑字白描边在深浅背景上都可读就算过；日志里要有 `fontselect: (Noto Sans CJK SC, 400, 0) -> ...`。

**字幕改字不用重跑语音。** 发现字幕里是口语读法（`冒号冒号`、`点 rs`）、或就是句子写错了，按这个顺序重做即可，`voice/full.wav` 一个字节不动：

1. 改 `speech.txt` 里那几行（只改文本，不改行数、不改断行）
2. 同步 `voice/timeline.json` 对应条目的 `text` 字段（**时间戳与 `tts_text` 不动**）；用脚本按行号配对，不要手改 JSON
3. 按 §7 的 `strip_tail_punct` 规则（先删 `。，；：、！？!?,.;:`，再删 `—-）)`）重算 `subs/final.srt`，拷成 `final.srt`
4. 从 `final.srt` 重生 `final.ass`（§10 的脚本，`FONT_SIZE 80` / `MARGIN_V 30`）
5. 静态版：`$HV compose <slug>` 重出 `final.mp4`，再烧 `final-srt.mp4`
6. 动态版：从 `.motion/final-dyn-nosub.mp4` 重烧 `final-dyn.mp4`
7. 两个文件都抽帧确认改的那两句（用 `grep -n` 从 `final.srt` 拿到行号，再按时间戳定位）

**只改一个词的读音，比改字重、比改台词轻，但链路仍是整条。** `speech.tts.txt` 换同音字之后：

1. `$HV tts <slug> --only <句号> --force --gpu ...` 重合成（`full.wav` / `timeline.json` / `subs/final.srt` 一起重生）
2. `$HV asr <slug> --only <句号>` 回听。**这一步会清空 `accepted`**，把之前 `--accept` 过的句号补回去（`asr <slug> --accept 8,18`），否则退出码仍是非零
3. `$HV tts-audit` 确认没有新的离群句
4. `$HV compose` → 重生 `final.ass` → 重烧 `final-srt.mp4`
5. `$HV motion <slug> --force` 全量重渲 → 重烧 `final-dyn.mp4`（句子时长变了，`--only` 补不了时间轴）

实测：改 4 句的 `回调` 读音，重合成 3 分半、`asr --only` 25 秒，剩下的都是转码和 12 分钟渲染。

**改台词（连配音一起改）比改字幕重得多**，一句话要动整条链，按顺序做完再收：

1. `script.md`、`speech.txt`、`speech.tts.txt` 三处同一句一起改。断行别动，行数对不上会全线报错
2. `$HV tts <slug> --only <句号> --force --gpu ...` 重合成这一句，`timeline.json` / `full.wav` / `subs/final.srt` 一起重生
3. `$HV asr <slug> --only <句号>` 回听。**`asr` 会重写整份 `asr.json` 并把 `accepted` 列表清空**，之前 `--accept` 过的那批要重新 accept 一遍
4. 同一句话往往也写在 `index.html` 的 slide 里：改文案 → `$HV screenshot <slug>/index.html -o <slug>/slides -n <页码>` 只重截那一页 → `$HV compose` → 重生 `final.ass` → 重烧 `final-srt.mp4`
5. 动态版：`$HV motion <slug> --force` 全量重渲（时间轴漂了，`--only` 不够）→ 重烧 `final-dyn.mp4`
6. `$HV verify <slug>` 收尾

## 硬规则

- `script.md` 一页一段，页数 = slides 数；`speech.txt` 段落数 = `script.md` 页数。
- **同音字替身只活在 `speech.tts.txt` 里。** `回吊`、`虫新` 这类为了读音改的写法不许出现在 `motion.html` / `index.html` 的画面文字上，屏幕上永远是 `回调`、`重新`；从 `speech.tts.txt` 拷文案到画面时最容易带过去，写完 grep 一遍替换表里的词。
- **`speech.txt` 是字幕源，写符号原样；`speech.tts.txt` 是配音稿，只写读法。** `foo.rs` / `mem::transmute` / `&str` 这类必须原样出现在 `speech.txt`；「点 rs」「冒号冒号」不许写进去。写反了不报错，成片字幕直接照抄。
- 字幕文本永远来自 `speech.txt`（中文、阿拉伯数字），行尾句读标点由 `tts` 自动去掉（屏幕上拖尾标点很突兀）；`speech.tts.txt` 只给 TTS 读，必须保留供排错。
- `article.md` 保留原文语言，不翻译；翻译只发生在 `speech.txt`。
- 数字读法分两类：数量按数值（二十），年份/编号逐位（二零二四）；`speech.tts.txt` 写完必须做二次检查，按数字类型逐处核对读法。
- 多音字只能同音替换，不许换词改义；替换前先确定这个词在这句里的正确读音（`发行版` 读 xíng，写成 `发航版` 就是把对的改错）；替换表必须经用户确认才能 `state done tts-text`。
- 不改原文、不编内容。`check script` / `check speech` **只在 agent 自己写完时跑一次**；一旦过了人工审核点，被审文件（`script.md` / `speech.txt`）**不再校验**——人工改过的断句优先于工具规则，重跑只会产出无用告警。
- 每个审核点结束后必须 `read` 重读被审文件，没重读就不许 `state done`、不许往下走。
- 审核过的 `script.md` / `speech.txt` 是只读的：不许为了让校验变绿而重新断行、补标点、改语序。要动手只能改用户没审的下游（`speech.tts.txt`、`index.html`、`cover.html`），`speech.tts.txt` 与 `pages.json` 必须按审核版重新生成。
- 页时间只能落在句边界上，不按字数估算。
- `compose` 产物 `final.mp4` 永远不带字幕；烧字幕只发生在必做的 `burn-subs` 步（`final.srt` → `final.ass` → `final-srt.mp4`），不得在 `compose` 的 ffmpeg 里加 `subtitles`；`final.srt` 始终保留给用户后期。`verify` 过后没烧出 `final-srt.mp4`，流水线不算完。`burn-subs` 的 `FONT_SIZE` / `MARGIN_V` 固定为 `80` / `30`，**不许改**；烧完只查 `fontselect` 日志确认字体命中，**不抽帧看图**。
- 每句合成音频都要过 `$HV asr` 回听校验，并过 `$HV tts-audit` 体检（音色/音高/语速/响度）；重查只带 `--only` 跑出问题的那几句；`voice/asr-retry.json` 非空就不许 `state done tts`、不许 `compose`。英文标识符转录对不上属 ASR 缺陷，用 `--accept` 划掉，**不重合成、不改中文音译**。
- `voice/bad/` 里的存档是排错证据，校验通过也不删。
- 截图只走 `$HV screenshot`，不许换浏览器、不许用 playwright 兜底。
- 截图后必须逐张看图确认高亮颜色与布局；有不合格的就改 `index.html` 重截，不许直接进 `script`。
- 平台封面必做：`cover.html` + `covers/cover-16x9.png`、`cover-4x3.png`、`cover-3x4.png` 三张都要有，缺一张 `slides` 步就 `done` 不了；截完逐张看图确认居中。
- 这是粗剪：允许句子偏长、允许停顿不完美，精修交给剪辑器。
- 动效版正文**垂直居中**（`.body.mid`）、**水平左对齐**（左边距 128px）：不要给 `.body` 加水平居中，也不要用对称大留白把文字挤到正中一条。
- 动效版**一个镜头最多 3 个文字元素**（kicker + 标题 + 1–2 行要点；代码块、配图各算一个）。讲稿里次要的句子交给人声和字幕，不上屏；要点超过 2 行就拆镜头，不要往一屏里堆。
- 动效版的 `data-cue` **只按台词内容钉，不许为了凑间隔提前**；元素间隔 8–15 秒属于正常，背景 Ken Burns 一直在动。
- `motion` 是必做步，不是可选项：`state done <slug> motion` 要求 `shots.json`、`motion.html`、`final-dyn.mp4` 三样都在。每个镜头都要有图；**`images/` 的原文配图必须当插图卡片用掉（不许当背景、不许漏用），搜索图才当满屏背景、不做右半边竖条分栏**；插图卡片不许画边框、必须右侧垂直居中、按原图比例定高；没有插图的镜头（数字块、纯排版、收尾）也要配满屏背景图；标题与正文同属一条 flex 流；不加装饰横条；**一个镜头的 `.tag` 不超过 3 个**；**每个镜头的第一个元素必须落在 `data-cue="1"`**（不许出现只有人声、画面上没字的镜头）；`count` 数字藏在带同 cue 的 `fade` 容器后面，不许开口前先亮一个 `0`；正文版心避开底部字幕带。渲完必须逐镜头抽帧看图，发现问题用 `--only` 补渲。
- 任何一步失败先看 `$HV state status`，不要从头重跑。

## 故障处理

| 现象 | 处理 |
|---|---|
| `找不到 Chromium/Chrome` | `command -v chromium` 有输出就直接 `export CHROME_PATH=$(command -v chromium)`；真没装再装，或用 `--chrome-path` 指定 |
| `第 N 页尺寸为 0` | `index.html` 里没有 `class="slide"`，或页面结构被改坏 |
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
| `pages.json 不连续` | 重跑 `$HV pages <slug>`，别手改 from/to |
| 动态画面里有一整段只有人声、画面上没字 | 该镜头的首个 `data-anim` 挂在了 cue≥2。把 kicker 或标题提到 `data-cue="1"`，然后 `--only <镜头号> --force` 补渲 |
| 数字在开口前先显示成 `0` | `.metric` 容器补 `data-anim="fade"` + 同一 `data-cue`，把整块藏到开口；`.figure` 连容器一起 fade |
| 画面文字与语音差半句以上 | `data-cue` 是按"第几句"数出来的，先把该镜头每句台词列出来，逐元素标"它对应第几句"再填；不要凭感觉数 |
| 条形图在开口前露出一排空灰轨道 | 只给 `.fill` 挂了 `grow`；整行 `.bar` 要补同 cue 的 `data-anim="fade"` |
| 动效版标题被画框上沿切掉 / 正文压到字幕带 | 一镜塞太多：`.body.mid` 按整块居中，内容一高就往上顶。按句拆镜头，别靠减小字号硬塞 |
| 动效版一屏堆了 8–10 行字 | 违反「一镜最多 3 个文字元素」：把讲稿的次要句子留给人声和字幕，或按句拆镜头，不要删原句只上屏一小半 |
| 动效版文字看着偏低、挤在中线以下 | `.body.mid` 被写成了 `body.mid`（掉了一个点）：选择器失效，只剩 `.body` 的 `bottom:240px`/`top:50%` 裸定位，`translateY(-50%)` 根本不生效。改回 `.body.mid` 后整块才真正居中 |
| 动效版文字贴着画面顶部/底部 | `.body` 漏了 `mid` 类；模板 motion.html 的 `.body.mid` 才是垂直居中，默认 `.body` 是 `bottom:240px` 贴底 |
| 动效版文字被摆到画面正中一条（水平居中） | 误把 `.body` 改成 `align-items:center; text-align:center`；动效版只要垂直居中，水平左对齐 |
| 动效版有 5–10 秒画面完全不动 | 该镜头相邻元素的 cue 间隔超过 4 秒；在中间那个 cue 补 `.tag` / `lede` / 一根条 |
| 画面串上「回吊」「虫新」这类字 | 同音字替身从 `speech.tts.txt` 拷进了画面文字；改回本字，替身只留在配音稿里 |
| 数字看着是裸数（`8.60`、`678`） | `count` 只滚数字；补 `data-suffix="×"` / `data-suffix=" 毫秒"` |
| `state done speech` 报 `prerequisite steps not done: review-script` | 先 `state done review-script`；`speech.txt` / `pages` 可以先写，状态只能按顺序推 |
| 5–8 字短句的音色分数反复不收敛 | 短句的音色指纹本身不稳（5 个字只够提一点点特征），5 个 take 后按实测分布调 `--min-timbre`（如 0.73）并写进报告，不要无限重做 |
| 首次 `verify` 报 video 比 audio 长 / 短超过 0.5s | 多半是拿旧 `timeline.json` / 旧 `full.wav` 拼的，重跑一次 `$HV compose <slug>` 就能对齐；重跑仍差才去查时间轴 |
| `asr --only` 跑完之后 `asr.json` 的 `accepted` 空了 | 该命令会重写整份 `asr.json`。重跑一次 `--accept` 把之前的句号补回来；只要 `asr-retry.json` 是空的就不阻断后续 |
| `script.md 页数与 slides 不一致` | 补页或删页后重跑 `$HV check script`（仅限 agent 自己写的稿；审核后不再校验） |
| 脚本念着别扭、有语病 | `check script` 查不出来；回 §2 的通顺检查逐段重读，改完连带重做 `speech.txt` → `pages` → `speech.tts.txt` |
| `speech.txt 段落数与 script.md 不一致` | 按页重新分句，重跑 `$HV pages` |
| `compose` 报 `page turn ... has only 400ms of silence` | `slides/pages.json` 与 `voice/timeline.json` 不同步（通常是先 `tts` 后重跑 `pages`）。重跑 `$HV pages` → `$HV tts`（不加 `--force`，只重拼接）→ `$HV compose`；别用 `--flip-gain` 压低音效糊过去 |
| `ffmpeg 合成失败` | 看 stderr；多半是图片路径或 concat 列表 |
| `motion.html has N .shot but the timeline defines M shots` | `shots.json` 的镜头数与 `motion.html` 的 `<section class="shot">` 数不一致，对齐后再跑 |
| `page does not expose window.__hv` | `motion.html` 不是从 `$SKILL/template/motion.html` 复制的，或里面的 `<script>` 被删了；重拷模板 |
| `shots not rendered yet: [3, 4]` | 上一次只成功了部分镜头；不带 `--only` 重跑（已渲的镜头会跳过）|
| 改了 `motion.html` 跑 `--only N` 却 `rendered: 0` | `.motion/shot-N.mp4` 已存在时工具认为它是最新的，`--only` 必须配 `--force` 才会重渲 |
| `tts --only 1,2` 报 `missing synthesis output: sent-0003.wav` | 局部合成的收尾阶段要找未合成句对不上号；全量不带 `--only` 直接跑，或先用 `--only` 只验 GPU 能起来 |
| `motion` 渲染很慢 | 正常：每帧约 50ms。`--only` 分段渲，或 `--fps 20` 换速度 |
| `motion` 成片比音轨短 0.4s | `xfade` 的 offset 没把最后一段多渲染的尾巴算进去；检查 `motion.rs` 的 `tail` 是否对所有镜头（含末镜）都生效 |
| 动态版里文字被配图挤坏（标题折成孤字、卡片裁切、正文挤成一列） | 版式问题，不是渲染问题。把正文的 `right:XX%` 删掉恢复满宽，标题与卡片放进同一个 `.body` flex 流，然后 `--only <镜头号> --force` 补渲 |
| 同一份 `motion.html` 渲两次画面不一样 | 模板里混进了读时钟的动画（`@keyframes` / `transition` / `rAF` / `Date.now`），改回 `--p` 驱动 |
| 烧字幕时 ffmpeg 前台卡住不动 | 不是转码慢：缺 `-nostdin` 时 ffmpeg 卡在等 stdin。加 `-nostdin` 并丢 `background_bash` 重跑；同样命令后台几十秒完成 |
| 字幕里出现「冒号冒号」「点 rs」「下划线」这类口语读法 | `speech.txt` 混进了 TTS 读法（它是字幕源，应写符号原样）。按 §11.5 的「字幕改字不用重跑语音」流程重做，`voice/full.wav` 不动 |
| 烧字幕字号/边距离谱（巨大或贴角） | SRT 直接进 `subtitles` 滤镜时按 384×288 默认 PlayRes 缩放，`force_style` 数值失真。走 `final.srt` → `final.ass` 转换，显式写 `PlayResX: 1920` / `PlayResY: 1080` |
| 烧字幕后文件怒张两三倍 | `-crf` 降得太低（如 18）。源已是 crf 20 编的，再降只涨体积不提画质；烧字幕一律用 `-crf 21` |
| 烧出来的字幕字体不对 | 日志查 `fontselect` 行；确认 `fontsdir=fonts` 指向含 `NotoSansCJK-VF.otf.ttc` 的目录，family 名用 `Noto Sans CJK SC` |
| `wgpu` 后端加载/初始化失败 | 去掉 `--gpu` 回退 CPU 重跑同一命令；已合成的句子不重跑 |
| 合成太慢 | 正常：CPU 推理 4.3GB 模型；已合成的句子不会重跑 |
