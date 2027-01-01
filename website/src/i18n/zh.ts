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
        caption: '磁盘 × 内存双维透视，支持应用包解剖、关联后台生态、批量安全卸载与无损 Homebrew 接管。',
      },
      {
        id: 'runtime',
        label: '运行监控',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle 运行监控：统一内存压力、XPC 应用家族聚合与零 lsof 端口雷达',
        caption: '实时内存/CPU 趋势迷你图、XPC 应用家族、休眠拦截雷达与端口暴露面安全审计。',
      },
      {
        id: 'discover',
        label: '发现与 Brew',
        image: 'screenshots/discover.jpg',
        alt: 'AppCycle 发现软件：4 源聚合目录与 Homebrew 深度控制台',
        caption: '装机勾选清单、安装前预览与自定义源巡检，内置 Homebrew 版本锁定、服务日志与健康诊断。',
      },
      {
        id: 'updates',
        label: '六源更新',
        image: 'screenshots/updates.jpg',
        alt: 'AppCycle 多源软件更新：6 源并发更新与 APFS CoW 快照回滚',
        caption: '六源并发更新、变更说明预览与跳过运行中，内置工具链盘点与双保险箱回滚。',
      },
      {
        id: 'cleanup',
        label: '深度清理',
        image: 'screenshots/cleanup.jpg',
        alt: 'AppCycle 深度清理：多语言开发缓存、大文件雷达、APFS 快照与空间透视',
        caption: '26+ 开发缓存内联透视、Universal 二进制瘦身、AI/重复大文件雷达与 APFS 快照裁剪。',
      },
      {
        id: 'startup',
        label: '自启动与 BTM',
        image: 'screenshots/startup.jpg',
        alt: 'AppCycle 自启动与后台驻留：launchd、BTM 后台许可与扩展插件治理',
        caption: 'launchd plist 检视与日志直览、BTM 僵尸批清理与系统扩展一键启停，零常驻 root。',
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
        title: '统一内存趋势、XPC 家族与休眠拦截雷达',
        description:
          '直连 rusage_info_v4 与 vm_pressure_level，实时绘制内存/Swap/CPU 趋势迷你图；支持一键减负批量冻结、子进程命令行与打开文件/卷宗锁定检视、孤儿暗桩分流清理，以及 pmset 防休眠断言排查。菜单栏托盘支持秒冻结与活跃端口快览，窗口隐藏后 0 轮询待机。',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle 运行监控界面展示统一内存压力、XPC 应用家族与孤儿暗桩',
        meta: 'Sparklines · XPC 家族 · 休眠拦截 · 0-poll idle',
      },
      {
        id: 'palette',
        title: '⌘K 极客命令面板与端口暴露面安全雷达',
        description:
          '任意页面按下 ⌘K 即可模糊直达应用或工作台、秒冻结/解冻进程家族、Finder 定位或一键运行全机健康体检；输入 :3000 零 lsof 直读监听端口与项目 cwd，支持公网/回环暴露面分级审计、浏览器直达与开发端口一键批量释放。',
        image: 'screenshots/command-palette.jpg',
        alt: '全局 Cmd+K 命令面板：动作直达、拼音搜索与端口释放',
        meta: '⌘K · 端口暴露审计 · 极客指令 · 原生中文 IME',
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
        title: '应用深度透视、精准重置与无损 Homebrew 接管',
        description:
          '采用 CFBundleIdentifier 与 /Applications 路径双重核验无损接管至 Homebrew Cask；同时提供应用包解剖、协议能力、关联后台生态全景卡片与安全多选批量卸载。',
        image: 'screenshots/apps.jpg',
        alt: '全部应用：无损接管手动应用到 Homebrew Cask',
        bullets: [
          '应用包深度解剖 .app 体积构成、识别 Electron / Tauri / Catalyst 等框架，并解析 URL Schemes 与支持文件类型',
          '单应用「关联后台生态」全景卡片一键治理其 launchd、系统扩展与 BTM 后台任务，并支持精准分类重置与卸前配置备份',
          '支持多选批量安全卸载、卸载残留精细勾选，以及 Markdown / CSV 资产清单与单应用排障诊断一键导出',
        ],
      },
      {
        id: 'updates',
        label: '快照更新',
        title: '六源并发更新、工具链盘点与双保险箱回滚',
        description:
          '并发检测 Homebrew、Sparkle、Electron、App Store（免登录直查）、在线 Cask API 及多语言工具链；支持变更说明预览、跳过运行中与多选定向批量升级，升级与重置前自动留存快照备份。',
        image: 'screenshots/updates.jpg',
        alt: '六源并发更新与 APFS 快照回滚',
        bullets: [
          '展开内联变更说明与破坏性提示，一键跳过运行中应用，或展开本机开发工具链全景盘点抽屉批量升级',
          '回滚保险箱统一管理 APFS CoW 应用版本快照与重置配置备份，支持签名复核一键还原与过期快照批量清理',
          '发现页可移除单条最近搜索，离线时仍可查看缓存榜单。添加 GitHub 软件源时会按处理器架构匹配安装包。',
        ],
      },
      {
        id: 'cleanup',
        label: '空间透视',
        title: '开发缓存透视、二进制瘦身、大文件雷达与 APFS 快照',
        description:
          '覆盖 26+ 开发缓存内联目录透视（Peek）、纯 Rust Universal 二进制批量瘦身工作台、Project Purge、AI 模型与重复大文件雷达、APFS 快照创建/裁剪及 Space Lens 空间透视。',
        image: 'screenshots/cleanup.jpg',
        alt: '深度清理、大文件雷达、APFS 本地快照与 Space Lens 空间透视',
        bullets: [
          'Universal 二进制瘦身工作台直读 Fat Mach-O 分片并预估释放空间，支持行内分片明细透视与运行中应用优雅退出',
          '大文件雷达按筛选结果计算占用，同一文件的硬链接只计一次。移除前会复核文件身份。',
          'Space Lens 支持任意目录选择、类型占比条、Top 大文件、多选清理与快捷书签；Project Purge 覆盖 SwiftPM / 现代前端 / Flutter / Zig',
        ],
      },
      {
        id: 'history',
        label: '审计与趋势',
        title: '累计释放审计时间线 + 空间增长与满盘预测',
        description:
          '忠实记录升级、清理、卸载与系统变更，展示历史累计释放统计与组合筛选裁剪；同时留存历史存储基线，提供交互式柱状时间轴、满盘预测与双基线区间对比。',
        image: 'screenshots/history.jpg',
        alt: '操作记录与磁盘空间增长趋势对比',
        bullets: [
          '交互式多基线容量时间轴计算日均消耗速率与满盘 ETA，支持任意两份历史基线区间对比与单条基线管理',
          '操作历史按类型/时间/释放空间组合筛选、防误触保留裁剪，并一键复制或导出 Markdown / JSON 审计报告',
          '历史文件损坏时保留原件。基线被其他窗口改动后，先刷新列表再删除。',
        ],
      },
      {
        id: 'settings',
        label: '体检与迁移',
        title: '全机健康体检、安全取证审计、默认应用与全栈换机',
        description:
          '内置全机健康体检可视化工作台（0–100 评分与历史趋势对比）、安全隐私取证与重复副本去重、任意扩展名/UTI/协议实时探测改绑，以及全栈 Mac 换机档案一键还原。',
        image: 'screenshots/settings.jpg',
        alt: '设置中心：安全策略、全机安全隐私审计、默认打开方式与换机迁移',
        bullets: [
          '磁盘容量或快照数据缺失时，体检会标注部分结果。趋势只比较两次都成功读取的项目。',
          '安全审计台新增应用签名/权限内联取证抽屉与重复 .app 副本安全去重；默认应用中心支持一键批量设代码编辑器与方案导入导出',
          '全栈 Mac 换机档案聚合 Brewfile、默认应用、自定义源与工具链差异，同时支持设置 Profile JSON 一键备份恢复',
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
      { name: 'APFS CoW & Snapshots', tag: '回滚 / 裁剪' },
      { name: 'Codesign & TCC Audit', tag: '安全取证' },
      { name: 'Universal Mach-O', tag: '批量瘦身' },
      { name: 'SwiftPM / Flutter / Zig', tag: '项目清理' },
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
        description: 'verify_guards.sh 强制校验代码边界、版本一致、clippy -D warnings 与 700+ 项自动化单元测试。',
        metric: '700+ Tests',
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
    subheading: '23 个子命令可在终端独立运行。按需筛选记录、查看清理预览或为自动巡检设置失败条件。',
    symlinkLabel: '创建软链加入 PATH（亦可在设置页一键复制）',
    copyLabel: '复制',
    copiedLabel: '已复制',
    categories: [
      { id: 'all', label: '全部 (23)' },
      { id: 'runtime', label: '内存与端口' },
      { id: 'inspect', label: '扫描与审计' },
      { id: 'clean', label: '清理与快照' },
      { id: 'migrate', label: '接管与换机' },
    ],
    commands: [
      {
        command: 'appcycle doctor --min-score 90 --markdown',
        category: 'inspect',
        description: '检查健康分。低于 90 分仍输出报告，退出码为非零。',
        sampleOutput: [
          '# AppCycle 全机健康体检报告',
          '- **健康评分**: **88/100** (良好)',
        ],
      },
      {
        command: 'appcycle history --search Xcode --reclaimed --limit 3',
        category: 'inspect',
        description: '在标题和详情中查找 Xcode，最多列出最近 3 条释放过空间的操作。',
        sampleOutput: [
          '操作记录 1 条 · 共释放 512.0 MB',
          '[清理] [2026-12-18 10:30] Xcode — 编译缓存 (-512.0 MB)',
        ],
      },
      {
        command: 'appcycle ps --sleep-blockers --search backup --markdown',
        category: 'runtime',
        description: '按进程名、类型或原因查找妨碍休眠的备份任务。',
        sampleOutput: [
          '# AppCycle 休眠拦截与电源断言审计报告',
          '- 阻止系统休眠: 0 | 阻止空闲休眠: 1 | 阻止息屏: 0',
        ],
      },
      {
        command: 'appcycle ports --exposed --markdown',
        category: 'runtime',
        description: '零 lsof 审计端口公网/回环暴露面、查杀单端口，或 --release-dev --yes 批量释放开发端口',
        sampleOutput: [
          'PROTO  PORT   EXPOSURE      PID    PROCESS   CWD',
          'TCP    3000   LAN 0.0.0.0   48219  node      /Users/dev/workspace/web-app',
          'Exposure Summary: 1 LAN exposed · 4 loopback only',
        ],
      },
      {
        command: 'appcycle apps --arch universal --sort size --markdown',
        category: 'inspect',
        description: '多维筛选盘点已安装应用（支持 --csv / --markdown），或 apps inspect <app> --security 深度检视',
        sampleOutput: [
          'APP              ARCH        SIZE       SOURCE     LAST USED',
          'Xcode            Universal   12.80 GB   App Store  2h ago',
          'Docker Desktop   Universal    2.14 GB   Homebrew   1d ago',
        ],
      },
      {
        command: 'appcycle clean --kind cache,orphan',
        category: 'clean',
        description: '预览缓存和孤立残留的清理范围与预计释放空间。',
        sampleOutput: [
          '安全预览模式 · 本次 18 项，预计释放 4.62 GB',
          '跳过运行中 2 项 · 拦截非法路径 0 项 · 策略跳过 1 项',
        ],
      },
      {
        command: 'appcycle slim --min-mb 20 --markdown',
        category: 'clean',
        description: '预估移除 Universal 应用中 Intel 分片可释放的空间。',
        sampleOutput: [
          '# AppCycle Universal 二进制瘦身预估报告',
          '- 已扫描应用：14 款',
          '- 可瘦身应用：12 款（受限应用 2 款）',
          '- Universal 总体积：6.40 GB · 预计可释放：1.92 GB',
        ],
      },
      {
        command: 'appcycle startup --btm --zombies --markdown',
        category: 'inspect',
        description: '审计 launchd 自启动项与 BTM 僵尸后台任务，支持安全启停用户级 LaunchAgent',
        sampleOutput: [
          'launchd: 19 enabled · 2 broken  |  BTM: 14 items (3 orphaned zombies)',
        ],
      },
      {
        command: 'appcycle toolchain --outdated --markdown',
        category: 'inspect',
        description: '离线盘点 9 大开发工具链生态、按生态查过期更新或 --apply --yes 安全批量升级',
        sampleOutput: [
          'ECOSYSTEM   INSTALLED   OUTDATED   STATUS',
          'rustup      1.85.0      1.86.0     Update available',
          'pnpm        10.5.2      10.6.1     Update available',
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
        command: 'appcycle updates --source homebrew --skip-running --markdown',
        category: 'inspect',
        description: '列出 Homebrew 更新，跳过运行中的应用，保留同名命令行工具。',
        sampleOutput: [
          '# AppCycle 待更新清单',
          '> 生成时间：2026-12-18 10:30 · 总计 3 项（Homebrew 3）',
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
        command: 'appcycle purge --days 14 --kind rust,node,swift --markdown',
        category: 'clean',
        description: '查看至少闲置 14 天的 Rust、Node 和 Swift 构建产物。',
        sampleOutput: [
          '# AppCycle — 开发者项目清理审计报告',
          '- **扫描根目录**: ~/Developer',
          '- **产物总计**: 9 (14.82 GB)',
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
        command: 'appcycle brew doctor --markdown',
        category: 'inspect',
        description: 'Homebrew 全景盘点、环境诊断（doctor）、服务清单、包详情、清理干跑与 Brewfile 导出',
        sampleOutput: [
          'Homebrew Doctor: Healthy (0 warnings) · 24 leaves · 38 casks · 4 services',
        ],
      },
      {
        command: 'appcycle extensions --orphans --json',
        category: 'inspect',
        description: '列出未匹配到宿主应用的扩展，可用 --search 进一步筛选。',
        sampleOutput: [
          '[]',
        ],
      },
      {
        command: 'appcycle space "~/Developer" --top-files 2',
        category: 'clean',
        description: '按实际磁盘占用列出开发目录中最大的两个文件。',
        sampleOutput: [
          '大文件排行 (2) · ~/Developer',
          '  -    4.20 GB  [镜像与压缩包]  Archives/build.dmg',
          '  -    2.00 GB  [音视频]  Demo.mov',
        ],
      },
      {
        command: 'appcycle rollbacks --app Paper --latest',
        category: 'clean',
        description: '按应用名或 Bundle ID 查询最近的回滚快照。',
        sampleOutput: [
          '  - Paper v2.1 (2026-12-18 10:30, 38.0 MB)  org.example.paper',
        ],
      },
      {
        command: 'appcycle defaults --query https://',
        category: 'migrate',
        description: '查看打开 HTTPS 链接的默认应用和可选浏览器。',
        sampleOutput: [
          'https:// → Safari (com.apple.Safari)',
          '候选应用 (1)',
          '  - Safari (com.apple.Safari)',
        ],
      },
      {
        command: 'appcycle large-files --kind ai-model --duplicates --markdown',
        category: 'clean',
        description: '查找重复的 AI 模型。筛选在数量限制之前生效。',
        sampleOutput: [
          '# AppCycle 大文件雷达清单',
          '- 当前命中文件数：6',
          '- 命中文件总占用：18.40 GB',
        ],
      },
      {
        command: 'appcycle snapshots --prune-keep 3 --markdown',
        category: 'clean',
        description: '预览保留最近 3 份快照时的清理范围，不删除快照。',
        sampleOutput: [
          '# APFS 本地快照审计清单',
          '- 根卷可用空间：58.40 GB',
          '- 快照总数：5 个',
          '## 保留策略预演摘要',
        ],
      },
      {
        command: 'appcycle trend',
        category: 'inspect',
        description: '对比最近保存的基线。首次使用可先运行 appcycle trend --record。',
        sampleOutput: [
          '空间趋势对比（基线 2026-12-23 09:00 UTC · 间隔 7 天）',
          '  可用空间变化: -4.20 GB | 托管应用变化: +2.85 GB | 可清理缓存变化: +1.10 GB',
        ],
      },
      {
        command: 'appcycle audit --fail-on high',
        category: 'inspect',
        description: '审计应用签名和公证状态，发现高风险项时返回非零退出码。',
        sampleOutput: [
          '安全与隐私审计完成：共审计 98 款应用（已公证 82 · 未签名/Ad-hoc 14 · 未公证 2 · 系统扩展 7 · 重复副本 0 组）',
          '高风险及以上共 1 项',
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
        appcycle: '内置 23 个子命令，可筛选和导出报告',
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
        desc: '执行全量守卫、cargo-deny 依赖审计、Clippy 与 700+ 项单元测试并编译安装至 /Applications/AppCycle.app。',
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
