//! CLI 帮助文案（从 `src/i18n/cli.rs` 拆出以保持单文件简洁）。

use crate::i18n::Locale;

pub fn help_text(version: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "\
AppCycle v{} — macOS 原生应用全生命周期管理 CLI

用法:
  appcycle                           启动图形界面
  appcycle scan [--json]             扫描本机应用、清理项与自启动状态
  appcycle updates [--source <all|homebrew|appstore|sparkle|toolchain>] [--toolchain] [--include-ignored] [--skip-running] [--apply --yes] [--json | --markdown]
                                     检测或按来源筛选可用更新，或安全批量升级 Homebrew/工具链（--apply 需加 --yes）
  appcycle adopt [--json]            检测可安全接管到 Homebrew 的手动应用
  appcycle purge [--days N] [--dir <PATH>] [--kind <KIND>] [--min-mb N] [--apply] [--yes] [--json | --markdown]
                                     扫描项目构建产物（支持按目录、生态、体积筛选；默认仅预览，加 --apply 清理；--days 0 或永久模式需加 --yes）
  appcycle export [brewfile|json]    导出换机 Brewfile 或完整应用清单 JSON
  appcycle apps [--search <q>] [--arch ...] [--source ...] [--running] [--min-mb N] [--unused-days N] [--sort ...] [--limit N] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]
                                     多维筛选盘点已安装应用，或深度检视单个应用元数据与安全配置
  appcycle brew [inventory | doctor [--strict] | services [--running | --stopped] | info <pkg> | cleanup [--dry-run] | autoremove | brewfile] [--json | --markdown]
                                     Homebrew 全景盘点、环境诊断、服务清单、包详情、清理预演与 Brewfile 导出
  appcycle extensions [--orphans] [--search <query>] [--json | --markdown]
                                     查询扩展与插件，--orphans 仅看未匹配宿主的项目。支持 system: 和 removable: 前缀
  appcycle space [PATH] [--top-files N] [--json | --markdown]
                                     查看目录占用（默认 ~），或列出目录树中物理占用最大的 N 个文件（1–100）
  appcycle rollbacks [--app <name-or-bundle-id>] [--latest] [--json | --markdown]
                                     按名称或 Bundle ID 精确查询回滚快照，--latest 每款应用只显示最新一份
  appcycle history [--kind <install|update|uninstall|clean|config>] [--search <query>] [--reclaimed] [--limit N] [--json | --markdown]
                                     搜索操作标题或详情，忽略大小写。--reclaimed 仅保留释放空间的记录，筛选后取最新 N 条
  appcycle defaults [--query <target>] [--json]
                                     查看常用默认应用，或查询扩展名、UTI、协议的默认应用与候选（如 .rs、public.json、ssh://）
  appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown] [--search <query>]
  appcycle ps --sleep-blockers [--actionable] [--limit N] [--json | --markdown] [--search <query>]
                                     按名称、PID、路径、Bundle ID 或启动标签筛选进程，子进程匹配时保留家族
                                     休眠断言可按进程名、PID、类型或原因筛选。先搜索再取前 N 项
  appcycle ports [PORT] [--exposed | --loopback] [--kill] [--force] [--json | --markdown]
  appcycle ports --release-dev --yes [--exposed | --loopback] [--force] [--json]
                                     零 lsof 审计端口暴露面、查杀单端口或安全批量释放开发端口
  appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--json | --markdown]
                                     扫描个人或自定义目录超大/陈旧/重复文件（默认 >= 100 MB）
  appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply --yes] [--json | --markdown]
                                     列出、创建 APFS 本地快照，或按保留策略预演与安全批量裁剪
  appcycle trend [--record] [--json] 对比历史磁盘空间增长趋势或记录当前基线
  appcycle audit [--duplicates-only | --fail-on <high|attention>] [--include-system] [--json]
                                     审计全机应用签名、公证、隐私权限与重复安装副本
                                     --fail-on high 遇高风险返回非零，attention 遇需关注或高风险返回非零
  appcycle doctor [--json | --markdown] [--strict] [--fail-on-warning] [--min-score N]
                                     全机体检，--strict 遇严重项返回非零，--fail-on-warning 遇警告或严重项返回非零
                                     --min-score N 指定最低健康分（0–100），低于 N 时返回非零
  appcycle clean [--kind ...] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]
                                     安全清理应用缓存、孤儿残留、安装包、Xcode 与 AI 模型缓存
  appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--apply --yes] [--json | --markdown]
                                     盘点并批量瘦身 Universal (arm64 + x86_64) 应用冗余 Intel 切片
  appcycle startup [--broken | --enabled | --disabled | --btm [--zombies]] [--json | --markdown]
  appcycle startup (--enable | --disable) <label> [--json]
                                     审计 launchd 自启动项与 BTM 后台任务，或安全启停用户级 LaunchAgent
  appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]
                                     离线盘点开发工具链生态、按生态检查过期更新或安全批量升级
  appcycle --version                 输出版本号",
            version
        ),
        Locale::En => format!(
            "\
AppCycle v{} — Native macOS App Lifecycle Management CLI

Usage:
  appcycle                           Launch the desktop app
  appcycle scan [--json]             Scan installed apps, cleanup items, and startup items
  appcycle updates [--source <all|homebrew|appstore|sparkle|toolchain>] [--toolchain] [--include-ignored] [--skip-running] [--apply --yes] [--json | --markdown]
                                     Check/filter updates by source, or safely batch-upgrade Homebrew/toolchains (--apply requires --yes)
  appcycle adopt [--json]            Find manually installed apps adoptable by Homebrew
  appcycle purge [--days N] [--dir <PATH>] [--kind <KIND>] [--min-mb N] [--apply] [--yes] [--json | --markdown]
                                     Scan stale build artifacts (filter by dir, kind, or size; dry-run by default; pass --apply to clean; --days 0 or permanent delete requires --yes)
  appcycle export [brewfile|json]    Export a migration Brewfile or full app inventory JSON
  appcycle apps [--search <q>] [--arch ...] [--source ...] [--running] [--min-mb N] [--unused-days N] [--sort ...] [--limit N] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]
                                     Filter/inventory installed apps, or deep-inspect app metadata and security
  appcycle brew [inventory | doctor [--strict] | services [--running | --stopped] | info <pkg> | cleanup [--dry-run] | autoremove | brewfile] [--json | --markdown]
                                     Homebrew inventory, doctor diagnostics, services, package info, cleanup/dry-run, and Brewfile
  appcycle extensions [--orphans] [--search <query>] [--json | --markdown]
                                     Search extensions and plugins. --orphans shows items without a matched host. Use system: or removable: to narrow results.
  appcycle space [PATH] [--top-files N] [--json | --markdown]
                                     Show directory usage (default ~) or the N largest files by allocated size in its tree (1–100)
  appcycle rollbacks [--app <name-or-bundle-id>] [--latest] [--json | --markdown]
                                     Match rollback snapshots by exact name or bundle ID. --latest shows the newest snapshot per app.
  appcycle history [--kind <install|update|uninstall|clean|config>] [--search <query>] [--reclaimed] [--limit N] [--json | --markdown]
                                     Search titles or details ignoring case. --reclaimed keeps records that freed space. Show the latest N matches.
  appcycle defaults [--query <target>] [--json]
                                     List default apps or query handlers for an extension, UTI or scheme (e.g. .rs, public.json, ssh://)
  appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown] [--search <query>]
  appcycle ps --sleep-blockers [--actionable] [--limit N] [--json | --markdown] [--search <query>]
                                     Match names, PIDs, paths, bundle IDs or startup labels. A matching process keeps its entire app family.
                                     Search sleep blockers by name, PID, type or reason. Limits apply after filtering.
  appcycle ports [PORT] [--exposed | --loopback] [--kill] [--force] [--json | --markdown]
  appcycle ports --release-dev --yes [--exposed | --loopback] [--force] [--json]
                                     Audit listening port exposure (no lsof), kill a port, or safely batch-release dev ports
  appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--json | --markdown]
                                     Scan personal or custom folders for large, stale, or duplicate files (default >= 100 MB)
  appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply --yes] [--json | --markdown]
                                     List/create local APFS snapshots, or dry-run and safely prune by retention policy
  appcycle trend [--record] [--json] Compare storage growth against baseline or record a baseline
  appcycle audit [--duplicates-only | --fail-on <high|attention>] [--include-system] [--json]
                                     Audit app signatures, notarization, entitlements, and duplicate installs
                                     --fail-on high fails on High Risk. Use attention to include Attention findings.
  appcycle doctor [--json | --markdown] [--strict] [--fail-on-warning] [--min-score N]
                                     Run system checks. --strict fails on critical findings, --fail-on-warning on warnings or worse
                                     --min-score N sets the minimum health score (0–100) and fails for scores below N
  appcycle clean [--kind ...] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]
                                     Safely clean app caches, orphans, installers, Xcode, and AI model caches
  appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--apply --yes] [--json | --markdown]
                                     Inspect and batch-thin redundant x86_64 slices from Universal apps
  appcycle startup [--broken | --enabled | --disabled | --btm [--zombies]] [--json | --markdown]
  appcycle startup (--enable | --disable) <label> [--json]
                                     Audit launchd startup items & BTM tasks, or safely toggle user LaunchAgents
  appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]
                                     Audit installed dev toolchains offline, check outdated tools, or safely batch-upgrade
  appcycle --version                 Print version",
            version
        ),
    }
}
