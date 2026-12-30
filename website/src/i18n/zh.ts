import type { Dictionary } from './types';
import { SITE } from '../data/site';

export const zh: Dictionary = {
  meta: {
    title: 'AppCycle — 原生 macOS 软件全生命周期与运行态治理工具',
    description:
      '纯 Rust + GPUI 0.3.0（Metal 加速）构建的原生 macOS 软件全生命周期与运行态治理工具。整包仅 7.0 MB，零 Electron、零遥测。',
  },
  skipToContent: '跳至正文内容',
  nav: {
    features: '工作台',
    runtime: '运行监控',
    cli: 'CLI',
    install: '安装',
    faq: 'FAQ',
    download: '下载',
    toggleLangLabel: 'Switch to English',
  },
  hero: {
    eyebrowPrefix: 'Built with',
    eyebrowBadge: 'Rust',
    eyebrowSuffix: `+ GPUI 0.3.0 (Metal) · ${SITE.version}`,
    headline: '掌控每一款 macOS 应用的全生命周期',
    subheadlineLead: '纯 Rust 原生构建，整包仅约 7.0 MB，零 Electron、零遥测。一站打通发现接管、六源更新、',
    subheadlineLink: '真实物理内存与端口治理',
    subheadlineTail: '、深度清理与换机迁移。',
    primaryCta: `下载 macOS 版 (${SITE.version})`,
    secondaryCta: 'GitHub 仓库',
    brewHint: '或复制命令：brew install --cask jiabinone/tap/appcycle',
    copied: '已复制 Homebrew 安装命令',
    zoomHint: '全屏查看',
    popoverAlt: 'AppCycle 菜单栏常驻快捷面板：剩余磁盘空间、统一内存压力与一键快退内存大户',
    tabs: [
      {
        id: 'apps',
        label: '全部应用',
        image: 'screenshots/apps.jpg',
        alt: 'AppCycle 全部应用：磁盘空间构成、实时物理内存与无损 Homebrew 接管',
        caption: '磁盘 × 内存双维透视，支持 CFBundleIdentifier 核验无损接管至 Homebrew。',
      },
      {
        id: 'runtime',
        label: '运行监控',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle 运行监控：统一内存压力、XPC 应用家族聚合与零 lsof 端口雷达',
        caption: '直连 libSystem 读取物理内存足迹，XPC 责任链聚合应用家族与零 lsof 端口查杀。',
      },
      {
        id: 'discover',
        label: '发现与 Brew',
        image: 'screenshots/discover.jpg',
        alt: 'AppCycle 发现软件：4 源聚合目录与 Homebrew 深度控制台',
        caption: 'Cask / CLI / GitHub / 自定义四源聚合，内置 brew leaves 与服务控制台。',
      },
      {
        id: 'updates',
        label: '六源更新',
        image: 'screenshots/updates.jpg',
        alt: 'AppCycle 多源软件更新：6 源并发更新与 APFS CoW 快照回滚',
        caption: '六源并发检测更新，直链升级前自动创建零额外占用 APFS CoW 快照。',
      },
      {
        id: 'cleanup',
        label: '深度清理',
        image: 'screenshots/cleanup.jpg',
        alt: 'AppCycle 深度清理：多语言开发缓存、大文件雷达、APFS 快照与空间透视',
        caption: '26+ 开发缓存、Project Purge、空间透视、大文件雷达与 APFS 本地快照治理。',
      },
      {
        id: 'startup',
        label: '自启动与 BTM',
        image: 'screenshots/startup.jpg',
        alt: 'AppCycle 自启动与后台驻留：launchd、BTM 后台许可与扩展插件治理',
        caption: 'launchd / BTM / 扩展插件统一治理，5 分钟临时特权会话，零常驻 root。',
      },
    ],
  },
  techStrip: {
    label: '原生 macOS 底层直连，零 WebView 中间层',
    items: [
      'Rust 2024',
      'GPUI 0.3.0',
      'Metal GPU',
      'libSystem',
      'APFS CoW',
      'CoreServices',
      '~7.0 MB',
      '0 Telemetry',
    ],
  },
  runtimeTheater: {
    heading: '比活动监视器更懂应用家族',
    subheading:
      '拒绝伪科学 sudo purge。直接从内核读取真实物理足迹，沿 XPC 责任链把 Helper 与 WebKit 沙盒归回宿主，让你用键盘和菜单栏精准治理运行态。',
    ctaLabel: '查看 CLI 端口与进程命令 →',
    steps: [
      {
        id: 'xpc',
        title: '统一内存压力与 XPC 家族聚合',
        description:
          '直连 rusage_info_v4 与 vm_pressure_level，自动合并多进程应用与孤儿暗桩；支持优雅退出、一键重启释放与带防假死安全网的 SIGSTOP 冻结。窗口隐藏后 0 轮询待机。',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle 运行监控界面展示统一内存压力、XPC 应用家族与孤儿暗桩',
        meta: 'rusage_info_v4 · 32-hop ancestry · 0-poll idle',
      },
      {
        id: 'palette',
        title: '⌘K 命令面板与 :3000 端口秒释放',
        description:
          '任意页面按下 ⌘K 即可模糊直达应用或动作；直接输入 :3000，无需 lsof 毫秒级直读 PROC_PIDFDSOCKETINFO 与进程 cwd 并一键释放冲突端口。',
        image: 'screenshots/command-palette.jpg',
        alt: '全局 Cmd+K 命令面板：动作直达、拼音搜索与端口释放',
        meta: '⌘K · PROC_PIDFDSOCKETINFO · 原生中文 IME',
      },
      {
        id: 'shortcuts',
        title: '全套原生键盘流与自定义键位',
        description:
          '⌘1 ~ ⌘7 瞬切 7 大工作台，⌘/ 随时呼出速查浮层，核心快捷键支持在设置中自由录制，全应用所有搜索框完整适配 macOS 原生中文输入法。',
        image: 'screenshots/shortcuts.jpg',
        alt: 'Cmd+/ 键盘快捷键速查面板',
        meta: '⌘1–⌘7 · ⌘/ · 自定义快捷键录制',
      },
    ],
  },
  loopSection: {
    heading: '从安装到换机，一条闭环全部搞定',
    subheading: '覆盖软件装机、更新、清理、留痕与换机迁移的每一个真实环节，不装一堆碎片工具。',
    tabs: [
      {
        id: 'adopt',
        label: '无损接管',
        title: '手动安装的软件，一键归入 Homebrew 管理',
        description:
          '采用 CFBundleIdentifier 与 /Applications 路径双重核验，单款或批量将手动拖拽安装的应用无损移交 Homebrew Cask 统一更新。',
        image: 'screenshots/apps.jpg',
        alt: '全部应用：无损接管手动应用到 Homebrew Cask',
        bullets: [
          '同屏展示应用本体与关联数据真实磁盘占比',
          '自动折叠厂商套件并去重共享残留，识别全系浏览器网页应用',
          '按需深度核验 Apple 公证、Team ID、Hardened Runtime 与 Entitlements',
        ],
      },
      {
        id: 'updates',
        label: '快照更新',
        title: '六源并发查新，升级前自动留存 APFS 快照',
        description:
          '并发检测 Homebrew、Sparkle、Electron、App Store（免登录直查）、在线 Cask API 及多语言工具链；直链升级前自动创建 CoW 快照。',
        image: 'screenshots/updates.jpg',
        alt: '六源并发更新与 APFS 快照回滚',
        bullets: [
          '通过 /bin/cp -cR 同卷秒级留档，近乎零额外磁盘空间占用',
          '回滚前强制复核开发者签名身份或 CDHash，防篡改回退',
          '支持单版本跳过、永久忽略及原生 UNUserNotificationCenter 通知',
        ],
      },
      {
        id: 'cleanup',
        label: '空间透视',
        title: '开发缓存、大文件雷达、APFS 快照与原生 Treemap 一网打尽',
        description:
          '覆盖 26+ 语言开发缓存、Project Purge 静置产物、大文件与陈旧文件雷达、APFS 本地时间机器快照瘦身以及多线程 Space Lens 空间透视。',
        image: 'screenshots/cleanup.jpg',
        alt: '深度清理、大文件雷达、APFS 本地快照与 Space Lens 空间透视',
        bullets: [
          '大文件雷达按真实物理块（st_blocks * 512）扫描，自动避开照片图库等 macOS 套件防误删',
          '直连 tmutil 安全瘦身隐藏在「系统数据」中的 APFS 本地快照，绝不触碰外部备份盘',
          'Ollama / Xcode / Docker 高价值专项默认不勾选并强制二次确认，硬保护 .ssh 与 Keychains',
        ],
      },
      {
        id: 'history',
        label: '审计与趋势',
        title: '过滤扫描噪音的变更时间线 + 磁盘空间增长趋势对比',
        description:
          '忠实记录升级、清理、卸载与强退操作，同时自动留存精简历史存储基线，一键定位近期体积极速膨胀的应用与新增/移除变更。',
        image: 'screenshots/history.jpg',
        alt: '操作记录与磁盘空间增长趋势对比',
        bullets: [
          '自动记录最多 30 条 0o600 加密权限本地存储基线，按应用本体与数据双维对比增量',
          '点击膨胀应用直跳详情页清缓存或核查残留，支持按任意历史基线回溯变化',
          '自动屏蔽高频只读扫描，全部记录 100% 留存 ~/Library/Application Support/com.appcycle.desktop/',
        ],
      },
      {
        id: 'settings',
        label: '审计与迁移',
        title: '全机安全隐私审计、默认打开方式与新机一键差量复原',
        description:
          '并发审计全机应用签名、Apple 公证、敏感隐私权限分布与重复安装副本；通过 CoreServices 切换默认应用，一键导出/导入换机 Brewfile。',
        image: 'screenshots/settings.jpg',
        alt: '设置中心：安全策略、全机安全隐私审计、默认打开方式与换机迁移',
        bullets: [
          '全机安全与隐私审计台：有界并发核验公证、非沙盒、系统扩展与重复 .app 副本，支持按权限标签筛选',
          '导出包含 Tap、brew leaves、Cask 与 App Store 注释的规范清单，新机差量安装更安全',
          '内置离线模式，开启后彻底切断全部后台联网查新',
        ],
      },
    ],
  },
  ecosystemSection: {
    heading: '原生融通你的整套 macOS 软件生态',
    subheading: '无论软件来自 Homebrew、App Store、GitHub 还是开发工具链，都在同一视图统一治理。',
    pills: [
      { name: 'Homebrew Cask', tag: '接管 / 更新' },
      { name: 'Homebrew Formula', tag: 'leaves / 依赖' },
      { name: 'Mac App Store', tag: '免登录查新' },
      { name: 'Sparkle Appcast', tag: 'EdDSA 校验' },
      { name: 'Electron', tag: '自动识别' },
      { name: 'GitHub Releases', tag: 'arm64 匹配' },
      { name: 'Custom JSON', tag: '可视化源' },
      { name: 'Rust / Cargo', tag: 'rustup / target' },
      { name: 'Node / npm / pnpm', tag: '全局工具链' },
      { name: 'Xcode & Simulators', tag: '专项清理' },
      { name: 'Ollama / LM Studio', tag: 'AI 模型防护' },
      { name: 'Docker / OrbStack', tag: '镜像卷治理' },
      { name: 'launchd & BTM', tag: '后台驻留' },
      { name: 'Safari / Chrome / Arc', tag: 'WebApp & 扩展' },
      { name: 'APFS CoW & Snapshots', tag: '回滚 / 瘦身' },
      { name: 'Codesign & TCC Audit', tag: '全机安全审计' },
    ],
    wildcard: '拖入任意 .app 即可定位分析',
  },
  bentoSection: {
    heading: '把安全边界与性能门禁写进代码',
    subheading: '管理你的系统底层，每一条红线都由静态检查与自动化测试强制兜底。',
    cards: [
      {
        id: 'size',
        title: '7.5 MB 极简体积硬门禁',
        description: 'scripts/bundle.sh 设有 <= 8.0 MB 硬门禁，超限即中止打包，永远拒绝臃肿运行时。',
        metric: '7.5 / 8.0 MB',
      },
      {
        id: 'guards',
        title: '生产代码 0 unwrap / panic!',
        description: 'verify_guards.sh 强制校验单 .rs 文件 <= 800 行、版本一致、clippy -D warnings 与 254 项单元测试。',
        metric: '254 Tests',
      },
      {
        id: 'plist',
        title: '不可信 .plist 零堆防炸弹',
        description: 'O_NOFOLLOW | O_NONBLOCK + 2 MiB 上限 + 节点（32,768）与解码字节（4 MiB）双预算预检，阻断 bplist DAG 内存炸弹。',
        metric: 'O_NOFOLLOW',
      },
      {
        id: 'priv',
        title: '5 分钟临时特权，零常驻 root',
        description: '不向 /Library/PrivilegedHelperTools 植入任何常驻组件；env -i 隔离 + 256-bit 令牌 + LOCAL_PEERCRED UID 校验，严禁触碰 com.apple.*。',
        metric: '5-Min TTL',
      },
      {
        id: 'supply',
        title: '供应链审计与 Ed25519 离线验签',
        description: 'cargo-deny 持续审计 RustSec 漏洞与许可证；应用内自更新强制校验 SHA-256 与 Ed25519 离线公钥后同卷原子交换。',
        metric: 'Ed25519',
      },
      {
        id: 'icon',
        title: '图标提取短命沙盒隔离',
        description: '逐级校验私有缓存属主与权限，独占临时文件 + PNG 魔数原子 rename、sips 3 秒超时强杀及子进程 AppKit 隔离。',
        metric: 'Isolated',
      },
    ],
  },
  cliSection: {
    heading: '同一二进制，开箱即用的无头 CLI',
    subheading: '零 GUI 弹窗、免疫 BrokenPipe 与终端转义注入，全部 16 条子命令支持 --json 管道接入脚本。',
    symlinkLabel: '创建软链加入 PATH（亦可在设置页一键复制）',
    copyLabel: '复制',
    copiedLabel: '已复制',
    categories: [
      { id: 'all', label: '全部 (16)' },
      { id: 'runtime', label: '内存与端口' },
      { id: 'inspect', label: '扫描与审计' },
      { id: 'clean', label: '清理与快照' },
      { id: 'migrate', label: '接管与换机' },
    ],
    commands: [
      {
        command: 'appcycle ps --orphans --limit 10 --json',
        category: 'runtime',
        description: '输出统一内存压力、按应用家族聚合的物理内存排行或孤儿后台暗桩',
        sampleOutput: [
          'MEMORY PRESSURE: Normal   USED: 12.41 GB / 16.00 GB   SWAP: 3.70 GB',
          'FAMILY              PROCS   PHYS MEM    CPU     STATE',
          'ChatGPT                28    3.63 GB   12.4%    Running',
          'Safari                 19    720.3 MB   1.1%    Running (XPC merged)',
          'Orphan LaunchAgents: 4 detected',
        ],
      },
      {
        command: 'appcycle ports 3000 --kill',
        category: 'runtime',
        description: '零 lsof 直读本地监听端口与工作目录 cwd，一键安全释放端口',
        sampleOutput: [
          'PROTO  PORT   PID    PROCESS   CWD',
          'TCP    3000   48219  node      /Users/dev/workspace/web-app',
          '-> Verified graceful stop sent to PID 48219 (port 3000 released)',
        ],
      },
      {
        command: 'appcycle scan --json',
        category: 'inspect',
        description: '扫描全部应用、磁盘占比、可清理缓存与自启动项状态',
        sampleOutput: [
          '{ "apps": 101, "total_bytes": 97656821760, "cleanable_bytes": 10458241024, "startup_enabled": 19 }',
        ],
      },
      {
        command: 'appcycle updates --toolchain --json',
        category: 'inspect',
        description: '六源并发检测全部软件与多语言工具链更新',
        sampleOutput: [
          'Checked 6 sources (Homebrew, Sparkle, Electron, App Store, Cask API, Toolchain).',
          '3 app updates and 1 toolchain update available.',
        ],
      },
      {
        command: 'appcycle adopt --json',
        category: 'migrate',
        description: '检测可无损接管至 Homebrew Cask 的手动安装应用',
        sampleOutput: [
          '5 manual apps matched (CFBundleIdentifier + /Applications):',
          '  vmpal  |  cursor  |  obsidian  |  orbstack  |  zed',
        ],
      },
      {
        command: 'appcycle purge --days 14 --apply --yes',
        category: 'clean',
        description: '回收静置超过阈值天数的 target / node_modules / .venv / Pods 等构建产物',
        sampleOutput: [
          'Scanning project roots (stale >= 14 days)...',
          'Reclaimed 14.82 GB across 9 projects (physical st_blocks).',
        ],
      },
      {
        command: 'appcycle export brewfile',
        category: 'migrate',
        description: '导出含 Tap / brew leaves / Cask / App Store 注释的换机 Brewfile 或 JSON',
        sampleOutput: [
          `# Generated by AppCycle ${SITE.version}`,
          'tap "jiabinone/tap"',
          'cask "jiabinone/tap/appcycle"',
          'brew "ripgrep"',
        ],
      },
      {
        command: 'appcycle brew inventory --json',
        category: 'inspect',
        description: '查看 Homebrew leaves、依赖、服务与 Tap，或执行 autoremove / cleanup',
        sampleOutput: [
          '{ "leaves": 24, "dependencies": 61, "casks": 38, "services": 4, "taps": 3 }',
        ],
      },
      {
        command: 'appcycle extensions --json',
        category: 'inspect',
        description: '列出系统扩展、App 插件、输入法、QuickLook 与浏览器扩展',
        sampleOutput: [
          'System Extensions: 2 | PlugInKit: 14 | Browser Extensions: 11',
        ],
      },
      {
        command: 'appcycle space ~/Developer --json',
        category: 'clean',
        description: '多线程统计目录真实物理空间占比',
        sampleOutput: [
          '~/Developer  total 28.40 GB',
          '  42.1%  11.96 GB  AppCycle/target',
          '  31.4%   8.92 GB  CoreSimulator',
        ],
      },
      {
        command: 'appcycle rollbacks --json',
        category: 'clean',
        description: '列出本地 APFS CoW 更新前快照与签名核验状态',
        sampleOutput: [
          'APP       VERSION   CREATED               COW_SNAPSHOT   SIGNATURE',
          'Raycast   1.92.0    2026-12-20 18:42:10   verified       Developer ID OK',
        ],
      },
      {
        command: 'appcycle defaults --json',
        category: 'migrate',
        description: '查看 HTTPS / Mail 与常用代码、文档、媒体文件的默认打开方式',
        sampleOutput: [
          'https -> Safari.app | .md -> Obsidian.app | .rs -> Zed.app',
        ],
      },
      {
        command: 'appcycle large-files --min-mb 100 --limit 10 --json',
        category: 'clean',
        description: '按物理分配块扫描个人目录超大与陈旧文件，自动跳过照片图库等 macOS 套件',
        sampleOutput: [
          '大文件雷达 (>= 100 MB): 共发现 10 个文件，物理总占用 1.84 GB',
          '  - 399.0 MB  [压缩包]  ~/Downloads/archive.zip  (2 年前)',
        ],
      },
      {
        command: 'appcycle snapshots --json',
        category: 'clean',
        description: '直读根卷 APFS 本地时间机器快照及剩余可用空间，定位「系统数据」占用',
        sampleOutput: [
          'APFS 本地快照 (2 个 · 根卷可用 58.4 GB)',
          '  - 2026-12-30 14:15:22  [Time Machine]  com.apple.TimeMachine.2026-12-30-141522.local',
        ],
      },
      {
        command: 'appcycle trend --record && appcycle trend --json',
        category: 'inspect',
        description: '记录当前磁盘与软件存储基线，或对比历史基线输出各应用本体/数据增长量',
        sampleOutput: [
          '空间趋势对比（基线 2026-12-23 09:00 UTC · 间隔 7 天）',
          '  可用空间变化: -4.20 GB | 托管应用变化: +2.85 GB | 可清理缓存变化: +1.10 GB',
        ],
      },
      {
        command: 'appcycle audit --duplicates-only --json',
        category: 'inspect',
        description: '全机并发审计应用签名、Apple 公证、敏感隐私权限与重复安装副本',
        sampleOutput: [
          '安全与隐私审计完成：共审计 98 款应用（已公证 82 · 未签名/Ad-hoc 14 · 系统扩展 7 · 重复副本 0 组）',
        ],
      },
    ],
  },
  comparisonSection: {
    heading: '为原生性能而造，而非套壳拼装',
    subheading: '告别动辄百兆内存占用的 Web 清理工具和零散的终端脚本。',
    colCapability: '核心能力',
    colAppCycle: 'AppCycle (Rust + GPUI)',
    colOthers: '常见清理软件与零散脚本',
    rows: [
      {
        capability: '安装包体积与常驻开销',
        appcycle: '~7.0 MB 纯原生渲染，隐藏待机 0 轮询',
        alternatives: '150–400 MB Electron/WebView，常驻后台耗电',
      },
      {
        capability: '物理内存与进程治理',
        appcycle: '直连 rusage_info_v4 + XPC 责任链聚合，支持安全冻结',
        alternatives: '粗暴 kill 或运行伪科学 sudo purge 刷缓存',
      },
      {
        capability: '本地开发端口查杀',
        appcycle: '零 lsof 毫秒直读端口与 cwd，⌘K 输入 :3000 秒释放',
        alternatives: '切终端手动 lsof -i :3000 再 kill -9',
      },
      {
        capability: '软件更新与出错回滚',
        appcycle: '6 源并发更新 + 更新前 APFS CoW 零占用快照回滚',
        alternatives: '单一源更新，升级踩坑需手动翻找旧安装包',
      },
      {
        capability: '特权操作与隐私边界',
        appcycle: '5 分钟临时特权会话，零常驻 root、零行为遥测',
        alternatives: '常驻 PrivilegedHelperTools + 闭源上报遥测',
      },
      {
        capability: '无头自动化支持',
        appcycle: '同一二进制内置 16 条 --json CLI 子命令',
        alternatives: '仅提供 GUI 或缺乏结构化输出',
      },
    ],
  },
  installAndFaq: {
    installHeading: '安装 AppCycle',
    installSubheading: '推荐通过 Homebrew Tap 安装，或前往 GitHub Releases 获取含 Ed25519 离线签名的发行包。',
    tabs: {
      homebrew: {
        label: 'Homebrew Tap',
        desc: '一行命令安装，后续支持 brew 或应用内离线验签自更新。',
        note: 'Homebrew 7+ 首次安装第三方 Tap 需先信任：brew trust jiabinone/tap',
      },
      release: {
        label: 'GitHub Releases',
        desc: `下载 AppCycle-${SITE.version.slice(1)}-arm64-macos.zip，附带 .sha256 与 Ed25519 .sig 离线签名。`,
        cta: `前往 Releases 下载 ${SITE.version}`,
        checks: [
          '应用内自更新强制先校验 SHA-256 摘要 + Ed25519 离线公钥签名',
          '再次校验包内版本、CFBundleIdentifier 与代码签名身份后同卷原子交换',
        ],
      },
      source: {
        label: '源码自编译',
        desc: '执行全量守卫、cargo-deny 依赖审计、Clippy、254 项单元测试并编译安装至 /Applications/AppCycle.app。',
        note: '需安装 Xcode Metal Toolchain（缺少 metal 时运行 xcodebuild -downloadComponent MetalToolchain）。',
      },
    },
    faqHeading: '常见问题与权限签名说明',
    faqs: [
      {
        question: '首次打开提示安全限制与完全磁盘访问权限（FDA）怎么处理？',
        answer: [
          '因开源项目未购买付费 Apple Developer Program（99 美元/年）公证证书，首次打开需前往「系统设置 → 隐私与安全性」点击一次「仍要打开」。',
          '随后在同一页面的「完全磁盘访问权限」中勾选 AppCycle，即可精准统计 Safari / Mail 等受 TCC 保护容器的体积并清理残留。',
        ],
      },
      {
        question: '后续升级会丢失完全磁盘访问权限吗？（10 年固定签名指纹）',
        answer: [
          `不会。自 v0.1.7 起，官方发行包统一使用作者维护的 10 年期固定代码签名证书（${SITE.cert.name}，有效期至 ${SITE.cert.validUntil}），并采用 macOS 公钥 SHA-1 指纹锚定。`,
          '直接用新版覆盖 /Applications/AppCycle.app 或使用应用内自更新即可，请勿去系统设置手动点「-」删除旧条目——同证书指纹会自动继承 FDA 授权。',
        ],
        codeBlock: `Certificate: ${SITE.cert.name} (until ${SITE.cert.validUntil})\nSHA-1:       ${SITE.cert.sha1}\nRequirement: ${SITE.cert.designatedRequirement}`,
      },
      {
        question: '极客源码自编译如何做到本机 10 年永久不掉磁盘权限？',
        answer: [
          '1. 打开 macOS「钥匙串访问」→ 顶部菜单「证书助理 → 创建证书…」。',
          '2. 名称填 AppCycle Local Dev，身份类型选「自签名根证书」，证书类型选「代码签名」，覆盖默认值将有效期设为 3650 天并导出 .p12 备份。',
          '3. 在「登录」钥匙串双击该证书，展开「信任」，将「代码签名」设为「始终信任」。',
          '4. 运行 ./scripts/install.sh（自定义证书名可传 APPCYCLE_CODESIGN_IDENTITY="..."），此后每次本地重编覆盖均 100% 继承绿灯授权。',
        ],
      },
      {
        question: 'AppCycle 会收集数据或偷偷联网吗？',
        answer: [
          '绝不收集或上报任何行为遥测。配置文件、APFS 快照与操作记录均仅存在本地 ~/Library/Application Support/com.appcycle.desktop/。',
          '仅在查新和软件发现时按需访问 Apple iTunes Lookup / 应用自身更新源 / Homebrew / GitHub；在设置中开启「离线模式」后将彻底暂停全部自动联网。',
        ],
      },
      {
        question: '为什么不提供「一键内存清理 / sudo purge」功能？',
        answer: [
          '清空操作系统磁盘页缓存不仅无法真正释放应用占用的物理内存，反而会拖慢后续文件读写。',
          'AppCycle 提供的是与活动监视器同源的物理内存足迹与 XPC 家族视图，你可以直接优雅退出、一键重启膨胀应用，或用 SIGSTOP 临时冻结闲置大户（内置自动解冻安全网）。',
        ],
      },
    ],
  },
  closingCta: {
    heading: '立即体验 AppCycle',
    subheading: '7 MB 原生 Rust 质感，把 macOS 应用管理与运行态掌控权还给你。',
    primaryCta: `下载 macOS 版 (${SITE.version})`,
    secondaryCta: '在 GitHub 上点亮 Star',
  },
  footer: {
    tagline: '纯 Rust + GPUI 构建的原生 macOS 软件全生命周期与运行态治理工具。',
    productTitle: '产品',
    resourcesTitle: '资源',
    communityTitle: '社区与致谢',
    productLinks: [
      { label: '核心工作台', href: '#features' },
      { label: '运行监控与端口', href: '#runtime' },
      { label: '生态与安全基线', href: '#security' },
      { label: '无头 CLI', href: '#cli' },
    ],
    resourceLinks: [
      { label: 'GitHub Releases', href: SITE.allReleasesUrl, external: true },
      { label: '中文 README', href: `${SITE.repoUrl}/blob/master/README.md`, external: true },
      { label: 'English README', href: `${SITE.repoUrl}/blob/master/README.en.md`, external: true },
      { label: 'Star 趋势图', href: SITE.starHistoryUrl, external: true },
    ],
    communityLinks: [
      { label: 'GitHub 仓库', href: SITE.repoUrl },
      { label: '问题反馈 Issues', href: `${SITE.repoUrl}/issues` },
      { label: 'LINUX DO 社区', href: SITE.linuxDoUrl },
      { label: 'Zed GPUI', href: SITE.gpuiUrl },
    ],
    copyright: 'AppCycle · Rust + GPUI 0.3.0 (Metal) · 感谢 LINUX DO 社区支持与反馈',
  },
  lightbox: {
    closeLabel: '关闭预览',
    escHint: '按 Esc 关闭',
  },
};
