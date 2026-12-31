# AppCycle 自动进化账本 (Evolution Ledger)

<!-- LEDGER_STATE_START
{
  "branch": "auto-evolve/20261231",
  "base_branch": "dev",
  "started_at": "2026-12-31T20:18:17+08:00",
  "last_completed_round": 27,
  "delivered": [
    {
      "id": "history-audit-export-01",
      "slug": "history-audit-export",
      "title": "操作历史累计释放统计与 Markdown/JSON 审计导出",
      "commit_sha": "7236c9cfdadcb1facd82b985f50877ca888855d8",
      "gate": "guards+check.sh",
      "duration": "232.6s",
      "touches_ui": true,
      "summary": "完成票据 history-audit-export-01：加固 history.rs 原子防软链写入（0o600），新增 delta 解析、HistorySummary 历史累计释放统计、双语 Markdown/JSON 审计格式化及安全导出至 ~/Downloads；升级 history_page.rs 展示累计已释放统计与会话副文案、头部复制 Markdown/导出 JSON 按钮及单条摘要复制，并导出已校验的隔离 git bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "slimmer-dryrun-pure-macho-01",
      "slug": "slimmer-dryrun-pure-macho",
      "title": "Universal 二进制纯 Rust Mach-O Fat 解析与瘦身前空间预估",
      "commit_sha": "6c0314117b24f8c0b97aeca14e21f327b7aa32be",
      "gate": "guards+check.sh",
      "duration": "267.4s",
      "touches_ui": true,
      "summary": "完成 slimmer-dryrun-pure-macho-01：在 crates/appcycle-core/src/slimmer.rs 中实现纯 Rust Mach-O Fat32/Fat64 头解析（parse_fat_macho_reclaim_bytes、inspect_universal_macho_slice_bytes）并替换 /usr/bin/lipo -info 子进程探测，新增 SlimEstimate 与 estimate_universal_slim；在 src/views/reset_modal.rs 的 run_universal_slim 中支持确认弹窗打开后异步估算并按 app_id 校验原地刷新中英双语预估结果与前置拦截提示。已通过 fmt、verify_guards、workspace clippy 及核心/UI 单元测试并导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "system-doctor-cli-01",
      "slug": "system-doctor-cli",
      "title": "全机健康体检引擎与 `appcycle doctor` CLI",
      "commit_sha": "a8c5b5e86511252cbfc6c834b2fbb57ebe65e50f",
      "gate": "guards+check.sh",
      "duration": "694.9s",
      "touches_ui": false,
      "summary": "已完成单票 `system-doctor-cli-01`：在 `crates/appcycle-core/src/doctor.rs` 实现确定性全机健康评分与诊断引擎（`evaluate_doctor_report`、`run_system_doctor`、`render_doctor_markdown`），并在 `src/cli_doctor.rs`、`src/cli.rs` 与 `src/i18n/cli.rs` 接入 `appcycle doctor [--json] [--markdown] [--strict]` 中英双语 CLI。已通过 `verify_guards.sh`、`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets --no-deps -- -D warnings`、`appcycle-core` 6 项单测、`appcycle` 11 项 CLI 相关单测及 `doctor --json`/`--markdown` 实机冒烟，并提交导出验证 bundle。",
      "ui_qa_views": []
    },
    {
      "id": "default-apps-batch-export-01",
      "slug": "default-apps-batch-export",
      "title": "默认应用开发者类型扩展、一键批量设编辑器与方案导出",
      "commit_sha": "31931e43d1a9b172349ee19a89399d451d3dc34b",
      "gate": "guards+check.sh",
      "duration": "242.0s",
      "touches_ui": true,
      "summary": "完成单票 default-apps-batch-export-01：在 crates/appcycle-core/src/default_apps.rs 新增 yaml/xml/csv/shell/html/svg 6 个开发者与媒体 UTI 槽位及双语标签，实现 is_code_text_slot、common_code_editor_candidates、BatchDefaultResult/batch_set_code_editor、format_default_apps_markdown 与 0o600 原子拒软链 JSON 导出并补充 5 个单元测试；在 src/views/default_apps_view.rs 顶部增加复制方案 (MD) 与导出 JSON 按钮、新增异步批量设编辑器逻辑与快捷候选卡片；已完成提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "brew-hub-brewfile-uses-01",
      "slug": "brew-hub-brewfile-uses",
      "title": "Homebrew 控制台一键导出 Brewfile 与反向依赖洞察",
      "commit_sha": "e0d6402cd82a6e92a18cca84a644d8a3ff9c3e54",
      "gate": "guards+check.sh",
      "duration": "387.9s",
      "touches_ui": true,
      "summary": "已完成单票 brew-hub-brewfile-uses-01：在 crates/appcycle-core/src/brew_manage.rs 实现确定性 Brewfile 生成 (format_brewfile_from_inventory)、0o600 原子导出 (export_brewfile_to_dir / export_brewfile_to_downloads) 与 Formula 反向依赖解析/查询 (parse_brew_uses_output / inspect_brew_reverse_deps) 并补齐 4 项单元测试；在 src/views/brew_hub_extra.rs 与 src/views/brew_hub_view.rs 完成顶部「复制 Brewfile / 导出 Brewfile」与 Leaves 行尾「反查依赖 / Used By」双语交互接线。已通过 verify_guards.sh、cargo fmt --check、workspace clippy --no-deps -- -D warnings、brew_manage 4 项单测与 appcycle 35 项二进制单测，并提交至 3eb984b22264eef37f2744fc2b9e38c550247d1e 且导出验证 git bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "project-purge-modern-ecosystems-filter-01",
      "slug": "project-purge-modern-ecosystems-filter",
      "title": "开发者项目清理升级：SwiftPM / 现代前端 / Flutter / Zig 产物识别与按类型筛选全选",
      "commit_sha": "db6016538c98bd51a4f103ab9099bd1fa3ef02e5",
      "gate": "guards+check.sh",
      "duration": "218.1s",
      "touches_ui": true,
      "summary": "完成单票 project-purge-modern-ecosystems-filter-01：在 crates/appcycle-core/src/project_purge.rs 新增 SwiftBuild、ModernWebCache、DartTool、ZigBuild 识别与清单校验及 summarize_purge_by_kind / filter_purge_artifacts 纯函数；在 src/views/roadmap_state.rs 与 src/views/purge_view.rs 实现按类型筛选芯片（含占用聚合）、当前视图「全选当前 / 清空勾选」与中英双语文案，并导出已校验的隔离 bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "space-lens-custom-folder-export-01",
      "slug": "space-lens-custom-folder-export",
      "title": "空间透视升级：原生任意目录选择、上级导航与目录占用 Markdown 导出",
      "commit_sha": "b0e376d5470e243acab210ce90e57ee7d6768946",
      "gate": "guards+check.sh",
      "duration": "254.7s",
      "touches_ui": true,
      "summary": "已完成单票 space-lens-custom-folder-export-01：在 crates/appcycle-core/src/space_lens.rs（657 行）新增 parent_space_root、format_space_snapshot_markdown、export_space_snapshot_markdown_to_dir 与 export_space_snapshot_markdown（0o600 原子写入并拒绝符号链接目录/文件）及对应单测；在 src/views/space_lens_view.rs（668 行）接入原生目录选择、↑ 上级导航、当前根目录 Finder 定位、复制清单 (MD) 与导出 MD 按钮（中英双语对齐）。已完成 verify_guards.sh、cargo fmt、workspace clippy、space_lens 核心单测与 appcycle 二进制单测，并提交导出增量 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "runtime-ports-open-and-export-01",
      "slug": "runtime-ports-open-and-export",
      "title": "本地端口雷达「浏览器直达 + 报告导出」与托盘活跃端口快览",
      "commit_sha": "1ab3ee01cdcd65289200d696ec67703d42814420",
      "gate": "guards+check.sh",
      "duration": "276.2s",
      "touches_ui": true,
      "summary": "已完成单票 runtime-ports-open-and-export-01（commit 4e8d8e7fa7da9ef56e5873b906efb1c5bde5528a，已导出并校验 bundle）：1) 在 crates/appcycle-core/src/proc_ports.rs 实现 port_browser_url、format_ports_markdown、export_ports_json（0o600 原子防软链写盘）及 3 项单元测试，并在 runtime.rs 做 1 行最小重导出；2) 新建 src/views/runtime_ports_extra.rs 并接入 src/views/runtime_ports_orphans.rs，实现端口雷达顶部「复制 Markdown / 导出 JSON」与单行安全「打开」浏览器直达（/usr/bin/open + http/https 白名单校验）及单元测试；3) 在 src/views/tray_runtime_card.rs 与 src/views/tray_popover.rs 实现托盘活跃监听端口快览条（优先展示最多 3 个常见开发 TCP 端口芯片，点击直达端口雷达并自动填入端口过滤，右侧直达「端口雷达 →」）及排序/截断单测。所有文件均 ≤ 800 行，verify_guards、cargo fmt、workspace clippy --no-deps -- -D warnings 全部通过。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "apfs-snapshot-create-and-export-01",
      "slug": "apfs-snapshot-create-and-export",
      "title": "APFS 本地快照一键创建与 Markdown/JSON 审计导出",
      "commit_sha": "95d8c81a3a37299a8ed3ba1edca7dc542ffd84d4",
      "gate": "guards+check.sh",
      "duration": "286.5s",
      "touches_ui": true,
      "summary": "完成单票 apfs-snapshot-create-and-export-01：在 appcycle-core 中实现 parse_created_snapshot_date 与 create_local_apfs_snapshot，新增独立子模块 apfs_snapshots_report.rs 实现中英双语 Markdown 审计清单与 ~/Downloads 原子 0o600 JSON 导出及 ApfsSnapshotCreateOutput；在 GUI APFS 快照视图与 i18n 中新增「创建快照」「复制 Markdown」「导出 JSON」动作并记录 HistoryKind::Config 与 Toast；扩展 CLI `appcycle snapshots [--create] [--json]` 与帮助文案；全部改动严格限定于 owned_paths，所有文件 <= 800 行且生产代码零 unwrap/expect/panic!/xattr，已提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "updates-report-and-batch-toolchain-01",
      "slug": "updates-report-and-batch-toolchain",
      "title": "软件更新中心待更新报告导出与开发工具链批量升级",
      "commit_sha": "3b8d20984273785b7636b90c66c92159c900d0d2",
      "gate": "guards+check.sh",
      "duration": "383.7s",
      "touches_ui": true,
      "summary": "已完成 updates-report-and-batch-toolchain-01：新增 crates/appcycle-core/src/updates_report.rs（Markdown 分组报告、0o600 原子 JSON 导出、防注入与去重的工具链终端升级命令生成），在 src/views/updates_actions.rs 与 updates_page.rs 接入复制清单、导出 JSON、复制工具链命令及串行批量升级工具链能力，并完成 src/i18n/updates.rs 中英双语文案对齐；提交 commit 81544c25ca8a056d838ed78199497d239c91f8a6 并导出验证通过隔离 bundle。",
      "ui_qa_views": [
        "--nav updates"
      ]
    },
    {
      "id": "storage-trend-timeline-and-export-01",
      "slug": "storage-trend-timeline-and-export",
      "title": "空间趋势升级：交互式多基线容量柱状时间轴、单条基线删除与差异报告导出",
      "commit_sha": "c6e7186e1dc06b3741567337ca298b928d0739f2",
      "gate": "guards+check.sh",
      "duration": "909.0s",
      "touches_ui": true,
      "summary": "完成单票 `storage-trend-timeline-and-export-01`：新增核心子模块 `crates/appcycle-core/src/storage_trend_report.rs`（时间轴归一化 `build_timeline_points`、单条基线原子删除 `delete_baseline_from`/`delete_baseline_by_id`、中英 Markdown 差异报告 `format_storage_diff_markdown` 与 `0o600` 防软链原子导出 `export_storage_diff_json_to_dir`/`export_storage_diff_json_to_downloads` 及单元测试），升级 `src/i18n/storage_trend.rs` 中英双语文案与 `src/views/storage_trend_view.rs` 交互视图（头部「复制报告 (MD)」/「导出 JSON」按钮、`>= 2` 基线交互式容量柱状时间轴、选中基线胶囊 `×` 单条删除与智能回退），并通过仓库护栏、`cargo fmt --check`、工作区 `cargo clippy --no-deps`、定向单元测试与隔离 Git Bundle 导出验证。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "large-files-custom-folder-and-ai-radar-01",
      "slug": "large-files-custom-folder-and-ai-radar",
      "title": "大文件雷达升级：自定义目录扫描、AI 模型权重识别、陈旧文件筛选与 Markdown 清单导出",
      "commit_sha": "a30a05dae8133a4d69f7a1d71dd43b18f451cdd2",
      "gate": "guards+check.sh",
      "duration": "393.3s",
      "touches_ui": true,
      "summary": "端到端完成大文件雷达升级（custom folder / AI 模型权重识别 / 180天+陈旧筛选 / Markdown 复制与原子导出）：1) core 层 large_files.rs 新增 LargeFileKind::AiModel（覆盖 .gguf/.safetensors/.onnx/.ckpt/.pt/.pth/.mlmodel/.mlx/.ggml 及双语标签）与 scan_large_files_in_custom_dir（支持隐藏根目录如 ~/.ollama，拒绝不存在、非目录、符号链接与受保护路径）；2) 新增 large_files/report.rs 实现双语 Top 100 Markdown 格式化与防软链 0o600 原子导出至 ~/Downloads/AppCycle-LargeFiles-<stamp>.md；3) 桌面端 roadmap_state.rs、large_files_view.rs、large_files_view/actions.rs 与 i18n/large_files.rs 完成自定义目录选择/恢复默认、自定义范围删除越界约束、仅看陈旧 (180天+) 联动列表/删除/导出与双语文案；4) 通过 cargo fmt --all -- --check、verify_guards.sh、clippy --workspace --all-targets --no-deps -- -D warnings、appcycle-core large_files 定向单测（10 passed）与 appcycle bin large_files_view 单测（1 passed），并提交及导出验证 isolated bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "startup-launchd-plist-audit-and-export-01",
      "slug": "startup-launchd-plist-audit-and-export",
      "title": "launchd 自启动升级：plist 启动参数/触发规则解析复制与全量自启动审计报告导出",
      "commit_sha": "4472f69430ecb82741f175ebc8a7866140b67e60",
      "gate": "guards+check.sh",
      "duration": "529.8s",
      "touches_ui": true,
      "summary": "已完成单票 startup-launchd-plist-audit-and-export-01：新增 crates/appcycle-core/src/startup/audit.rs（纯 Rust 安全解析 XML/Binary .plist 启动命令、RunAtLoad/KeepAlive/StartInterval、目录/日志路径与可读 XML 片段，生成单条排障卡片及全量筛选视图 Markdown 审计报告并支持 0o600 原子防软链导出至 ~/Downloads）；新增 src/i18n/startup/audit.rs 与 src/views/startup_page/audit_actions.rs 并在 startup_page.rs 接入页头「复制报告 / 导出 Markdown / 刷新状态」及行尾「复制配置 / Copy Plist」按钮；全部 6 个定向单测（5 个 startup::audit + 1 个 i18n）、workspace clippy（0 警告）、cargo fmt 与 verify_guards.sh 均已通过，已提交并导出验证通过的隔离 git bundle。",
      "ui_qa_views": [
        "--nav startup"
      ]
    },
    {
      "id": "runtime-snapshot-report-and-cli-export-01",
      "slug": "runtime-snapshot-report-and-cli-export",
      "title": "运行监控内存与进程家族诊断报告导出及 `appcycle ps --markdown` CLI 支持",
      "commit_sha": "25aea3d02caa8f6c291b7bc8598487a414c0bd02",
      "gate": "guards+check.sh",
      "duration": "405.2s",
      "touches_ui": true,
      "summary": "完成运行监控内存与进程家族诊断报告导出及 `appcycle ps --markdown` CLI 支持：在 appcycle-core/src/runtime/report.rs 实现 RuntimeReportSummary、summarize_runtime_snapshot、format_runtime_markdown（含双语、内存/CPU 排序、仅孤儿模式及表格与控制符清洗）与 0o600 防软链原子 JSON 导出；在桌面端 runtime_page/report_actions.rs 与 runtime_page.rs 接入「复制诊断」和「导出 JSON」按钮（含操作历史与双语 Toast）；在 cli_runtime.rs 接入 `--markdown` 与 `--json` 互斥校验及单元测试。已提交 (0cf8bff5b3a3dde6f518aa0d252d6fe491570338) 并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "apps-inventory-report-and-diagnostics-01",
      "slug": "apps-inventory-report-and-diagnostics",
      "title": "应用管理升级：筛选清单 Markdown/CSV 资产导出与单应用排障诊断信息一键复制",
      "commit_sha": "7380542a72bc7b11e0d96bc6153dbde00835a942",
      "gate": "guards+check.sh",
      "duration": "548.9s",
      "touches_ui": true,
      "summary": "Completed ticket apps-inventory-report-and-diagnostics-01 via TDD: added crates/appcycle-core/src/scanner/report.rs (format_apps_inventory_markdown, format_apps_inventory_csv with RFC 4180 quoting and formula injection defense, export_apps_inventory_csv_to_dir/to_downloads with 0o600 atomic nofollow writes and symlink rejection, format_app_diagnostics_markdown with/without AppSecurityProfile), wired bilingual UI and actions in src/i18n/apps.rs, src/views/apps_page.rs, and src/views/app_detail_extra.rs. Verified cargo fmt --all -- --check, scripts/verify_guards.sh, workspace clippy --no-deps -- -D warnings, appcycle-core scanner::report (4/4) and full core suite (283/284, 1 unrelated worktree cwd test), --bin appcycle (40/40), and created/verified git bundle at /Users/jiabinfeng/.gemini/antigravity/brain/5bb40c99-564a-49d1-b097-dff91c287d23/scratch/bundles/apps-inventory-report-and-diagnostics-01.bundle.",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "core-test-stability-and-export-helpers-cleanup-01",
      "slug": "core-test-stability-and-export-helpers-cleanup",
      "title": "Core 单测稳定性修复、导出辅助函数收敛与 doctor.rs 拆分",
      "commit_sha": "f988d3aabc9202c4799a9c8b1b08600594ee2322",
      "gate": "guards+core-fmt+clippy+test",
      "duration": "247.5s",
      "touches_ui": false,
      "summary": "完成单票 core-test-stability-and-export-helpers-cleanup-01：修复 tests_runtime.rs 在隔离 worktree 下的 cwd 路径断言；将 doctor.rs 单元测试拆分为独立子模块 doctor/tests.rs（doctor.rs 降至 651 行）；在 fs_utils.rs 抽离 escape_markdown_cell、format_compact_local_timestamp、compact_local_timestamp_now 与 unique_export_path 并收敛 history.rs、default_apps.rs、space_lens.rs、large_files/report.rs 的重复实现，同时为 history.rs 与 default_apps.rs 接入同秒连续导出防覆写机制与单测；所有护栏、rustfmt、clippy 及 appcycle-core 298 项单测全绿，已提交并导出验证隔离 bundle。",
      "ui_qa_views": []
    },
    {
      "id": "extensions-orphan-audit-and-export-01",
      "slug": "extensions-orphan-audit-and-export",
      "title": "系统扩展中心未匹配宿主（孤儿扩展）一键快筛与安全审计报告导出",
      "commit_sha": "679578f7f6539b3f63fd005b231f296ad8379403",
      "gate": "guards+check.sh",
      "duration": "349.8s",
      "touches_ui": true,
      "summary": "已完成单票 extensions-orphan-audit-and-export-01：实现核心层扩展审计统计、语义查询（orphan:/孤儿:/system:/removable:）、中英双语 Markdown 审计报告生成（含孤儿优先警示与管道符/控制字符清洗）及 0o600 原子 JSON 导出；桌面端接入未匹配宿主一键快筛胶囊与复制清单/导出 JSON 工具栏按钮并记录 HistoryKind::Config 操作历史；完成 TDD 单元测试、clippy、fmt 与仓库护栏校验并导出隔离 git bundle。",
      "ui_qa_views": [
        "--nav startup"
      ]
    },
    {
      "id": "migration-diff-report-and-checklist-01",
      "slug": "migration-diff-report-and-checklist",
      "title": "换机迁移中心新旧机差异统计与 Markdown 换机待办清单导出",
      "commit_sha": "dd7a8ccc0eaf1a7fbca38ee62998caf92f8d9fed",
      "gate": "guards+check.sh",
      "duration": "374.7s",
      "touches_ui": true,
      "summary": "已完成单票 migration-diff-report-and-checklist-01：在 crates/appcycle-core/src/migration/report.rs 实现 MigrationDiffSummary、summarize_migration_diff、中英双语 Markdown 换机差异待办清单渲染 format_migration_diff_markdown（含控制字符/ANSI/Markdown/shell 危险字符净化与合法 Homebrew 包名校验）以及 0o600 原子拒软链导出 export_migration_diff_markdown_to_dir / export_migration_diff_markdown_to_downloads，并通过 migration.rs 重导出；在 src/views/migration_actions.rs 新增 copy_migration_diff_markdown_action 与 export_migration_diff_markdown_action（写入 HistoryKind::Config 历史与 Toast）；在 src/views/migration_modal.rs 导入差异区新增分类差异胶囊条及「复制差异清单 / Copy Diff」「导出 Markdown / Export MD」紧凑按钮。已通过 verify_guards.sh、cargo fmt --check、workspace clippy（零警告）、appcycle-core 定向测试 3/3 与 --bin appcycle 编译测试，并已提交导出至 verified bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "storage-trend-view-modularize-and-cleanup-01",
      "slug": "storage-trend-view-modularize-and-cleanup",
      "title": "storage_trend_view.rs 模块化拆分与行数红线加固",
      "commit_sha": "327b8d47820934f3a8790b9c201c5f3b6e02b10e",
      "gate": "guards+check.sh",
      "duration": "178.8s",
      "touches_ui": true,
      "summary": "完成 storage_trend_view.rs 模块化拆分与行数红线加固：将 render_trend_breakdown、render_delta_row、render_changes_card 及相关常量迁入 src/views/storage_trend_view/breakdown.rs（289 行），主模块 src/views/storage_trend_view.rs 降至 622 行并直接复用局部布局 helper，补充 3 项单元测试覆盖增长比例计算边界、高增长阈值与行数上限以及基线选择同步逻辑；verify_guards.sh、cargo fmt、locked clippy 与定向单元测试均通过，并已提交导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "startup-audit-modularize-and-calendar-trigger-01",
      "slug": "startup-audit-modularize-and-calendar-trigger",
      "title": "拆分 startup/audit.rs 测试子模块并补齐 StartCalendarInterval 日历触发摘要",
      "commit_sha": "79a523aa30c77271bb959756700a01df907ec644",
      "gate": "guards+core-fmt+clippy+test",
      "duration": "201.2s",
      "touches_ui": false,
      "summary": "已完成 startup-audit-modularize-and-calendar-trigger-01：将 crates/appcycle-core/src/startup/audit.rs 的单元测试拆至 crates/appcycle-core/src/startup/audit/tests.rs（587 行 / 405 行，均低于 800 行），并在 StartupPlistInspection、inspect_startup_plist 与 format_startup_plist_summary 中新增 StartCalendarInterval 解析（summarize_start_calendar_interval，支持单字典固定粒度顺序、额外标量字典序、数组最多 6 条与 (+N) 截断、空/非法值回退 None）及中英文排障卡片展示；已通过 verify_guards.sh、cargo fmt --check、appcycle-core clippy（0 warnings）与 cargo test --locked -p appcycle-core（303 passed），提交并导出校验隔离 bundle。",
      "ui_qa_views": []
    },
    {
      "id": "ui-cli-polish-slimmer-modal-brew-deps-and-help-01",
      "slug": "ui-cli-polish-slimmer-modal-brew-deps-and-help",
      "title": "UI/CLI 整理：瘦身弹窗联动禁用、Brew AutoDeps 反查依赖与 CLI ps --markdown 帮助补齐",
      "commit_sha": "865d90e9322cb3ce4865af7e6554c122e205fc31",
      "gate": "guards+check.sh",
      "duration": "135.9s",
      "touches_ui": true,
      "summary": "完成单票 ui-cli-polish-slimmer-modal-brew-deps-and-help-01：1) NativeConfirmModal 支持 confirm_disabled 禁用态，在 Universal 瘦身预估阻塞（blocked_reason）或无二进制（binary_count == 0）时同步置灰确认按钮并拦截点击与 Enter 提交；2) Homebrew AutoDeps 列表行尾接入带独立 id_prefix 与 whitespace_nowrap 的只读「反查依赖 / Used By」按钮；3) 补齐 src/i18n/cli.rs 中英文 help_text 的 appcycle ps [--markdown] 说明并新增单元测试；所有格式、护栏、clippy 与 46 项 bin 单元测试全部通过，已提交并导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav discover",
        "--nav apps"
      ]
    },
    {
      "id": "rollback-vault-center-and-prune-01",
      "slug": "rollback-vault-center-and-prune",
      "title": "回滚保险箱中心（History -> 回滚快照）：全机更新快照总览、一键回滚与过期快照批量清理",
      "commit_sha": "28c78d1e1823968487f03901822b9f877765f5bf",
      "gate": "guards+check.sh",
      "duration": "334.1s",
      "touches_ui": true,
      "summary": "完成回滚保险箱中心（History -> 回滚快照）端到端交付：在 appcycle-core::rollback::vault 实现全机回滚快照汇总、大小写不敏感孤儿识别、按时间降序筛选过期快照与批量清理执行器及单元测试；在桌面端接入 HistorySubTab::Rollbacks、RollbackVaultUiState、PruneRollbacks/RestoreRollbackVault 二次确认弹窗，以及双语回滚保险箱视图（3 张统计卡、批量清理、单条恢复/删除与空状态引导），通过 fmt、verify_guards、workspace clippy 与定向单测，并提交导出已验证的隔离 git bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "command-palette-power-actions-01",
      "slug": "command-palette-power-actions",
      "title": "全局命令面板 (`⌘K`) 极客进化：进程家族秒冻结/解冻、应用 Finder 定位与一键系统体检",
      "commit_sha": "1a95bc704c004b937464b0ddc062b585b0f3de07",
      "gate": "guards+check.sh",
      "duration": "317.5s",
      "touches_ui": true,
      "summary": "完成单票 command-palette-power-actions-01：拆分纯匹配与意图解析逻辑至 src/views/command_palette_actions.rs（732 行）并挂载为 command_palette.rs（716 行）内部子模块；实现 freeze/resume/reveal 前缀意图解析、受保护进程家族过滤、Finder 定位、后台系统体检并复制 Markdown 报告（RunDoctorCopyReport）及一键检查更新（CheckUpdatesNow），更新 ⌘K 输入占位符与底部单行语法提示。所有 guards、fmt、clippy（--no-deps -D warnings）及 7 项 command_palette 单元测试均已通过，隔离 bundle 已导出并校验。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "brew-services-diagnostics-and-logs-01",
      "slug": "brew-services-diagnostics-and-logs",
      "title": "Homebrew 后台服务 plist 诊断、尾部日志直览与诊断单复制",
      "commit_sha": "3ee92144255f551be38cce13dd53d518cf8cbb0e",
      "gate": "guards+check.sh",
      "duration": "252.3s",
      "touches_ui": true,
      "summary": "完成 Homebrew 后台服务 plist 诊断、尾部日志限流直览与 Markdown 诊断单复制：在 crates/appcycle-core/src/brew_manage/diagnostics.rs 实现安全 plist 解析（复用 plist_safe）、8 KiB / 40 行限流与拒绝符号链接/FIFO 的尾部日志读取、控制字符净化及双语 Markdown/控制台格式化；在 src/views/brew_hub_view/service_logs.rs 与 brew_hub_view.rs 接入「日志 / Logs」与「复制诊断 / Copy Diag」按钮、折叠控制台展开与双语 Toast；已通过 fmt、verify_guards、workspace clippy、appcycle-core 全量单测（315 passed）及 appcycle service_logs 定向单测（2 passed），并导出校验隔离 bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "updates-changelog-preview-and-restore-all-01",
      "slug": "updates-changelog-preview-and-restore-all",
      "title": "软件更新页变更说明展开预览、官方发布页直达与忽略规则批量恢复",
      "commit_sha": "2dfee1089f9dfcc29973a107612a9d784e9a0aee",
      "gate": "guards+check.sh",
      "duration": "286.3s",
      "touches_ui": true,
      "summary": "已完成单票 updates-changelog-preview-and-restore-all-01：新增 updates_report::notes 变更说明清洗、安全/破坏性提示识别、HTTPS 官方发布页推导与单条 Markdown 生成，新增 AppSettings::clear_all_ignored，完成软件更新页变更说明内联抽屉与已忽略更新面板汇总及全部恢复功能，并通过全部定向单测、workspace clippy、cargo fmt 与 verify_guards.sh，已提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav updates"
      ]
    },
    {
      "id": "cli-clean-automation-01",
      "slug": "cli-clean-automation",
      "title": "无头 CLI 安全清理子命令：`appcycle clean` 自动化预览、分类筛选与安全执行闭环",
      "commit_sha": "5d1df89dd0f40c1115db528f3aefec9b9bacecbf",
      "gate": "guards+check.sh",
      "duration": "337.4s",
      "touches_ui": false,
      "summary": "已完成单票 cli-clean-automation-01：在 crates/appcycle-core/src/cleanup/batch.rs 实现 CleanupPlanOptions、CleanupSkipReason、CleanupPlan、CleanupApplyReport、parse_cleanup_kind_token、build_cleanup_plan、execute_cleanup_plan 与 format_cleanup_plan_markdown，并在 cleanup.rs 重导出；在 src/cli_clean.rs 与 src/cli.rs 接入无头 CLI 子命令 `appcycle clean`（支持 --kind、--all、--limit、--apply、--yes、--json、--markdown 与安全护栏），所有护栏、clippy 与定向单测均通过并导出已校验的隔离 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "runtime-focus-freeze-and-process-inspector-01",
      "slug": "runtime-focus-freeze-and-process-inspector",
      "title": "运行监控「一键减负批量冻结」与子进程命令行/工作目录深度检视器",
      "commit_sha": "b6163a85a9ab504ed69e9338639b8d1d7684d93c",
      "gate": "guards+check.sh",
      "duration": "311.7s",
      "touches_ui": true,
      "summary": "完成运行监控「一键减负批量冻结」筛选引擎与子进程只读命令行/工作目录深度检视器：新增 crates/appcycle-core/src/runtime/inspector.rs（含 select_heavy_freeze_candidates、parse_ps_inspect_line、inspect_process_detail、format_process_inspect_markdown 及 4 项单元测试）并在 runtime.rs 导出；新增 src/views/runtime_page/focus_freeze.rs 并在 runtime_page.rs 工具栏及 runtime_family_row.rs 子进程明细行接入双语 UI 与 2 项单元测试；全部格式、护栏、clippy 及定向单元测试通过，并已提交导出至隔离 bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "large-files-duplicate-radar-01",
      "slug": "large-files-duplicate-radar",
      "title": "大文件雷达精确重复副本侦测与一键保留最新去重",
      "commit_sha": "ca3d7ebb6c89d2f50c0a1fc891b869af8e5c65b4",
      "gate": "guards+check.sh",
      "duration": "315.9s",
      "touches_ui": true,
      "summary": "完成大文件雷达精确重复副本侦测引擎与 UI 一键保留最新去重，通过全量 appcycle-core 单测、appcycle large_files 单测、全工作区 clippy 与仓库护栏检查，并导出已校验的隔离 bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "app-selective-reset-and-backup-01",
      "slug": "app-selective-reset-and-backup",
      "title": "应用精准分类重置与重置前配置一键备份",
      "commit_sha": "55f16fdedc43d043d9a212ce8048ec1b2d4a9ba5",
      "gate": "guards+check.sh",
      "duration": "579.5s",
      "touches_ui": true,
      "summary": "Implemented selective per-category app reset and pre-reset configuration backup across appcycle-core and GPUI UI, with background execution and unit tests, committed as 61c7dcca97baf764e8ce46e1a9161233123fe784 and exported to a verified git bundle.",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "btm-audit-report-and-zombie-batch-clean-01",
      "slug": "btm-audit-report-and-zombie-batch-clean",
      "title": "macOS 后台任务（BTM）审计报告导出与可直管僵尸项一键批量清理",
      "commit_sha": "6f506822e6328f30384f8314035a8da7c70fb7cf",
      "gate": "guards+check.sh",
      "duration": "215.1s",
      "touches_ui": true,
      "summary": "完成单票 btm-audit-report-and-zombie-batch-clean-01：新增 core 层 BTM 审计统计/用户态安全僵尸筛选/双语 Markdown 报告/0o600 原子 JSON 导出模块，并在 UI 层 btm_actions 与 btm_view 接入「清理僵尸 (N)」「复制审计」「导出 JSON」工具栏按钮与批量清理执行逻辑，通过 fmt、guards、workspace clippy、appcycle-core 全量单测（335 passed）与 appcycle btm_actions 单测（1 passed），已提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav startup"
      ]
    },
    {
      "id": "universal-batch-slimmer-and-cli-01",
      "slug": "universal-batch-slimmer-and-cli",
      "title": "全机 Universal 二进制批量瘦身引擎与 `appcycle slim` 无头 CLI",
      "commit_sha": "ac5de7637380f06835ef8b094fc02941f04e02a4",
      "gate": "guards+check.sh",
      "duration": "298.6s",
      "touches_ui": false,
      "summary": "已完成票据 universal-batch-slimmer-and-cli-01：在 crates/appcycle-core/src/slimmer/batch.rs 落地全机 Universal 二进制批量扫描与安全瘦身引擎（scan_universal_apps、format_slim_report_markdown、slim_apps_batch），在 src/cli_slim.rs 实现 appcycle slim 无头 CLI 并挂载至 src/cli.rs，同步补全 src/i18n/cli.rs 中 appcycle clean 与 appcycle slim 的中英文帮助文案；通过 verify_guards.sh、cargo fmt --all -- --check、workspace clippy (--no-deps -D warnings) 及 appcycle-core slimmer（7/7）与 appcycle cli（19/19）定向测试，已提交并导出验证 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "tray-popover-freeze-and-quick-ops-01",
      "slug": "tray-popover-freeze-and-quick-ops",
      "title": "菜单栏托盘浮窗极客控台升级：高占应用秒冻结/解冻与端口保鲜",
      "commit_sha": "7dfaa67a6a5ba9f084ed2bbbeb67ed2d3932b4de",
      "gate": "guards+check.sh",
      "duration": "222.8s",
      "touches_ui": true,
      "summary": "完成单票 tray-popover-freeze-and-quick-ops-01：在 src/views/tray_runtime_card.rs 与 src/views/tray_popover.rs 中实现高占应用秒冻结/解冻胶囊按钮（冻结/解冻 / Freeze/Thaw）及已冻结态标识、全部解冻 (N) / Thaw All (N) 快捷入口、浮窗创建/重获焦点时的监听端口按需保鲜（ensure_popover_ports_fresh + should_request_popover_port_scan），并完成纯函数与中英文文案单元测试、护栏、Clippy 与隔离 Git Bundle 导出校验。",
      "ui_qa_views": [
        "--nav runtime",
        "--nav apps"
      ]
    },
    {
      "id": "settings-profile-backup-and-restore-01",
      "slug": "settings-profile-backup-and-restore",
      "title": "配置中心一键导出/导入配置档案（Profile JSON）与安全校验闭环",
      "commit_sha": "f3c22ff8c58428eacc22ae394bb8ff29f8d9ed7f",
      "gate": "guards+check.sh",
      "duration": "339.6s",
      "touches_ui": true,
      "summary": "完成配置中心一键导出/导入配置档案（Profile JSON）与安全校验闭环：在 appcycle-core 实现版本化 SettingsProfileArchive 与 SettingsProfileImportResult、0o600 原子拒软链导出（含 Downloads 防同秒覆写导出）、兼容版本化与裸 AppSettings JSON 的安全解析清洗（拒高版本 schema_version、拒软链与 >1 MiB 文件、过滤 .. 与空白并去重小写、超长裁剪与数值/快捷键钳位），并在设置页新增中英文配置档案备份与恢复卡片（导出配置、导入配置完整应用同步与持久化、Finder 定位配置文件）。已通过 cargo fmt、verify_guards.sh、workspace clippy、appcycle-core 全量 348 个单测与 appcycle 二进制 settings_profile 单测，并生成已校验的隔离 git bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "cleanup-item-peek-and-report-01",
      "slug": "cleanup-item-peek-and-report",
      "title": "系统清理页升级：清理项内联目录透视（Peek）与 Markdown 审计清单导出",
      "commit_sha": "d281469f756397703206d8bf04ae2c70cdffa553",
      "gate": "guards+check.sh",
      "duration": "205.1s",
      "touches_ui": true,
      "summary": "已完成单票 cleanup-item-peek-and-report-01（系统清理页清理项内联目录透视 Peek 与 Markdown 审计清单导出）：1）在 crates/appcycle-core/src/cleanup/inspect.rs 实现只读目录透视（peek_cleanup_target / peek_cleanup_path，使用 symlink_metadata 不跟随符号链接，上限 512 直接子项与 8000 条目体积统计，按体积降序取 Top N 并计算占比）及双语 Markdown 审计报告生成（format_cleanup_report_markdown，含顶部汇总、CleanupKind 分类统计表与按体积降序明细表），并在 cleanup.rs 重导出；2）在 src/views/cleanup_page/peek_drawer.rs 基于 thread_local RefCell 管理展开/加载/缓存状态，实现顶部「复制清单 / Copy Report」按钮、行尾「检视 / Peek」（收起 / Hide）+「定位 / Reveal」按钮组与异步内联目录透视抽屉（含加载态、Refresh、截断提示、Top-8 子项占比条与点击 Finder 定位），并将 cleanup_page.rs 行数控制为 774 行；3）已通过 verify_guards.sh、cargo fmt --all -- --check、workspace clippy (--no-deps -D warnings)、appcycle-core cleanup 全部 28 项测试与 --bin appcycle 全部 79 项测试，并导出且验证 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "discover-batch-install-queue-01",
      "slug": "discover-batch-install-queue",
      "title": "应用发现页装机勾选清单：批量静默安装队列与一键复制 Brewfile",
      "commit_sha": "1bba3504b53d0529e5ba3820d749cec80241fdb3",
      "gate": "guards+check.sh",
      "duration": "227.8s",
      "touches_ui": true,
      "summary": "完成应用发现页装机勾选清单（discover-batch-install-queue-01）：在 crates/appcycle-core/src/discover/queue.rs 实现安全 token 校验、可批量安装判定、队列摘要统计、Brewfile 生成与条目还原；在 src/views/roadmap_state.rs 挂载 DiscoverQueueState；在 src/views/discover_page.rs 与 src/views/discover_page/batch_queue.rs 实现跨搜索词卡片勾选、底部装机清单栏（清空、复制 Brewfile、串行静默批量安装、实时进度条与随时取消），通过 cargo fmt、scripts/verify_guards.sh、workspace clippy 及全部相关单元测试并导出已校验的隔离 git bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "brew-formula-pin-and-info-01",
      "slug": "brew-formula-pin-and-info",
      "title": "Homebrew 控制台升级：Formula 版本锁定（Pin/Unpin）与包元数据/Caveats 深度检视器",
      "commit_sha": "cf0c67f355f9b3c6f3e54a2e7e0d2dba12ca8361",
      "gate": "guards+check.sh",
      "duration": "748.4s",
      "touches_ui": true,
      "summary": "已完成单票 brew-formula-pin-and-info-01 的 TDD 端到端交付：1) Core 层在 crates/appcycle-core/src/brew_manage/pin_info.rs 实现 BrewPackageInfo、parse_pinned_formulas、is_formula_pinned、pin_brew_formula、unpin_brew_formula、parse_brew_info_v2_json、inspect_brew_package_info 与 format_brew_package_info_markdown，并在 brew_manage.rs 为 BrewInventory 增加 #[serde(default)] pinned_formulas 与并发 brew list --pinned 采集；2) UI 层在 src/views/brew_hub_view/pin_info.rs 实现「仅看已锁定 (N)」快筛胶囊、已锁定琥珀徽章、Leaves/AutoDeps 行尾「详情 / 锁定·解锁」与 Casks 行尾「详情」按钮，以及列表顶部可关闭内联包详情与琥珀色 Caveats 检视卡片（支持安全 https/http 主页跳转与 Markdown 剪贴板复制）；3) 已通过 verify_guards.sh、cargo fmt --all -- --check、workspace clippy (-D warnings)、appcycle-core (352 passed) 与 appcycle (75 passed) 全量单测，并提交 c0eb0cb67d4eb29d3eebb61f7ab156a124e00dde 且导出验证 git bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "cli-startup-and-btm-audit-01",
      "slug": "cli-startup-and-btm-audit",
      "title": "无头 CLI 自启动与后台任务审计：appcycle startup 筛选、安全启停与报告导出",
      "commit_sha": "96dd9160e6c0ff99277155170a61789035f9501c",
      "gate": "guards+check.sh",
      "duration": "425.4s",
      "touches_ui": false,
      "summary": "已完成单票 `cli-startup-and-btm-audit-01`（`appcycle startup` 无头 CLI 自启动与 BTM 后台任务审计、报告导出及安全启停）：新建 `src/cli_startup.rs`（732 行）实现参数校验与互斥拦截、`launchd` 列表/筛选/`--json`/`--markdown`、`--btm [--zombies]` 审计输出、以及仅限非 Apple 用户级 `LaunchAgent` 的幂等 `--enable`/`--disable` 安全启停，并在 `src/cli.rs`（703 行）与 `src/i18n/cli.rs`（714 行）完成分发、帮助文档与测试接线。已通过 `verify_guards.sh`、`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets --no-deps -- -D warnings` 及 `cargo test --locked --bin appcycle cli`（24 passed），已提交并导出校验通过的增量 bundle（`cli-startup-and-btm-audit-01.bundle`）。",
      "ui_qa_views": []
    },
    {
      "id": "app-bundle-anatomy-lens-01",
      "slug": "app-bundle-anatomy-lens",
      "title": "应用包深度透视：.app 内部体积解剖、运行框架/Electron 版本识别与包结构报告",
      "commit_sha": "3a2676345df7c25e30bc05b3744cfe9b46c762de",
      "gate": "guards+check.sh",
      "duration": "441.7s",
      "touches_ui": true,
      "summary": "Implemented app-bundle-anatomy-lens-01 using TDD: added pure-Rust read-only .app bundle anatomy inspection and runtime framework detection (Electron with Info.plist version extraction, Tauri, MacCatalyst, Qt, JVM, Python, Native), symlink-safe bounded traversal, section breakdown, top heavy entries, .lproj localization summary, bilingual Markdown report formatting, and an expandable on-demand Bundle Anatomy UI card in app detail view with copy report, reveal Contents in Finder, and rescan actions. Committed and exported verified git bundle.",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "reset-backup-vault-and-restore-01",
      "slug": "reset-backup-vault-and-restore",
      "title": "应用重置备份保险箱与一键原子还原（History → 回滚快照双保险箱）",
      "commit_sha": "0825835ea3e07c471d799949a73682ac7793bfe6",
      "gate": "guards+check.sh",
      "duration": "1487.9s",
      "touches_ui": true,
      "summary": "完成单票 reset-backup-vault-and-restore-01：在 Core 层新增 residuals::backup_vault 实现重置备份扫描、统计汇总、安全原子还原与目录删除，并在 UI 层 History -> 回滚快照 顶部升级为双保险箱分段视图（应用版本快照 / 重置配置备份），支持 KPI 汇总、内联二次确认、Finder 定位、双语提示及 History/释放空间联动；已完成 guards、fmt、workspace clippy 与 core/bin 单测并导出隔离 git bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "universal-batch-slimmer-ui-01",
      "slug": "universal-batch-slimmer-ui",
      "title": "全机 Universal 二进制批量瘦身工作台（Cleanup -> 二进制瘦身）",
      "commit_sha": "cb8b18d5c6880297034850e7b18e608d75de39da",
      "gate": "guards+check.sh",
      "duration": "464.3s",
      "touches_ui": true,
      "summary": "端到端交付 Cleanup -> 二进制瘦身（Universal 二进制批量瘦身工作台）：在 appcycle-core 补齐 Markdown 报告 0o600 原子防重名导出与单元测试；扩展 CleanupSubTab::UniversalSlim 与 UniversalSlimUiState；新建 universal_slim_view（含 actions/list 子模块，实现后台扫描、两段式安全确认批量瘦身、实时进度与取消、操作历史与空间刷新、Markdown 复制/导出、双语 UI 与单元测试）；完成 mod.rs/cleanup_page.rs/purge_view.rs 接线并通过 fmt、verify_guards.sh、workspace clippy 与定向单测，已提交并导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "runtime-orphans-triage-and-report-01",
      "slug": "runtime-orphans-triage-and-report",
      "title": "运行监控孤儿/暗桩进程智能分流、一键批量清理与审计导出",
      "commit_sha": "4f1df454a04ac148cffaeaa8b6eebb7f592fc3db",
      "gate": "guards+check.sh",
      "duration": "488.0s",
      "touches_ui": true,
      "summary": "完成单票 runtime-orphans-triage-and-report-01：在 crates/appcycle-core/src/runtime/orphans_audit.rs 实现孤儿与后台暗桩进程分类筛选（支持名称/路径/PID/启动项标签）、汇总指标、严格安全批量白名单（仅非受保护且 pid > 1 的 UninstalledResidual）、防注入双语 Markdown 审计格式化与 0o600 原子 JSON 导出；在 src/views/runtime_orphans_extra.rs 实现类别胶囊筛选栏、内存摘要、复制审计/导出 JSON 与两段式安全批量清理工具栏并接入 src/views/runtime_ports_orphans.rs。已通过 cargo fmt --all -- --check、scripts/verify_guards.sh、workspace clippy（--no-deps -D warnings）、appcycle-core orphans_audit（4/4）与 --bin appcycle（95/95）单测，并提交导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "default-apps-plan-import-and-restore-01",
      "slug": "default-apps-plan-import-and-restore",
      "title": "默认应用中心升级：方案 JSON 导入、差异预览与一键批量还原",
      "commit_sha": "9b5070396826d952f73ba88972a0d7f5ca1caa51",
      "gate": "guards+check.sh",
      "duration": "232.4s",
      "touches_ui": true,
      "summary": "完成 default-apps-plan-import-and-restore-01：在 appcycle-core/default_apps/plan_import.rs 实现安全 JSON 读取（拒软链/O_NOFOLLOW/<=2MiB/<=128 槽位/is_valid_bundle_id 校验）、五态差异规划引擎与仅对 WillChange 项执行的批量还原函数；在 src/views/default_apps_view/plan_import_ui.rs 与 default_apps_view.rs 新增页头「导入方案 / Import Plan」按钮、内联差异预览卡片、一键应用与 HistoryKind::Config/Toast 闭环。全部定向单测、clippy、fmt 与 verify_guards 均通过，并已提交导出至隔离 bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "space-lens-breakdown-and-top-files-01",
      "slug": "space-lens-breakdown-and-top-files",
      "title": "空间透视升级：目录类型占比条、智能筛选与当前目录 Top 大文件透视",
      "commit_sha": "c289a1b52c59ff27647b43b146e8158bc472fda2",
      "gate": "guards+check.sh",
      "duration": "319.0s",
      "touches_ui": true,
      "summary": "完成 space-lens-breakdown-and-top-files-01：新增 crates/appcycle-core/src/space_lens/breakdown.rs（SpaceEntryFilter、filter_space_entries、SpaceCategory、analyze_space_breakdown 及严格有界且跳过软链的 scan_dir_top_files 与 5 项核心单元测试），并在 crates/appcycle-core/src/space_lens.rs 导出；新增 src/views/space_lens_view/breakdown_ui.rs（OnceLock<Mutex<SpaceLensExtraUiState>> 托管筛选与按目录绑定的异步 Top 10 大文件抽屉、类型构成堆叠色条+图例、智能筛选胶囊栏及单元测试），并在 src/views/space_lens_view.rs 接线挂载。已通过 cargo fmt --all -- --check、scripts/verify_guards.sh、clippy --locked --workspace --all-targets --no-deps -- -D warnings、appcycle-core space_lens (9/9) 与 appcycle breakdown_ui (1/1) 测试，提交 da84287ed22b05d7c1b78f7595b1a8b347011472 并导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "apps-bulk-select-and-batch-uninstall-01",
      "slug": "apps-bulk-select-and-batch-uninstall",
      "title": "应用管理页多选模式：批量安全卸载队列与选中清单导出",
      "commit_sha": "b8ffd783c5919a41ddb6c1f19bb0b60b58fe03d0",
      "gate": "guards+check.sh",
      "duration": "626.8s",
      "touches_ui": true,
      "summary": "已完成应用管理页多选模式与批量安全卸载队列及选中清单导出端到端实现：在 crates/appcycle-core/src/batch_uninstall.rs 实现受保护/系统应用拦截、保留应用共享残留保护、跨选中应用残留去重、Markdown 资产清单导出与隔离 tempdir 真实批量移除执行引擎；在 src/views/apps_page/bulk_ops.rs、src/views/apps_page.rs 和 src/views/apps_list.rs 完成多选开关、行首复选框与锁定态、批量操作条、二次确认覆层弹窗及异步执行后状态同步。所有仓库护栏、fmt、workspace clippy、appcycle-core 全部 382 项单测及 appcycle bulk_ops 定向单测均通过，并已提交导出至已验证的 git bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "apfs-snapshots-retention-prune-01",
      "slug": "apfs-snapshots-retention-prune",
      "title": "APFS 本地快照保留策略批量裁剪工作台",
      "commit_sha": "575bc51bb8ae305329bca856380af5f4c958e254",
      "gate": "guards+check.sh",
      "duration": "279.3s",
      "touches_ui": true,
      "summary": "已完成单票 apfs-snapshots-retention-prune-01（APFS 本地快照保留策略批量裁剪工作台）：在 appcycle-core 新增 retention 子模块实现确定性裁剪规划、最新 1 份保底护栏、串行批量删除与双语摘要，并在桌面 UI apfs_snapshots_view 新增智能保留裁剪工作台与内联二次确认、历史审计及 Toast 反馈；所有护栏、fmt、workspace clippy 与定向单元测试均已通过，已提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "project-purge-sort-search-and-report-01",
      "slug": "project-purge-sort-search-and-report",
      "title": "开发者项目清理多维排序、陈旧智选与审计导出",
      "commit_sha": "0fd26dff0c24d0580bafc6e8f9020594d028779e",
      "gate": "guards+check.sh",
      "duration": "248.2s",
      "touches_ui": true,
      "summary": "完成开发者项目清理（Project Purge）多维排序、零重扫陈旧智选与审计导出：1) 在 crates/appcycle-core/src/project_purge/report.rs 实现 PurgeSortMode（SizeDesc / StaleDesc / NameAsc）、sort_purge_groups、select_stale_purge_artifacts、format_purge_markdown（含 escape_markdown_cell 表格转义）及 0o600 防同秒覆写/拒软链的 export_purge_json_to_dir / export_purge_json_to_downloads，并附带完整单元测试；2) 在 src/views/purge_view/extra.rs 通过 OnceLock<Mutex<PurgeSortMode>> 持久化排序状态，提供带 whitespace_nowrap() 的排序胶囊、智选陈旧 ≥30天、复制报告与导出 JSON（记录 HistoryKind::Config）工具条，并最小化接线至 src/views/purge_view.rs；3) 全项 fmt、verify_guards.sh、workspace clippy（--no-deps -D warnings）及定向单测（appcycle-core project_purge 7/7、appcycle purge 2/2）全部通过，并已提交导出至 project-purge-sort-search-and-report-01.bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "cli-toolchain-audit-and-upgrade-01",
      "slug": "cli-toolchain-audit-and-upgrade",
      "title": "无头 CLI 开发工具链盘点与安全批量升级：`appcycle toolchain`",
      "commit_sha": "337dbbac0b6e06fb92c8461742a72ecad723c67a",
      "gate": "guards+check.sh",
      "duration": "412.1s",
      "touches_ui": false,
      "summary": "完成单票 cli-toolchain-audit-and-upgrade-01：在 crates/appcycle-core/src/toolchain/report.rs 实现开发工具链盘点摘要、9 大生态名称规范化与精确前缀过滤、双语 Markdown 报告生成与安全批量升级执行器，并在 crates/appcycle-core/src/toolchain.rs 导出；在 src/cli_toolchain.rs、src/cli.rs 与 src/i18n/cli.rs 接入 `appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]` 子命令与双语帮助说明；完成格式、守卫、clippy 及核心/二进制定向单测并导出隔离 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "brew-hub-doctor-and-health-01",
      "slug": "brew-hub-doctor-and-health",
      "title": "Homebrew 控制台原生 brew doctor 健康诊断与修复建议",
      "commit_sha": "ad17e8c2ee6d12985d4e635215ede2c51faeaf04",
      "gate": "guards+check.sh",
      "duration": "272.0s",
      "touches_ui": true,
      "summary": "已完成 Homebrew 控制台原生 brew doctor 健康诊断引擎与内联诊断卡片（brew-hub-doctor-and-health-01）：在 crates/appcycle-core/src/brew_manage/doctor.rs 实现超时受控执行、Warning 分段解析、6 类告警识别、白名单安全修复命令提取及双语 Markdown 报告生成；在 src/views/brew_hub_view/doctor_ui.rs 实现「环境诊断 / Brew Doctor」按钮、异步诊断触发、可折叠内联诊断卡片（健康徽标、告警分类胶囊、建议命令一键复制、报告复制、HistoryKind::Config 记录与 Toast 提示）；全部护栏、fmt、workspace clippy 及定向单元测试均已通过，并已提交导出隔离 bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "adopt-center-filter-and-brewfile-01",
      "slug": "adopt-center-filter-and-brewfile",
      "title": "Homebrew 纳管中心策略筛选与 Cask Brewfile 一键导出",
      "commit_sha": "4bc92083e80a35715df7c1de268407b93ba5d570",
      "gate": "guards+check.sh",
      "duration": "301.3s",
      "touches_ui": true,
      "summary": "按 TDD 完成 Homebrew 纳管中心策略筛选、风险数量透视及 Brewfile / CLI / Markdown 一键导出功能：在 crates/appcycle-core/src/adopt/plan.rs 实现 AdoptStrategyFilter、AdoptPlanSummary、summarize_adopt_candidates、matches_adopt_filter 与安全导出格式化函数（含 is_valid_cask_token 校验、升序去重与 escape_markdown_cell 转义）；在 src/views/adopt_modal/plan_ui.rs 与 src/views/adopt_modal.rs 实现模块局部 AtomicU8 筛选状态、4 枚带计数策略胶囊、运行中计数标签、空态重置与 3 枚导出按钮（支持已勾选优先/当前视图回退作用域及双语 Toast），并导出验证通过的隔离 Git Bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "runtime-ports-exposure-and-batch-release-01",
      "slug": "runtime-ports-exposure-and-batch-release",
      "title": "本地端口雷达安全暴露审计与开发端口一键批量释放",
      "commit_sha": "7b43871857b93a2b4b2d893659168d15814d7ee6",
      "gate": "guards+check.sh",
      "duration": "388.0s",
      "touches_ui": true,
      "summary": "已完成 runtime-ports-exposure-and-batch-release-01 端到端交付：1) 在 crates/appcycle-core/src/runtime/ports_exposure.rs 实现暴露面分级 (classify_port_exposure)、汇总 (summarize_port_exposures)、筛选 (filter_ports_by_exposure)、去重安全的批量释放目标提取 (select_batch_release_targets) 及 lsof 命令生成 (format_port_lsof_command) 与全套单测；2) 在 src/views/runtime_ports_extra.rs 与 src/views/runtime_ports_orphans.rs 接入暴露面筛选胶囊（存在全网暴露时高亮 warning）、语义暴露徽章、单行 lsof 剪贴板按钮、与过滤口径一致的导出过滤，以及 5 秒两段武装确认的优雅 SIGTERM 批量释放与自动刷新；3) 通过 cargo fmt、verify_guards.sh、workspace clippy、appcycle-core 全量单测 (417 passed) 与 appcycle runtime_ports 定向单测 (7 passed)，并完成提交与 bundle 导出校验。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "history-filter-and-retention-prune-01",
      "slug": "history-filter-and-retention-prune",
      "title": "操作历史中心组合筛选与安全保留裁剪",
      "commit_sha": "e4c2e091f742d1b5fad0361faf47f5a571668c34",
      "gate": "guards+check.sh",
      "duration": "349.1s",
      "touches_ui": true,
      "summary": "完成单票 history-filter-and-retention-prune-01：在 crates/appcycle-core/src/history/query.rs 实现类型/释放空间/时间范围（今天/近两天/更早，兼容中英文相对标签与 YYYY-MM-DD / MM-DD 绝对日期）组合筛选与分层保留裁剪引擎；在 src/views/history_page/query_bar.rs 与 src/views/history_page.rs 完成二级筛选栏、导出数据源统一、空态一键重置以及 5 秒两段确认（仅留近 30/50 条与清空记录防误触）；通过 verify_guards.sh、cargo fmt --check、workspace clippy (--no-deps -D warnings) 与 appcycle/appcycle-core 单元测试，并导出已验证的隔离 git bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "updates-selective-batch-and-skip-running-01",
      "slug": "updates-selective-batch-and-skip-running",
      "title": "软件更新中心多选定向批量升级与跳过运行中应用",
      "commit_sha": "b1c1a77cdfeaf8f6a7eead5ce50a474e7bc99e20",
      "gate": "guards+check.sh",
      "duration": "491.9s",
      "touches_ui": true,
      "summary": "已完成单票 updates-selective-batch-and-skip-running-01：在 crates/appcycle-core/src/updates_report/plan.rs 实现稳定勾选键、运行中应用匹配（优先 bundle_id、其次同源忽略大小写名称、工具链返回 false）、批升级资格判定、build_selective_upgrade_plan 与 collect_safe_selectable_keys 并补充 7 项核心单测；在 src/views/updates_page/batch_bar.rs 与 src/views/updates_page.rs 实现「跳过运行中」与「多选」胶囊、卡片左侧原生 checkbox 与运行中徽标、顶部批量工具条（勾选安全可升级、串行升级选中、批量忽略选中、清空），并已提交（6ba647522868ac0e40603abb6c03d923e25f802e）及导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav updates"
      ]
    },
    {
      "id": "startup-launchd-inspector-and-logs-01",
      "slug": "startup-launchd-inspector-and-logs",
      "title": "launchd 自启动深度检视器与日志尾部直览",
      "commit_sha": "d1d8e5f72e2448f8f4fb01a38658c93d7b27efdb",
      "gate": "guards+check.sh",
      "duration": "981.1s",
      "touches_ui": true,
      "summary": "端到端完成 launchd 自启动深度检视器与日志尾部直览（startup-launchd-inspector-and-logs-01）：在 crates/appcycle-core/src/startup/logs.rs 实现路径安全校验与有界尾部日志读取、双路快照组装及中英文 Markdown 排障单生成（6 项单测通过）；在 src/views/startup_page/inspector_drawer.rs 与 src/views/startup_page.rs 实现行尾「检视/收起」按钮及行内抽屉（触发策略胶囊、启动命令行与复制、stdout/stderr 切换与只读等宽滚动预览、刷新/定位/复制排障单，2 项单测通过）；已通过 verify_guards.sh、cargo fmt --check、workspace clippy 及相关单元测试，并已提交导出至隔离 git bundle。",
      "ui_qa_views": [
        "--nav startup"
      ]
    },
    {
      "id": "runtime-sleep-blockers-inspector-01",
      "slug": "runtime-sleep-blockers-inspector",
      "title": "运行监控休眠拦截雷达：实时透视 pmset 防休眠断言、安全终止与报告导出",
      "commit_sha": "e5792e3428d5903d84800a66836e40e3a8fbb76e",
      "gate": "guards+check.sh",
      "duration": "405.7s",
      "touches_ui": true,
      "summary": "已完成单票 runtime-sleep-blockers-inspector-01：在 appcycle-core 新增原生 /usr/bin/pmset -g assertions 解析引擎（sleep_blockers.rs），支持系统级态势计数、进程级断言与 Details/Created for PID 元信息提取、超 24 小时时长解析、关键系统/电源守护进程保护护栏、类别/关键词筛选及表格转义的中英双语 Markdown 报告导出；在 GUI 运行监控页接入第 4 枚「休眠拦截 / Sleep Blockers」子页签、态势横幅、筛选胶囊、安全校验终止按钮与复制报告按钮。全部文件严格 <= 800 行且生产代码零 unwrap/expect/panic/xattr；verify_guards.sh、cargo fmt --check、workspace clippy、appcycle-core 全量单测（443 passed）与 appcycle 定向单测（2 passed）均通过，并已提交导出至已验证的 git bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "cli-large-files-and-snapshots-ops-01",
      "slug": "cli-large-files-and-snapshots-ops",
      "title": "无头 CLI 空间与 APFS 快照运维升级",
      "commit_sha": "6bd8e4de6372c3b0bbfef503b05583989b101962",
      "gate": "guards+check.sh",
      "duration": "923.0s",
      "touches_ui": false,
      "summary": "完成单票 cli-large-files-and-snapshots-ops-01：新增核心层大文件过滤引擎 crates/appcycle-core/src/large_files/filter.rs（LargeFileQueryFilter、parse_large_file_kind_arg、filter_large_files_report 及 6 项单测），新增无头 CLI 运维子模块 src/cli_evolution_ops.rs 并在 src/cli_evolution.rs 接入委托调用，升级 large-files（--dir/--kind/--stale-days/--duplicates/--markdown/--json 及严格参数校验）与 snapshots（--prune-keep/--prune-older-days 默认只读 dry-run 预演、--apply --yes 双重安全门禁、--markdown/--json），同步更新 src/i18n/cli.rs 中英文帮助文案，并通过 verify_guards.sh、cargo fmt --check、workspace clippy 及定向单元测试（appcycle cli 33 passed、appcycle-core large_files 21 passed），导出并校验隔离 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "app-capabilities-schemes-inspector-01",
      "slug": "app-capabilities-schemes-inspector",
      "title": "应用详情协议与文档能力透视：纯 Rust 解析 Info.plist URL Schemes 与支持文件类型",
      "commit_sha": "f26b736f05c0e9ddbb0efaf5409d5cb6b2ae6b7c",
      "gate": "guards+check.sh",
      "duration": "289.0s",
      "touches_ui": true,
      "summary": "已完成 app-capabilities-schemes-inspector-01：在 crates/appcycle-core/src/scanner/capabilities.rs 实现纯 Rust 零子进程 Info.plist 协议与文档能力解析（兼容 bool/string/integer 多形态 LSUIElement/LSBackgroundOnly、URL Schemes 去重保序、扩展名归一化与通配符过滤、UTI 去重排序、8 MiB 大小限制、应用分类双语映射与 Markdown 报告生成），并在 src/views/app_detail_extra/capabilities.rs 及 app_detail_extra.rs 接入默认折叠、按需异步加载缓存、URL Scheme 一键复制、18 枚扩展名折叠/展开与报告复制 UI 卡片。已完成 verify_guards.sh、cargo fmt、workspace clippy --no-deps、appcycle UI capabilities 单元测试（3/3）及 appcycle-core 全部单元测试（450/450），并提交生成且校验通过隔离 bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "discover-preinstall-preview-drawer-01",
      "slug": "discover-preinstall-preview-drawer",
      "title": "应用发现页安装前深度预览抽屉：实时元数据、依赖/Caveats 检视与安装命令一键复制",
      "commit_sha": "081bcb26b43c5105ecd89229ff55fb33520d9ad8",
      "gate": "guards+check.sh",
      "duration": "350.7s",
      "touches_ui": true,
      "summary": "已完成 `discover-preinstall-preview-drawer-01` 的核心预检引擎与发现页内联预览抽屉 UI 实现、TDD 单元测试、定向验证、提交及隔离 Bundle 导出验证。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "brew-hub-tap-and-cleanup-preview-01",
      "slug": "brew-hub-tap-and-cleanup-preview",
      "title": "Homebrew 控制台第三方 Tap 仓库管理与缓存清理干跑预演",
      "commit_sha": "cd65b1e3fb2e2aaf31233bcc0d17f74acc887cda",
      "gate": "guards+check.sh",
      "duration": "316.2s",
      "touches_ui": true,
      "summary": "完成 Homebrew 控制台第三方 Tap 仓库管理与缓存清理干跑预演（brew-hub-tap-and-cleanup-preview-01）：在 appcycle-core::brew_manage::tap_cleanup 实现严格两段式 Tap 校验、官方核心源识别、GitHub URL 推导、防注入安全 untap_brew_repo 与 brew cleanup --dry-run --prune=all 解析预演（上限 200 条并保留真实总数）；在桌面端 src/views/brew_hub_view/tap_cleanup.rs 实现官方/第三方徽章、GitHub 直达、复制 Tap 名、行内二次确认 Untap（含 HistoryKind::Uninstall 写入与刷新）以及缓存清理干跑预演按钮与内联卡片；通过 fmt、verify_guards、workspace clippy (--no-deps -D warnings)、appcycle tap_cleanup 单测与 appcycle-core 全量 460 项单测，已提交并导出验证隔离 bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "extensions-pluginkit-toggle-and-orphan-batch-01",
      "slug": "extensions-pluginkit-toggle-and-orphan-batch",
      "title": "系统扩展中心 AppPlugin 一键启停与用户级孤儿扩展批量清理",
      "commit_sha": "974e7feaa08534530ef1dde5aa3026f736756574",
      "gate": "guards+check.sh",
      "duration": "357.4s",
      "touches_ui": true,
      "summary": "完成单票 extensions-pluginkit-toggle-and-orphan-batch-01：在 crates/appcycle-core/src/extensions_clean/ops.rs 实现 pluginkit 标识符严格校验（拦截注入与 com.apple.*）、AppPlugin 启停判定与 toggle_app_plugin、用户级孤儿扩展筛选去重与批量安全清理汇总（仅限 ~/Library/QuickLook、~/Library/Spotlight、~/Library/Input Methods 直接子项，复用 remove_standalone_extension 移入废纸篓）；在 src/views/extensions_view/ops_ui.rs 实现 thread_local! 状态机、AppPlugin 行尾一键启停按钮、工具栏「批量清理用户孤儿 (N)」入口与内联确认提示条（含前 5 项预览与双语文案），并在 extensions_view.rs 完成 7 行最小接线；所有单测、clippy、verify_guards.sh、fmt 检查及隔离 bundle 导出验证均已通过。",
      "ui_qa_views": [
        "--nav startup"
      ]
    },
    {
      "id": "storage-trend-forecast-and-compare-01",
      "slug": "storage-trend-forecast-and-compare",
      "title": "空间增长趋势消耗速率与满盘预测及双基线区间对比",
      "commit_sha": "48ad07446c2b0d4e37fba9fa9b7c2dc610d6a158",
      "gate": "guards+check.sh",
      "duration": "375.8s",
      "touches_ui": true,
      "summary": "完成单票 storage-trend-forecast-and-compare-01：在 appcycle-core::storage_trend::forecast 实现日均消耗速率、满盘 ETA 与分级、Top 3 日均增速应用排序、双基线正向归一化对比与双语格式化；在桌面端 storage_trend_view 接线预测卡片与「对比目标（当前实时 / 历史基线 B）」切换器（含 thread_local 状态同步与复制/导出区间联动），全部单测、clippy、fmt 与仓库护栏通过，并已提交导出隔离 bundle。",
      "ui_qa_views": [
        "--nav history"
      ]
    },
    {
      "id": "system-doctor-dashboard-01",
      "slug": "system-doctor-dashboard",
      "title": "全机健康体检可视化工作台（Settings → 健康体检）与一键跳转治理",
      "commit_sha": "da82fc6bee53a55c0fc9a14cfde7656237af8584",
      "gate": "guards+check.sh",
      "duration": "415.8s",
      "touches_ui": true,
      "summary": "已完成单票 `system-doctor-dashboard-01`：在 `crates/appcycle-core/src/doctor/remediation.rs` 新增 `DoctorFixTarget`、`DoctorSeverityFilter`、`fix_target_for_finding`、`filter_doctor_findings`、`count_doctor_findings` 与 `0o600` 原子导出 `export_doctor_json_to_downloads`（并在 `doctor.rs` 挂载导出）；在桌面端新增 `SettingsSubTab::SystemDoctor` 与 `DoctorUiState`，在 `src/views/default_apps_view.rs` 和 `src/views/settings_page.rs` 完成第 4 枚设置子页签接线，并在 `src/views/doctor_view.rs` 实现异步全机体检、0–100 评分总览卡、5 维遥测指标条、严重度筛选、建议 CLI 命令一键复制、Markdown 复制、JSON 导出以及 8 类 `DoctorFixTarget` 一键跳转治理。所有文件均满足 ≤ 800 行、0 unwrap/expect/panic!/xattr 及双语对齐要求，定向单测、`clippy --workspace --all-targets --no-deps -- -D warnings`、`cargo fmt --check`、`verify_guards.sh` 全部通过，并已提交导出至已校验的隔离 bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "migration-full-stack-bundle-01",
      "slug": "migration-full-stack-bundle",
      "title": "换机迁移中心升级：全栈 Mac 换机档案一键导出与导入差异还原",
      "commit_sha": "b6fcedfb1cab897b2727cfd1e0dbbeb5126a1ff9",
      "gate": "guards+check.sh",
      "duration": "407.4s",
      "touches_ui": true,
      "summary": "已完成单票 migration-full-stack-bundle-01（全栈 Mac 换机档案一键导出与导入差异还原）：在 crates/appcycle-core/src/migration/bundle.rs 实现 MacMigrationBundle 聚合构建、0o600 原子导出、O_NOFOLLOW + 4 MiB 安全校验加载、导入差异分析（Brewfile/默认应用/自定义源/工具链）、URL/名称幂等合并自定义源及双语 Markdown 换机手册格式化（含单元覆盖）；在 src/views/migration_bundle.rs 与 migration_modal.rs / migration_actions.rs 接入导出/导入按钮、紧凑差异摘要卡及一键还原默认应用、合并自定义源、复制换机手册操作。已通过 verify_guards.sh、cargo fmt、clippy (--workspace --no-deps -D warnings)、appcycle-core migration 定向测试（6/6 通过）及 appcycle 二进制单测（137/137 通过），并导出隔离 git bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "runtime-open-files-and-single-proc-inspector-01",
      "slug": "runtime-open-files-and-single-proc-inspector",
      "title": "运行监控进程打开文件/卷宗锁定透视与单进程家族直达检视",
      "commit_sha": "6b5c54ecc1db55040a96b7115a8d2fced6e336ac",
      "gate": "guards+check.sh",
      "duration": "446.4s",
      "touches_ui": true,
      "summary": "完成运行监控进程打开文件/卷宗锁定透视与单进程家族直达检视（runtime-open-files-and-single-proc-inspector-01）：在 appcycle-core/runtime/open_files.rs 实现 lsof -n -P -w -p <pid> -F ftn 纯解析引擎、只读探测与 Markdown 报告生成并补齐单测；在 runtime_page/open_files_panel.rs 与 focus_freeze.rs 接入按需扫描、卷宗锁定高亮徽章、Finder 定位与清单复制；在 runtime_family_row.rs 为单进程家族补充「检视 / Inspect」按钮与底部内联检视抽屉。已完成 fmt、verify_guards、workspace clippy、bin appcycle runtime_page（7 项通过）与 appcycle-core（492 项通过）验证，并提交导出与验证隔离增量 bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "cli-ports-exposure-and-sleep-blockers-01",
      "slug": "cli-ports-exposure-and-sleep-blockers",
      "title": "无头 CLI 运行态深度运维：端口暴露审计/批量释放与休眠拦截排查",
      "commit_sha": "a7988cf659e272af135a3540e9c543f57c91d9c1",
      "gate": "guards+check.sh",
      "duration": "355.0s",
      "touches_ui": false,
      "summary": "已完成单票 cli-ports-exposure-and-sleep-blockers-01 的 TDD 实现、定向验证与隔离 bundle 导出：\n1. 在 src/cli_runtime.rs 挂载 cli_runtime_ext 子模块并扩展 PsCliOptions / parse_ps_options，支持 appcycle ps --sleep-blockers [--actionable] [--limit N] [--json | --markdown]，拦截 --actionable 单独传入与 --sleep-blockers --orphans 互斥冲突。\n2. 新建 src/cli_runtime_ext.rs 实现 appcycle ports 暴露面审计（--exposed / --loopback 互斥过滤、--markdown / --json 互斥输出、终端文本 Loopback / LAN 0.0.0.0 / LAN Bind 标签与暴露面汇总）、--release-dev --yes [--force] 安全批量释放（拦截缺 --yes 及与 <PORT>/--kill 冲突，复用 select_batch_release_targets 与 terminate_single_process + 退出确认），以及 run_cli_ps_sleep_blockers 终端表格/Markdown/JSON 输出。\n3. 在 src/i18n/cli.rs 更新中英文帮助文案与参数冲突/安全拦截提示并补全双语测试。\n4. 验证通过：cargo fmt --all -- --check、bash scripts/verify_guards.sh、cargo clippy --locked --workspace --all-targets --no-deps -- -D warnings（零警告）、cargo test --locked --bin appcycle cli（39 passed, 0 failed），并已提交 a8f941591f6541237b199253b6106557314f446a 且导出并通过 git bundle verify。",
      "ui_qa_views": []
    },
    {
      "id": "core-guards-modularize-and-formula-fix-01",
      "slug": "core-guards-modularize-and-formula-fix",
      "title": "Core 红线拆分、Discover Formula 校验修复与跨 Worktree 热缓存加固",
      "commit_sha": "3bdf2d9d73636fda5f25ba6e4dbec041ffa7f721",
      "gate": "guards+core-fmt+clippy+test",
      "duration": "287.9s",
      "touches_ui": false,
      "summary": "完成单票 core-guards-modularize-and-formula-fix-01：将 residuals/reset.rs (575 行) 与 batch_uninstall.rs (555 行) 的单元测试拆分至独立模块 reset_tests.rs (223 行) 与 batch_uninstall_tests.rs (233 行)；修复 discover.rs 中 Formula 安装校验复用 queue::is_valid_formula_token 并补充单测 (796 行)；在 scripts/with-build-lock.sh 中加固跨 worktree 共享 CARGO_TARGET_DIR 时的入口源码 mtime 指纹刷新逻辑。已完成 verify_guards、cargo fmt、clippy、496 项 appcycle-core 单测、with-build-lock.sh 隔离目录验证及 bundle 导出校验。",
      "ui_qa_views": []
    },
    {
      "id": "updates-toolchain-inventory-drawer-01",
      "slug": "updates-toolchain-inventory-drawer",
      "title": "软件更新中心本机开发工具链全景盘点抽屉与环境诊断导出",
      "commit_sha": "3891f6c225495fa2deca71d2cd7d51c802dbc0fa",
      "gate": "guards+check.sh",
      "duration": "472.0s",
      "touches_ui": true,
      "summary": "已完成单票 updates-toolchain-inventory-drawer-01：在 crates/appcycle-core/src/toolchain/inventory_view.rs 实现 ToolchainPackageEntry、build_toolchain_package_entries、inspect_toolchain_packages、filter_toolchain_package_entries、format_toolchain_packages_markdown 与 0o600 原子导出 export_toolchain_inventory_json_to_downloads，并在 toolchain.rs 挂载重导出；在 src/views/updates_page/toolchain_drawer.rs 与 src/views/updates_banners.rs 实现可展开工具链全景盘点抽屉、顶部可点击生态筛选胶囊、仅看待更新过滤、后台异步探测与序列防竞态、Markdown 复制及 JSON 导出，补充全部核心与 UI 状态单测并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav updates"
      ]
    },
    {
      "id": "ui-modularize-esc-consistency-and-palette-01",
      "slug": "ui-modularize-esc-consistency-and-palette",
      "title": "UI 红线拆分、弹窗 Esc 状态一致性与命令面板直达补齐",
      "commit_sha": "ff9852b2a52a4299d438c45bb1b7dfeb125b7f60",
      "gate": "guards+check.sh",
      "duration": "246.6s",
      "touches_ui": true,
      "summary": "已完成单票 ui-modularize-esc-consistency-and-palette-01：将 inspector_drawer.rs 单元测试拆至 inspector_drawer_tests.rs（主文件降至 683 行）；修复 search_input.rs 中 Esc 关闭重置弹窗（同步重置 ResetModalUiState 且在 busy 时拦截关闭）与换机迁移弹窗（同步调用 clear_bundle_import_state()）的状态一致性，并在 adopt_actions.rs 重开批量接管弹窗时调用 adopt_modal::reset_adopt_strategy_filter()；在 command_palette.rs 与 command_palette_actions.rs 补齐 UniversalSlim、SleepBlockers 与 SystemDoctor 三枚中英文双语直达命令及单测，已通过仓库护栏、fmt、workspace clippy 及全部 153 项 appcycle 单元测试，并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav apps",
        "--nav startup",
        "--nav runtime",
        "--nav settings"
      ]
    },
    {
      "id": "core-export-helpers-unify-and-dedup-01",
      "slug": "core-export-helpers-unify-and-dedup",
      "title": "核心层导出辅助收敛与全量防同秒覆写加固",
      "commit_sha": "876d69e564b5211783e4b92ff6c42c3746d8a24e",
      "gate": "guards+core-fmt+clippy+test",
      "duration": "257.8s",
      "touches_ui": false,
      "summary": "已完成 core-export-helpers-unify-and-dedup-01：移除 7 个 core 导出模块中的私有重复 Markdown 转义与本地时间戳实现，统一收敛至 crate::fs_utils::{escape_markdown_cell, compact_local_timestamp_now}；全量接入 crate::fs_utils::unique_export_path 防同秒覆写并保留目录非软链及 0o600 原子写入守卫；按 TDD 先红后绿补齐 7 个模块的同秒重复导出与软链跳过单测。已通过 cargo fmt --all -- --check、scripts/verify_guards.sh、cargo clippy --locked -p appcycle-core --all-targets --no-deps -- -D warnings 与 cargo test --locked -p appcycle-core（501 passed; 0 failed），并提交导出且校验隔离 bundle（cae4b1b063414aa83a8fa8e7e628c6c14cc8068f）。",
      "ui_qa_views": []
    },
    {
      "id": "cli-apps-inventory-and-inspect-01",
      "slug": "cli-apps-inventory-and-inspect",
      "title": "无头 CLI 应用资产多维盘点与深度检视子命令 (`appcycle apps`)",
      "commit_sha": "ad2aaeead1dbafdfe6ce11ee7a5b4c4a821e286e",
      "gate": "guards+check.sh",
      "duration": "738.3s",
      "touches_ui": false,
      "summary": "已完成单票 cli-apps-inventory-and-inspect-01：在 crates/appcycle-core/src/scanner/cli_query.rs 实现多维筛选/排序/截断（AppArchFilter、AppListSort、AppListQuery、query_apps）、确定性目标解析（resolve_app_target，精确 bundle_id > 精确 name > 唯一包含匹配，含多候选双语报错）及深度检视聚合与双语 Markdown/CSV 导出（AppDeepInspectPayload、build_app_deep_inspect、format_app_deep_inspect_markdown，复用 format_apps_inventory_markdown 与 format_apps_inventory_csv）；在 src/cli_apps.rs 与 src/cli.rs 接入 `appcycle apps` 与 `appcycle apps inspect <target> [--security]`，覆盖互斥格式校验、枚举/整数参数校验与终端输出消毒，并全部通过 fmt、verify_guards、workspace clippy (-D warnings)、appcycle-core 499 项单测及 appcycle bin cli 42 项单测，已导出并校验隔离 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "runtime-memory-cpu-telemetry-sparklines-01",
      "slug": "runtime-memory-cpu-telemetry-sparklines",
      "title": "运行监控实时内存/Swap/CPU 趋势迷你图（Sparklines）与峰值回溯",
      "commit_sha": "e6080f35528b9891d9a9dbb87e8bc96a194ff0cb",
      "gate": "guards+check.sh",
      "duration": "327.5s",
      "touches_ui": true,
      "summary": "已完成 runtime-memory-cpu-telemetry-sparklines-01：在 appcycle-core 新增 36 点环形采样缓冲与抗抖动趋势统计引擎（telemetry_history.rs），在运行监控刷新与待机内存探针路径接入采样记录（runtime_actions.rs），并在运行监控三联态势卡接入纯 GPUI 22px 微柱状 Sparkline、峰值/趋势脚标与一键复制 Markdown 趋势按钮（telemetry_sparkline.rs / runtime_page.rs）。全项 guard、workspace clippy、telemetry_sparkline 与 appcycle-core 全部单测均已通过，并已提交导出隔离 bundle。",
      "ui_qa_views": [
        "--nav runtime"
      ]
    },
    {
      "id": "ui-vault-preload-trend-kpi-and-peek-sync-01",
      "slug": "ui-vault-preload-trend-kpi-and-peek-sync",
      "title": "UI 体验与红线整理：回滚保险箱预加载拆模、趋势对比 KPI 语义与清理 Peek 缓存同步",
      "commit_sha": "88488eb848ca884b32c198a6afe489c8a455fb11",
      "gate": "guards+check.sh",
      "duration": "387.1s",
      "touches_ui": true,
      "summary": "已完成单票 ui-vault-preload-trend-kpi-and-peek-sync-01：拆分回滚保险箱重置备份单测并在进入回滚快照页时联动预加载重置备份计数；在空间趋势双基线对比模式下将第 4 张 KPI 卡片标题动态切换为“对比区间时长 / Comparison Span”；在系统清理完成删除后同步失效对应路径的 Peek 缓存与展开/加载状态。全部检查（fmt、verify_guards、workspace clippy、appcycle 158 项单测）与隔离 git bundle 导出验证均已通过。",
      "ui_qa_views": [
        "--nav history",
        "--nav cleanup"
      ]
    },
    {
      "id": "custom-sources-github-autofill-and-health-01",
      "slug": "custom-sources-github-autofill-and-health",
      "title": "Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检",
      "commit_sha": "3087d9a08cd800c541a6dc367c3c971f2e813521",
      "gate": "guards+check.sh",
      "duration": "476.4s",
      "touches_ui": true,
      "summary": "完成 Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检：在 appcycle-core::discover::custom_health 实现仓库输入解析、macOS 安装包架构与扩展名智能优选、/usr/bin/curl GitHub Release 预填、HTTPS 协议严格校验与 HEAD/403-405 Range 回退巡检；在 custom_source_modal/health.rs 与弹窗/表单极薄接线实现表单一键识别、列表批量巡检按钮、状态徽章、一键复制直链及缓存清理，通过格式、护栏、clippy 零警告与相关单测并导出验证 bundle。",
      "ui_qa_views": [
        "--nav discover"
      ]
    },
    {
      "id": "cli-brew-ops-and-diagnostics-01",
      "slug": "cli-brew-ops-and-diagnostics",
      "title": "无头 CLI Homebrew 深度运维与健康诊断升级 (`appcycle brew`)",
      "commit_sha": "0238ac707f06daf84d72fa2c8beb09c691bdff07",
      "gate": "guards+check.sh",
      "duration": "535.7s",
      "touches_ui": false,
      "summary": "已完成票据 cli-brew-ops-and-diagnostics-01：新增 crates/appcycle-core/src/brew_manage/report.rs（双语 Markdown 报告渲染与单元格/控制字符转义）、抽取并升级 src/cli_brew.rs（支持 inventory/doctor/services/info/cleanup --dry-run/autoremove/brewfile 与严格参数/互斥/包名校验）、更新 src/cli.rs 接线与 src/i18n/cli.rs 中英文帮助文案（含 appcycle apps 与扩展后的 appcycle brew），并通过 verify_guards、cargo fmt、workspace clippy、appcycle CLI 定向单测（46 passed）及 appcycle-core 全量单测（514 passed），已提交 b0a500f0d5b2ad2509015e169e3261bb56fb8a64 并导出校验隔离 bundle。",
      "ui_qa_views": []
    },
    {
      "id": "large-files-folder-hotspots-and-dup-filter-01",
      "slug": "large-files-folder-hotspots-and-dup-filter",
      "title": "大文件雷达升级：热点目录聚合透视、仅看重复快筛与 Space Lens 直达",
      "commit_sha": "f6134cfe1a8c4230383e0068fa5217b68ff17bed",
      "gate": "guards+check.sh",
      "duration": "512.3s",
      "touches_ui": true,
      "summary": "已完成大文件雷达升级单票（large-files-folder-hotspots-and-dup-filter-01）：在 appcycle-core 新增热点目录聚合模块 large_files::folders（LargeFileFolderHotspot、aggregate_large_file_folders、item_matches_folder）并附完整单元测试；在 large_files_view 新增 hotspots 模块实现热点目录 Top 5 聚合卡片、一键跳转 Space Lens、仅看重复筛选胶囊（Duplicates (N)）及与类型/陈旧度/目录过滤的组合筛选与重扫状态复位，且导出并校验隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "apps-linked-ecosystem-lens-01",
      "slug": "apps-linked-ecosystem-lens",
      "title": "应用详情「关联后台生态」全景卡片（启动项 + 系统扩展 + BTM 直达治理）",
      "commit_sha": "cbe0c413fe4f2c3c0fb64d6b4dd6017d991ed83c",
      "gate": "guards+check.sh",
      "duration": "978.8s",
      "touches_ui": true,
      "summary": "已完成单票 apps-linked-ecosystem-lens-01（TDD 先行）：1) 在 crates/appcycle-core/src/app_ecosystem.rs 实现 AppEcosystemSnapshot、多信号精准匹配引擎 collect_app_ecosystem（launchd bundle_id/路径/安全尾段匹配与 <4 字符和 com.apple.* 防误匹配、ExtensionItem 宿主/标识/路径匹配、BTM 宿主/路径/linked_launchd 关联、启用态优先+字典序稳定排序与去重）及双语 Markdown 清单 format_app_ecosystem_markdown；2) 在 src/views/app_detail_extra/ecosystem.rs 与 src/views/app_detail_extra.rs 实现可折叠「关联后台生态 / Linked Ecosystem」全景卡片（thread_local! 折叠状态、三组计数徽标、复制生态清单、launchd 就地异步启停闭环写 HistoryKind::Config 与 Toast、按需扫描或直达 Extensions/BTM 子页并智能预填不丢项的检索词）。已通过 verify_guards.sh、cargo fmt --check、workspace clippy -D warnings、appcycle-core 全部 515 项单测及 --bin appcycle ecosystem 4 项单测，并提交导出校验了隔离 bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "default-apps-uti-inspector-and-category-filter-01",
      "slug": "default-apps-uti-inspector-and-category-filter",
      "title": "默认应用中心升级：分类快筛与任意扩展名/UTI/协议实时探测改绑",
      "commit_sha": "ed67e3ae65340a516b626deba6ba920ffdf0bb7e",
      "gate": "guards+check.sh",
      "duration": "479.1s",
      "touches_ui": true,
      "summary": "已完成单票 default-apps-uti-inspector-and-category-filter-01 的 TDD 实现与验证：在 appcycle-core::default_apps::probe 中实现文件扩展名/UTI/URL Scheme 输入规范化、macOS CoreServices 原生 UTI 解析（含开发后缀静态回退表）、实时探测与安全改绑校验；在 default_apps_view::probe_bar 中实现槽位分类快筛（全部/浏览器与邮件/代码与文档/媒体与归档）、开发者快捷探测胶囊、剪贴板探测及探测结果一键改绑卡片，并接入 default_apps_view.rs。所有定向检查、clippy、core 全量单测及 binary 单测均通过，改动已提交并导出验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "uninstall-modal-residual-picker-and-backup-01",
      "slug": "uninstall-modal-residual-picker-and-backup",
      "title": "卸载确认弹窗升级：残留分类精细勾选与卸载前配置一键备份",
      "commit_sha": "0d579cc154475e4bb5a68cf41b57c7b01043dc7f",
      "gate": "guards+check.sh",
      "duration": "480.8s",
      "touches_ui": true,
      "summary": "完成单票 uninstall-modal-residual-picker-and-backup-01：在 crates/appcycle-core 新增 uninstall_plan 模块实现卸载残留预设（CleanAll/KeepConfig/AppOnly）、共享目录保护汇总、可备份配置筛选与复位保险箱复用备份；在 src/views/uninstall_modal 扩展 520px 弹窗，新增预设胶囊、180px 紧凑滚动残留明细（含分类短徽标、shorten_home 单行截断与共享锁定）及卸载前配置备份开关与中止保护，中英文双语文案完整对齐；通过 verify_guards.sh、cargo fmt --check、workspace clippy (-D warnings)、appcycle uninstall_modal (4/4) 与 appcycle-core residuals::uninstall_plan (4/4) 单元测试，并导出已验证的隔离 git bundle。",
      "ui_qa_views": [
        "--nav apps"
      ]
    },
    {
      "id": "security-audit-duplicate-prune-and-detail-drawer-01",
      "slug": "security-audit-duplicate-prune-and-detail-drawer",
      "title": "安全审计中心升级：应用签名权限内联取证抽屉与重复副本安全去重",
      "commit_sha": "a17babf50255eb25d0ccbe99543c051a97185348",
      "gate": "guards+check.sh",
      "duration": "411.7s",
      "touches_ui": true,
      "summary": "完成单票 security-audit-duplicate-prune-and-detail-drawer-01：在 appcycle-core::security_audit::triage 中实现重复副本主副本推荐算法、.app 本体安全去重移除（含保护路径与系统目录护栏）、报告同步重算、敏感权限中英文风险解读与单应用取证摘要格式化；在桌面端 security_audit_view 与 triage_ui 子模块中实现行内安全取证抽屉（路径/Finder/证书/Team ID/安全护栏状态/敏感权限解读/一键复制摘要）以及重复副本推荐保留徽标和两步确认移入废纸篓闭环。所有护栏、clippy 与定向单测均已通过，隔离分支已提交并导出验证 Bundle。",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "space-lens-multi-select-and-quick-bookmarks-01",
      "slug": "space-lens-multi-select-and-quick-bookmarks",
      "title": "空间透视升级：多选批量安全清理与自定义目录快捷书签",
      "commit_sha": "2edb4cfb146e678c58dcb2008056a1e4ec31e160",
      "gate": "guards+check.sh",
      "duration": "301.7s",
      "touches_ui": true,
      "summary": "完成空间透视多选批量安全清理与自定义目录快捷书签闭环（Core 领域逻辑 + GPUI 视图接入 + 单元测试 + 隔离 Bundle 导出验证）。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    },
    {
      "id": "doctor-history-trend-and-diff-01",
      "slug": "doctor-history-trend-and-diff",
      "title": "全机健康体检历史趋势与前后对比工作台（分数变化趋势条 + 已解决/新增诊断项差分）",
      "commit_sha": "ec828d1ee122a7d1a3ddc79a8535a5d02c9f189a",
      "gate": "guards+check.sh",
      "duration": "482.8s",
      "touches_ui": true,
      "summary": "Completed doctor-history-trend-and-diff-01 via TDD: implemented DoctorHistoryEntry persistence (0o600 atomic nofollow write at ~/Library/Application Support/AppCycle/doctor-history.json, 30-entry cap, symlink/corrupt-JSON resilience) and pure diff engine (diff_doctor_with_previous, latest_diff_from_history) in crates/appcycle-core/src/doctor/history.rs; added cached GPUI history trend bar strip (last 14 runs), score/disk delta badges, resolved/added collapsed summary lines, and bilingual Clear action in src/views/doctor_view/history_strip.rs with minimal wiring in src/views/doctor_view.rs. All guards, fmt, workspace clippy, 22 core doctor tests, and 5 UI doctor_view tests passed; exported verified git bundle.",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "cli-updates-and-purge-automation-01",
      "slug": "cli-updates-and-purge-automation",
      "title": "无头 CLI 更新自动化与项目清理增强（`appcycle updates` 批量升级 + `appcycle purge` 生态/目录筛选）",
      "commit_sha": "ae55bb56bc6695d3d74cfcafa4e0c03ae3f1ca33",
      "gate": "guards+check.sh",
      "duration": "736.9s",
      "touches_ui": false,
      "summary": "完成单票 cli-updates-and-purge-automation-01：将 appcycle updates 与 appcycle purge 抽离至独立子模块 src/cli_updates.rs（688 行）与 src/cli_purge.rs（492 行）并在 src/cli.rs（583 行）完成委托接线与共享参数解析辅助。updates 支持 --source（all/homebrew/appstore/sparkle/toolchain）、--toolchain、--include-ignored、--skip-running、--markdown、--json 及 --apply --yes 安全批量升级与 CliUpdatesApplyReport 结构化汇报；purge 支持 --days、--dir（~ 展开与目录存在性校验）、--kind（12 类生态逗号多选与别名）、--min-mb、--markdown、--json 及既有 --apply 安全护栏。已通过 verify_guards.sh、cargo fmt --all -- --check、cargo clippy --locked --workspace --all-targets --no-deps -- -D warnings 与 cargo test --locked --bin appcycle cli（58 passed, 0 failed），提交 24a33578 并导出且验证隔离 git bundle。",
      "ui_qa_views": []
    },
    {
      "id": "universal-slimmer-preview-and-sort-filter-01",
      "slug": "universal-slimmer-preview-and-sort-filter",
      "title": "Universal 二进制瘦身工作台升级：行内 Mach-O 分片明细抽屉、多维排序与一键退出运行中应用",
      "commit_sha": "9fcd85ab51bfabba3553afd79685f2d055e592b2",
      "gate": "guards+check.sh",
      "duration": "590.7s",
      "touches_ui": true,
      "summary": "已完成 universal-slimmer-preview-and-sort-filter-01 端到端实现与验证：在 crates/appcycle-core/src/slimmer/inspect.rs 实现安全遍历 .app/Contents 的逐文件 Fat Mach-O 透视（跳过软链、深度<=10、节点<=12000、Top 40 截断）、4 维状态快筛与 4 维排序、Markdown 明细导出及 6 组核心单测；在 src/views/universal_slim_view/ 落地筛选排序条、行尾「优雅退出 / Quit」与「明细 / Inspect」按钮及行内 Mach-O 分片明细抽屉（含占比微条、复制明细、Finder 定位与 Top 12 / 全部切换）。已通过 verify_guards.sh、cargo fmt --check、全工作区 clippy (-D warnings)、appcycle-core 全量单测（557 passed）与 universal_slim_view 定向单测（6 passed），并导出且验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    }
  ],
  "blacklist": [
    {
      "id": "security-audit-export-01",
      "title": "安全审计合规态势可视化与 Markdown/JSON 报告导出",
      "reason": "BudgetExceeded (1500s): budget of 1500 s exceeded",
      "at": "2026-12-31T20:46:51+08:00"
    }
  ],
  "ui_qa_deferred": [],
  "closing_cleanup_queue": [
    "[history-audit-export-01] 合入主仓后需执行 Zero-Hijack 视觉验收（--nav history，中英文深浅色模式），核验第 4 张统计卡副文案、头部 3 枚操作按钮及单条「复制」按钮无截断或布局溢出。",
    "[history-audit-export-01] 同一秒内连续点击「导出 JSON」会原子覆写同一秒命名文件 AppCycle-History-<YYYYMMDD-HHMMSS>.json，后续如需要可按需追加序号后缀防覆盖。",
    "[slimmer-dryrun-pure-macho-01] 在 worktree 目录运行全量 cargo test --locked -p appcycle-core 时，240 项中 239 项通过，仅既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因工作树路径不含 \"AppCycle\" 而失败（与本票无关）。",
    "[slimmer-dryrun-pure-macho-01] 按隔离分支契约，未在本分支执行 scripts/bundle.sh 或 peekaboo --nav apps 视觉验收，合入主仓后由主控统一执行。",
    "[system-doctor-cli-01] crates/appcycle-core/src/doctor.rs 当前为 797 行（<= 800 红线），后续若继续扩展诊断规则或单测，建议将 Markdown 渲染或单元测试拆分为独立子模块。",
    "[system-doctor-cli-01] 规格中建议命令示例曾写为 `appcycle runtime --orphans`，实际 CLI 子命令为 `appcycle ps --orphans`，已对齐真实可用命令。",
    "[system-doctor-cli-01] 未在本隔离分支内运行全量 `scripts/check.sh`、`bundle.sh` 与 `peekaboo` 视觉验收（按契约合入主仓后由主控统一执行）。",
    "[default-apps-batch-export-01] crates/appcycle-core 全量单测中既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 AppCycle 而失败（与本票无关）；合入主仓后需由主控运行完整 ./scripts/check.sh 与 Zero-Hijack --nav settings 视觉验收。",
    "[UI QA #1] 右侧 App 详情区在同时包含运行态条与多款同系列应用卡片时，长内容仍需向下滚动查看关联文件列表；本轮已通过收紧垂直间距与元信息单行截断在默认窗口高度下避免 'Related Files & Caches' 标题停在下缘半截裁切，后续可按需评估给滚动容器底部增加轻量渐隐提示。",
    "[UI QA #1] apps_en_dark (--nav apps): decision-gate 触发 REJECT (visual_craft=2.98, layout_overlap_or_clip=0.803)。人工复核为右侧详情可滚动区底部的 'Related Files & Caches (5)' 标题在默认窗口高度下恰停在滚动容器下缘被半截裁切且紧贴底部操作栏，属既有滚动容器边缘视觉微瑕，无崩溃或核心功能不可用，非本批票引入。",
    "[UI QA #1] history_en_light (--nav history --lang en): 英文界面下历史记录相对时间仍显示中文 '今天 15:41'，建议后续统一按当前语言格式化相对时间。",
    "[brew-hub-brewfile-uses-01] 合并主仓后需在热缓存上执行 Zero-Hijack `--nav discover`（中英文深浅色）视觉快检，确认 Homebrew 控制台顶部操作栏（5 按钮）与 Leaves 行尾“反查依赖”按钮的窄窗换行与排版效果。",
    "[brew-hub-brewfile-uses-01] `AutoDeps` 列表当前无行尾操作按钮，本次按规格仅在 `render_removable`（Leaves）接入“反查依赖 / Used By”；后续如需要可评估为 `AutoDeps` 也开放只读反查依赖按钮。",
    "[brew-hub-brewfile-uses-01] 在隔离 worktree 路径运行全量 `cargo test --locked -p appcycle-core` 时，原有测试 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因断言 `cwd.contains(\"AppCycle\")` 出现 1 项与本票无关的目录名失败（其余 249 项全部通过）；合并回主仓 `AppCycle` 目录后可复验全绿。",
    "[project-purge-modern-ecosystems-filter-01] 全量运行 cargo test --locked -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof (crates/appcycle-core/src/tests_runtime.rs:116) 因隔离 worktree 目录名不含 \"AppCycle\" 而失败（252 passed, 1 failed）；本票相关定向测试 3 项全绿。",
    "[project-purge-modern-ecosystems-filter-01] 按隔离工人契约未在分支内打包或运行 peekaboo；合入主仓后需执行 --nav cleanup 中英文深浅色模式 Zero-Hijack 视觉验收。",
    "[space-lens-custom-folder-export-01] 合并回主仓后需由主控运行 Zero-Hijack `--nav cleanup` 视觉验收（隔离分支内未执行 bundle.sh 与 peekaboo）。",
    "[space-lens-custom-folder-export-01] 隔离 worktree 路径下 `cargo test --locked -p appcycle-core` 共 258 项测试中 257 项通过，仅既有测试 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因断言工作目录包含 `AppCycle` 而在隔离 worktree 目录失败（合入主仓后可复验）。",
    "[space-lens-custom-folder-export-01] 当前 `compact_local_timestamp` 独立实现于 `space_lens.rs`（与 `brew_manage.rs` / `history.rs` 结构类似），后续可按需统一提取到 `fs_utils.rs`。",
    "[runtime-ports-open-and-export-01] 为遵守规格书“不改动 lib.rs”约束，在 crates/appcycle-core/src/runtime.rs 增加了 1 行最小重导出（pub use crate::proc_ports::{export_ports_json, format_ports_markdown, port_browser_url};），合入主仓时留意即可。",
    "[runtime-ports-open-and-export-01] crates/appcycle-core 全量测试中仅既有用例 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 \"AppCycle\" 断言失败（262/263 通过），proc_ports 全部 3 个新增单测及 appcycle 二进制全部 38 个单测均 100% 通过。",
    "[runtime-ports-open-and-export-01] 当前托盘快捷面板若未曾打开过端口页，v.runtime.snapshot.ports 尚未触发按需扫描（受 runtime_actions.rs 轮询条件控制）；如需在未进入端口页时也实时展示托盘活跃端口，可在后续单独评估轻量后台扫描频率。",
    "[runtime-ports-open-and-export-01] 合入主仓后按规则运行 --nav runtime（中英文深浅色）Zero-Hijack 视觉快检与托盘浮窗（364×548）溢出复验。",
    "[apfs-snapshot-create-and-export-01] 未在隔离分支内执行真实 /usr/bin/tmutil localsnapshot 创建（避免在宿主产生快照副作用及潜在权限弹窗），已通过单元测试覆盖日期解析、双语提示、Markdown 表格与 0o600 原子 JSON 导出逻辑。",
    "[apfs-snapshot-create-and-export-01] 在 worktree 路径下全量运行 cargo test --locked -p appcycle-core 时，tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言 cwd 包含 \\\"AppCycle\\\" 而失败（worktree 目录名为 workflow-self-345d8810，非本票变更引入）；apfs_snapshots 全部 18 个单元测试及 cli_evolution 全部 2 个单元测试均通过。",
    "[apfs-snapshot-create-and-export-01] 按契约未在隔离分支执行 scripts/bundle.sh 与 peekaboo 视觉验收，合入主仓后需在热缓存上执行增量全量门禁与 --nav cleanup 中英深浅色 Zero-Hijack 视觉快检。",
    "[apfs-snapshot-create-and-export-01] 如需更精细的亚秒级空闲超时控制，可后续评估在 admin_helper_script.rs 的 Perl 主循环中改用 Time::HiRes 单调时钟（需确保 PING 返回剩余秒数仍保持整数格式并通过安全回归护栏）。",
    "[updates-report-and-batch-toolchain-01] 在隔离 worktree 路径（不含 \"AppCycle\"）下运行全量 -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言 cwd.contains(\"AppCycle\") 失败（与本票改动无关，合入主仓后复测）。",
    "[updates-report-and-batch-toolchain-01] 按隔离分支交付契约未执行 scripts/bundle.sh 与 peekaboo 视觉截图；合入主仓后需由主控在热缓存上执行完整 ./scripts/check.sh 与 --nav updates（中英文深浅色）Zero-Hijack 视觉快检。",
    "[updates-report-and-batch-toolchain-01] 当前 start_batch_toolchain_upgrade 串行调用 appcycle_core::toolchain::upgrade_toolchain_item，若未来需逐个显示工具链内部细粒度日志或传递 target_version 校验（如 Go 工具链），可进一步扩展带进度的核心接口。",
    "[storage-trend-timeline-and-export-01] 合入主仓后需执行 Zero-Hijack `--nav history`（切换至空间趋势）视觉截图验收（按隔离工人契约未在 worker 内打包 .app 或运行 peekaboo）。",
    "[storage-trend-timeline-and-export-01] `src/views/storage_trend_view.rs` 当前为 793 行（符合 <= 800 行上限）；若后续继续扩展更多交互卡片，建议将时间轴或导出面板拆为独立子模块。",
    "[storage-trend-timeline-and-export-01] 全量跑 `cargo test --locked -p appcycle-core` 时，既有用例 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因隔离 worktree 路径不含 `AppCycle` 字样而失败（与本票无关），本票相关 `storage_trend`（9/9）与 `--bin appcycle`（36/36）全部通过。",
    "[large-files-custom-folder-and-ai-radar-01] crates/appcycle-core 内的既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言进程 cwd 包含 \"AppCycle\"，在隔离 worktree 路径下失败（与本票改动无关，合入主仓后正常）。",
    "[large-files-custom-folder-and-ai-radar-01] 若用户通过“选择目录”显式选择受保护目录（例如 ~/Downloads），当前逻辑会安全拒绝并提示错误且保留原目录/恢复默认状态；合入主仓后可在真实窗口下用 --nav cleanup 进一步视觉验收深浅色与中英文排版。",
    "[startup-launchd-plist-audit-and-export-01] 合入主仓后请在主控端运行 bundle.sh 与 --nav startup（zh-Hans/en、dark/light）Zero-Hijack 视觉验收，确认页头 3 枚按钮与行尾「复制配置 / Copy Plist」按钮的视觉对齐与宽窄适配。",
    "[startup-launchd-plist-audit-and-export-01] 在非主仓 worktree 目录（路径不含 AppCycle）下运行全量 cargo test -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 会因工作目录名称断言失败（与本票改动无关）。",
    "[runtime-snapshot-report-and-cli-export-01] crates/appcycle-core/src/tests_runtime.rs:116 的现有单测 native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 断言 cwd.contains(\"AppCycle\")，在不含 AppCycle 字样的隔离 worktree 目录（workflow-self-a1c91f2b）下会失败，合入主仓后应通过全量门禁，亦可后续在独立票中改为动态匹配当前仓库名。",
    "[runtime-snapshot-report-and-cli-export-01] UI 新增的「复制诊断 / Copy Report」与「导出 JSON / Export JSON」按钮已按深浅色主题与 whitespace_nowrap 规范接入，待主控合入后统一走 bundle.sh 与 Zero-Hijack 视觉快检。",
    "[apps-inventory-report-and-diagnostics-01] Visual inspection via bundle.sh + peekaboo on --nav apps (zh-Hans/en, dark/light) was intentionally deferred per isolation contract for post-merge verification on the main repo.",
    "[apps-inventory-report-and-diagnostics-01] In cargo test --locked -p appcycle-core, 283/284 passed; pre-existing tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof failed only because the isolated worktree path does not contain \"AppCycle\".",
    "[apps-inventory-report-and-diagnostics-01] format_app_diagnostics_markdown reports AppEntry::running state cleanly; optionally passing live runtime footprint bytes from AppCycleView.runtime.app_footprint_bytes(app.id) could enrich diagnostics further in a future iteration without changing the current spec signature.",
    "[core-test-stability-and-export-helpers-cleanup-01] 其他未在本票 owned_paths 范围内的模块（如 startup/audit.rs、proc_ports.rs、runtime/report.rs、scanner/report.rs、updates_report.rs、storage_trend_report.rs、brew_manage.rs）仍保留私有 escape_md_cell 或局部时间戳实现，后续可按需统一收敛至 fs_utils。",
    "[core-test-stability-and-export-helpers-cleanup-01] space_lens.rs 与 large_files/report.rs 的导出逻辑目前仍直接拼接单次时间戳文件名，本次按规格书仅在 history.rs 与 default_apps.rs 接入 unique_export_path 防同秒覆写；如需全量防覆写可在后续独立小单扩展。",
    "[core-test-stability-and-export-helpers-cleanup-01] 仅运行了 crates/appcycle-core 的 clippy（--no-deps）与全部 298 项单测；整个 workspace 范围的 clippy 与 --bin appcycle 门禁待合入主仓后统一跑全。",
    "[extensions-orphan-audit-and-export-01] crates/appcycle-core/src/lib.rs 做了 1 处最小可见性接线（mod extensions_clean -> pub mod extensions_clean），使桌面端 crate 可直接调用新增的 extensions_clean::report 导出函数而无需修改 760 行的 extensions.rs。",
    "[extensions-orphan-audit-and-export-01] 在隔离 worktree 目录运行全量 appcycle-core 测试时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因目录名不含 AppCycle 而失败（与本票无关）；定向 extensions 全部 6 项测试及 bin appcycle 的 report_actions 测试均全绿。",
    "[extensions-orphan-audit-and-export-01] 主仓合入后建议统一运行 scripts/bundle.sh 与 Zero-Hijack 视觉快检（验证 Startup -> 系统扩展 在中英文深浅色模式下的胶囊与按钮排版）。",
    "[migration-diff-report-and-checklist-01] crates/appcycle-core/src/tests_runtime.rs 的 native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 在隔离 worktree 路径（不含 \"AppCycle\" 子串）下会失败，属于既有的工作区路径断言，与本票无关。",
    "[migration-diff-report-and-checklist-01] 本票未执行 .app 打包与 Zero-Hijack 视觉截图，待合入主仓后统一进行批量视觉快检（含 720px 弹窗中英文深浅色模式下的导入差异按钮条与分类胶囊排版核验）。",
    "[storage-trend-view-modularize-and-cleanup-01] 主控合入后可运行 ./scripts/check.sh 及 Zero-Hijack --nav history（切换至空间增长趋势）复核视觉无回归。",
    "[startup-audit-modularize-and-calendar-trigger-01] crates/appcycle-core/src/startup/audit.rs 当前为 587 行（远低于 800 行硬红线，略高于任务单参考估算的 550 行），后续如继续扩展 Markdown 报告导出或更多 launchd 字段解析，可再拆出独立 report 子模块。",
    "[ui-cli-polish-slimmer-modal-brew-deps-and-help-01] 合入主仓后可由主控运行 Zero-Hijack 视觉快检，核对 Homebrew AutoDeps 窄窗下行尾「反查依赖 / Used By」按钮排版及瘦身确认框禁用态视觉样式。",
    "[UI QA #6] GPUI 当前未引入 pointer-events: none 渐变覆盖层，已在 app-detail-scroll 底部增加 pb(28px) 留白并以 border_strong 强化与底部操作栏的衔接层次；后续如需渐隐遮罩可评估在 GPUI 渲染层安全实现。",
    "[UI QA #6] apps_zh_dark (--nav apps, zh-Hans, dark) decision-gate 评分 visual_craft=2.57 (UNCERTAIN, exit_code=2)：详情页底部双行操作栏略显紧凑，且「关联文件与缓存」滚动区域底部边缘与操作栏衔接处可增加渐变遮罩或内边距以提升视觉层次。",
    "[UI QA #6] discover_zh_dark (--nav discover, zh-Hans, dark) decision-gate 评分 visual_craft=2.97 (UNCERTAIN, exit_code=2)：筛选胶囊与热搜标签在深色模式下同行排布略偏紧凑，空目录占位卡片可适当微调对比度。",
    "[rollback-vault-center-and-prune-01] src/i18n/startup.rs 新增 6 行最小匹配接线，将 PendingRoadmapConfirm::{PruneRollbacks, RestoreRollbackVault} 委托给 roadmap_confirm 中的双语文案辅助函数。",
    "[rollback-vault-center-and-prune-01] src/views/rollback_vault_view.rs 经 cargo fmt 格式化后为 731 行（通过全仓 <= 800 行护栏，但高于规格书建议的 520 行），后续如需进一步精简可拆出异步动作子模块。",
    "[rollback-vault-center-and-prune-01] 按隔离分支契约未执行 bundle.sh 或 peekaboo 视觉截图；合入主仓后需用 --nav history 验证中英文、深浅色下的回滚快照子标签页渲染。",
    "[command-palette-power-actions-01] 合入主仓后需按验收标准运行 Zero-Hijack 视觉快检（--nav apps 下中英文深浅色界面与 ⌘K 弹窗单行排版实机验收）。",
    "[command-palette-power-actions-01] 当前未对 RunDoctorCopyReport / CheckUpdatesNow 的异步 GPUI 调度链路做带 UI 窗口的集成测试，建议合入后在本地桌面环境触发一次 ⌘K 实际执行验证剪贴板写入与 Toast 提示。",
    "[command-palette-power-actions-01] 多 worktree 共享 CARGO_TARGET_DIR 时，旧分支 worktree 可能在 target/ 中留下陈旧的 appcycle-core 增量 rlib（fingerprint/mtime 错配导致主仓 cargo test 报虚假 E0432）。建议后续在合入门禁失败重试或 with-build-lock.sh 切换 worktree 时，考虑自动清理本仓 crate（如 cargo clean -p appcycle-core）而非整目录，同时也能避免增量缓存累积过大（本次释放了 22.6 GiB）。",
    "[brew-services-diagnostics-and-logs-01] 内置折叠控制台抽屉（src/views/brew_console.rs）按倒序（最新行在上）展示最近 80 条记录；当前已保留标准正序写入（摘要→stdout→stderr）以保证「复制日志 / Copy Log」符合时间顺序，若后续希望单次服务的 stdout+stderr 都达 40 行时顶部仍直接可见摘要标题，可在控制台视图增加分组卡片或调节展示条数。",
    "[brew-services-diagnostics-and-logs-01] 主控合入 bundle 后需在完整桌面环境跑 Zero-Hijack 视觉快检，验证 Brew Hub -> 后台服务 在中英文及深浅色主题下「日志 / Logs」「复制诊断 / Copy Diag」按钮的紧凑对齐与折叠控制台展开效果。",
    "[updates-changelog-preview-and-restore-all-01] 本次严格遵循隔离分支契约，未在本地打包 .app 或执行 Peekaboo 视觉验收；合入主仓后建议在 Dark/Light 与中英文模式下核验软件更新卡片按钮区、展开抽屉及已忽略汇总栏的紧凑排布。",
    "[updates-changelog-preview-and-restore-all-01] 当前按钮与汇总栏文案通过模块内 pick_for(loc, zh, en) 实现双语对齐，后续如统一收口至 src/i18n/updates.rs 可一并迁移。",
    "[cli-clean-automation-01] 按票面约束未修改 src/i18n/cli.rs；合入主仓后可在 help_text 中补充 appcycle clean 用法说明与对应单测。",
    "[cli-clean-automation-01] 隔离分支内仅执行定向 clippy、appcycle-core cleanup 与 appcycle cli 单测；合入主仓后需在主控运行全量 ./scripts/check.sh 验证。",
    "[runtime-focus-freeze-and-process-inspector-01] 单进程家族（process_count == 1）当前沿用原有不可展开样式，若需支持直接检视单进程命令行/工作目录，可在后续小票中为主行补充轻量检视触发入口；本次聚焦规格要求的已展开子进程明细行。",
    "[runtime-focus-freeze-and-process-inspector-01] 隔离分支内按契约未执行 scripts/bundle.sh 与 peekaboo 视觉截图验收，需在主仓合入后由主控执行 Zero-Hijack 深浅色与中英文 UI 视觉快检。",
    "[large-files-duplicate-radar-01] crates/appcycle-core/src/large_files/report.rs 的两处单测结构体字面量补充了 ..Default::default() 以适配 LargeFilesReport 新增的 duplicate_groups 字段。",
    "[large-files-duplicate-radar-01] 若扫描结果超过 200 项触发截断（items.truncate(effective_limit)），重复侦测目前基于截断后的 Top 200 大文件执行；若用户同时激活类型或陈旧度过滤，一键勾选会将所有重复组的冗余副本加入 selected_paths，但移除按钮按设计仅作用于当前可见项，后续可视需求决定是否增加「仅看重复大文件」筛选胶囊。",
    "[UI QA #8] 可在下一轮 Zero-Hijack 抽检中复验 runtime_en_dark.png 的 broken_media 指标（本次已通过 verify_guards.sh 与完整 check.sh，未重新执行 bundle 实拍）。",
    "[UI QA #8] runtime_en_dark.png 在 --no-scan 隔离启动下，部分应用家族行（WeChat、Antigravity、ego lite、1Password）左侧图标位为空白占位（未回退到如 Python/loginwindow 的首字母头像），导致 decision-gate 触发 broken_media=0.7201 (REJECT, exit_code=1)；但页面布局、新增 Freeze Heavy (1 · 593.8 MB) 按钮及排版均完整无遮挡（visual_craft=3.08）。",
    "[app-selective-reset-and-backup-01] crates/appcycle-core/src/residuals/reset.rs is currently 799 lines (within the 800-line guard); future additions should split its unit tests or backup helpers into a submodule.",
    "[app-selective-reset-and-backup-01] Pressed Esc in search_input.rs clears reset_confirm_app_id without resetting roadmap.reset_modal (opening another app re-initializes cleanly; Cancel/backdrop/completion clear reset_modal explicitly).",
    "[app-selective-reset-and-backup-01] Visual QA via scripts/bundle.sh and peekaboo was intentionally skipped in the isolated worker branch and should be run by the coordinator after merge.",
    "[app-selective-reset-and-backup-01] Future enhancement: add an in-app UI viewer/restore flow for reset-backups/manifest.json snapshots.",
    "[btm-audit-report-and-zombie-batch-clean-01] 合入主仓后需在真机 GUI 状态下跑 Zero-Hijack 视觉快检（确认 Startup -> BTM 视图顶部工具栏在窄窗口下按钮自适应换行与深浅色主题对比度）。",
    "[btm-audit-report-and-zombie-batch-clean-01] 批量清理用户级僵尸项当前为直接点击触发（已严格限定 ~/Library/LaunchAgents/ 且排除 com.apple. 与软链）；如需二次确认弹窗，可在后续迭代中为 PendingRoadmapConfirm 新增枚举分支。",
    "[universal-batch-slimmer-and-cli-01] AppEntry 在核心模型中无 is_system 字段，已在 scan_universal_apps 中以 app.protected || app.source == AppSource::System 及路径存在性替代过滤受保护系统应用。",
    "[universal-batch-slimmer-and-cli-01] 实际调用 macOS lipo/codesign 对真实 .app 执行 --apply --yes 的端到端 CLI 运行未在隔离分支内触发，留待主控合入后按需实测；核心扫描/安全跳过/Markdown 渲染与 CLI 参数/安全拦截均已通过单元测试。",
    "[tray-popover-freeze-and-quick-ops-01] 合入主仓后需通过 Zero-Hijack 在深浅色与中英文模式下复核托盘浮窗（364px 宽）及 --nav runtime 页面排版。",
    "[tray-popover-freeze-and-quick-ops-01] 当前端口保鲜仅在 !ports_scanned 时触发一次扫描以避免高频开销；若用户从未打开过“监听端口”页且之后新起开发端口，后续再次弹出浮窗时可考虑按 TTL（如 30s 节流）增量重扫端口。",
    "[settings-profile-backup-and-restore-01] appcycle_core::discover::pick_import_json_path / pick_export_json_path 当前对话框标题文案写死为自定义源提示，后续如需在非 owned_paths 的 discover.rs 中抽出带自定义 prompt 参数的重载，可让导出/导入弹窗提示更贴合配置档案语境。",
    "[settings-profile-backup-and-restore-01] 合入主仓后需按验收标准在主仓执行 Zero-Hijack --nav settings 的中英文深浅色模式视觉快检，确认配置档案卡片排版。",
    "[cleanup-item-peek-and-report-01] 本次隔离分支内按契约未执行 scripts/bundle.sh 打包与 peekaboo 真实桌面截图验收，合入主仓后可统一在暗色/浅色主题与中英文下做一次 Zero-Hijack 视觉快检，重点确认清理项内联抽屉展开后的行距与多标签徽标对齐。",
    "[cleanup-item-peek-and-report-01] 若用户完成一次系统清理删除操作，PEEK_STATE 中已缓存的路径快照不会自动失效，当前可通过抽屉右上角「重新扫描 / Refresh」手动刷新，后续如需自动同步可在清理执行完成后清理对应缓存键。",
    "[discover-batch-install-queue-01] crates/appcycle-core/src/discover.rs 中 install_discover_item 对 DiscoverSource::Formula 仍使用 is_valid_cask_token 校验，含 '+'/'/' 或大写字母的 Formula（如 gtk+3、tap/formula）在队列允许勾选但实际调用 brew install 时会被原函数拦截；遵循本票仅在 discover.rs 增加 pub mod queue; 的范围约束未改原函数，后续可统一改为 queue::is_valid_formula_token。",
    "[discover-batch-install-queue-01] DiscoverQueueEntry 按规格书未保留 download_url 字段；若本机无 Homebrew 且队列仅含 Cask，批量安装将返回提示需 Homebrew 或无直链错误，合入主仓后按需决定是否前置提示安装 Homebrew。",
    "[discover-batch-install-queue-01] 按契约未在隔离分支内执行 scripts/bundle.sh 与 peekaboo 视觉截图验收，需合入主仓后统一跑增量全量门禁与深浅色/中英文视觉快检。",
    "[brew-formula-pin-and-info-01] 合入主仓后需在真机热缓存上执行增量全量门禁与 Zero-Hijack 视觉快检（含 dark/light 与 zh-Hans/en 下 Leaves/AutoDeps/Casks 行尾按钮防折行及内联详情卡片排版检查）",
    "[brew-formula-pin-and-info-01] 可在后续迭代为内联详情卡片中的依赖胶囊增加一键跳转检视交互（当前为最多 12 枚只读胶囊 +N 折叠提示）",
    "[cli-startup-and-btm-audit-01] BTM 扫描（scan_btm_entries）与实际 launchd 启停（toggle_startup_item）涉及本机 sfltool/launchctl 系统状态，本次在隔离分支内通过单元测试验证了参数解析、筛选逻辑、安全护栏与 JSON 组装，未在真实用户 LaunchAgents 上执行写入式启停实操；合入主仓后可在真实环境做一次端到端只读 `--json`/`--markdown` 冒烟验证。",
    "[cli-startup-and-btm-audit-01] 当前仅运行了定向 CLI 单测（`cargo test --locked --bin appcycle cli`，24 passed / 63 filtered out），合入主仓后需按常规门禁运行全量 `./scripts/check.sh`。",
    "[cli-startup-and-btm-audit-01] 多 worktree 共享热 CARGO_TARGET_DIR 时，若旧基线 worktree 后于主仓构建 appcycle-core，其较新的 .rlib 与 .d 指纹可能导致主仓误判 appcycle-core 为 Fresh 并链接旧版符号；建议后续在合并门禁脚本或 with-build-lock.sh 中，对主仓合并检查前执行一次轻量 touch crates/appcycle-core/src/lib.rs（或仅清理 workspace 自身产物 cargo clean -p appcycle-core -p appcycle），既保留三方依赖热缓存又杜绝跨 worktree 脏缓存。",
    "[app-bundle-anatomy-lens-01] UI visual verification deferred to coordinator merge phase (Zero-Hijack --nav apps screenshot QA in dark/light and zh-Hans/en modes, per worker contract).",
    "[app-bundle-anatomy-lens-01] Optional future enhancement: detect additional nested framework/plugin resource localizations beyond top-level Resources and Frameworks/*.framework if needed.",
    "[reset-backup-vault-and-restore-01] 「重置配置备份」按规格在首次切换至该分段时异步加载 list_reset_backups()，切换前分段角标显示为 (0)；如需进入回滚快照页即显示真实计数，可在主控合入后于 trigger_load_rollback_vault 联动触发预加载。",
    "[reset-backup-vault-and-restore-01] 隔离分支内按契约未运行 scripts/bundle.sh 与 peekaboo 视觉截图，待合入主仓后统一跑全量门禁与中英文/深浅色 Zero-Hijack 视觉快检。",
    "[UI QA #11] 历史记录条目中的 title/detail 为持久化存储的写入时语言文本（时间戳与分类徽章已随当前语言实时本地化），如需历史条目正文跨语言动态切换，需后续演进改为结构化事件模板存储。",
    "[UI QA #11] 本次改动已通过 verify_guards.sh 与完整 check.sh 验证，未重复打包运行新一轮 Zero-Hijack 截图抽检，待主控下一批次视觉快检复核 visual_craft 得分。",
    "[UI QA #11] discover_zh_dark.png 在 --no-scan 初始空状态下 visual_craft=2.9565 (UNCERTAIN, exit_code=2)，无红线问题，空状态卡片留白较多导致视觉完成度略低于 3.0 阈值",
    "[UI QA #11] history_en_light.png 浅色模式下 visual_craft=2.9717 (UNCERTAIN, exit_code=2)，无红线问题、无裁切或遮挡，浅色卡片层次与对比度略逊于深色模式（且历史记录条目内容保留写入时语言）",
    "[universal-batch-slimmer-ui-01] 命令面板（command_palette.rs）暂未增加直达 CleanupSubTab::UniversalSlim 的快捷命令，合入主仓后可按需补充以避免本次并发修改 conflict。",
    "[universal-batch-slimmer-ui-01] 当前批量瘦身扫描通过 scan_universal_apps(..., None) 聚合统计受阻应用数量并展示运行中/非 ARM64 受阻项；若需在列表中同时展示商店/沙盒受阻应用详情，后续可扩展核心层扫描过滤参数。",
    "[universal-batch-slimmer-ui-01] 视觉快检（bundle.sh + peekaboo）按隔离分支契约留待合入主仓后由主控统一执行。",
    "[runtime-orphans-triage-and-report-01] src/views/runtime_orphans_extra.rs 当前为 548 行（远低于 800 行硬性护栏，但略高于任务单参考建议的 480 行，后续如继续扩充可拆出按钮/状态辅助子文件）。",
    "[runtime-orphans-triage-and-report-01] 本隔离分支未执行 .app 打包与 Zero-Hijack 视觉截图，待合入主仓后统一跑 `--nav runtime` 中英文与深浅色主题渲染验收。",
    "[default-apps-plan-import-and-restore-01] pick_import_json_path 目前沿用 discover.rs 中的既定文件选择器提示语；若需为默认应用方案定制专属提示语，可在后续单独票据中参数化 pick_import_json_path。",
    "[default-apps-plan-import-and-restore-01] 合入主仓后需在真机 macOS 上通过 Zero-Hijack 流程检查浅色/深色与中英文模式下的导入差异预览卡片视觉排版。",
    "[space-lens-breakdown-and-top-files-01] 在深层 Top 文件扫描中若单目录文件极多且触发 MAX_NODES=80_000 截断，当前静默返回已扫描到的 Top 10 结果；后续可视需求补充 truncated 标记提示用户。",
    "[space-lens-breakdown-and-top-files-01] 当前智能筛选切换仅作用于主列表（treemap 与类型占比条仍反映整目录全景构成），若后续需要联动筛选 treemap 可按需扩展。",
    "[apps-bulk-select-and-batch-uninstall-01] src/views/apps_page/bulk_ops.rs 当前 637 行（满足 <=800 行仓库护栏，略高于任务单中 <=550 行建议），后续如有需要可将弹窗子组件拆出。",
    "[apps-bulk-select-and-batch-uninstall-01] crates/appcycle-core/src/batch_uninstall.rs 当前 790 行（满足 <=800 行仓库护栏），后续若继续扩充单测可考虑将 #[cfg(test)] 拆入独立 tests_batch_uninstall.rs。",
    "[apps-bulk-select-and-batch-uninstall-01] 按隔离分支交付契约未在工人分支内打包 .app 或运行 peekaboo 视觉截图，需合入主仓后统一进行 --nav apps 中英文深浅色模式视觉快检。",
    "[apfs-snapshots-retention-prune-01] 合入主仓后可统一执行全量 ./scripts/check.sh 及 Zero-Hijack 后台视觉验收（检查深浅色主题与中英文下策略胶囊、预览文案与内联确认条渲染）。",
    "[apfs-snapshots-retention-prune-01] 若后续需支持自定义保留数量或按天保留，可直接扩展 ApfsRetentionPolicy 并复用 plan_apfs_retention 与内联确认框架。",
    "[project-purge-sort-search-and-report-01] 已按隔离交付契约跳过 .app 打包与 peekaboo 截图，合入主仓后可补做 Zero-Hijack 视觉快检（中英文 + 深浅色下开发者项目清理工具栏换行与按钮排版）。",
    "[cli-toolchain-audit-and-upgrade-01] 当前 --eco 过滤严格支持规格书列出的 9 类生态（npm/pnpm/bun/cargo/rustup/uv/pipx/go/gh），未把 inspect_installed_toolchains 中的 NVM 单独作为 --eco 筛选值暴露；如有需要后续可在 SUPPORTED_TOOLCHAIN_ECOSYSTEMS 中补充 nvm。",
    "[cli-toolchain-audit-and-upgrade-01] 本次单元与定向测试覆盖参数解析、生态过滤、Markdown 报告转义及空/异常升级短路；真实联网探测与包管理器现场升级路径未在离线单元测试中触发外部命令执行。",
    "[brew-hub-doctor-and-health-01] 主仓合入后建议执行 Zero-Hijack 视觉验收：打开 Discover -> Homebrew 控制台，检查中英文及深浅色模式下顶部「环境诊断 / Brew Doctor」按钮与内联诊断展开卡片的间距与滚动容器表现。",
    "[brew-hub-doctor-and-health-01] 如后续 `brew doctor` 出现多行建议命令或含环境变量导出的 PATH 修复指引，可在只读卡片中按需扩充多条命令列表预览（当前按规格仅提取首条白名单命令供一键复制）。",
    "[adopt-center-filter-and-brewfile-01] 隔离分支未运行 scripts/bundle.sh 与 peekaboo 视觉截图，待合入主仓后由主控执行增量全量门禁与中英文/深浅色 Zero-Hijack 视觉快检。",
    "[adopt-center-filter-and-brewfile-01] 本票严格限定在 owned_paths 内未修改 adopt_actions.rs；当前在点击遮罩与「取消」按钮时会重置策略筛选，若需在重新打开弹窗或启动批量接管后自动重置筛选，可在合入后于 open_batch_adopt_modal 补充接线。",
    "[runtime-ports-exposure-and-batch-release-01] 合入主仓后可补充 Zero-Hijack 视觉快检（检查端口页暗/亮双主题下暴露面徽章、筛选胶囊与批量释放按钮换行与对比度）。",
    "[runtime-ports-exposure-and-batch-release-01] 如需在后续迭代增强，可为批量释放成功事件接入 HistoryKind::Clean 操作历史记录及按 PID 合并展示其监听端口列表的 Tooltip。",
    "[history-filter-and-retention-prune-01] 合入主仓后由主控执行全量 scripts/check.sh 门禁及 Zero-Hijack 深浅色/中英文视觉验收（含 >30/>50 条记录下的保留裁剪按钮与空态重置态）。",
    "[history-filter-and-retention-prune-01] 当 history.json 通过老版本仅包含“X 天前”等非标准相对标签时，当前归类为 Older；如有历史样本出现此类格式可按需扩充解析分支。",
    "[updates-selective-batch-and-skip-running-01] 合入主仓后需补跑 --nav updates（zh-Hans/en、dark/light）Zero-Hijack 视觉验收与全量 ./scripts/check.sh",
    "[updates-selective-batch-and-skip-running-01] 当前「忽略选中」统一写入 settings.ignore_app 永久忽略规则，若后续需要可追加「仅跳过当前版本」切换项",
    "[updates-selective-batch-and-skip-running-01] 多选态与跳过运行中开关使用模块内 thread_local 状态，不跨应用重启持久化（未改动 settings schema）",
    "[startup-launchd-inspector-and-logs-01] 视觉布局尚未在隔离分支内执行真实窗口渲染与截图验收（遵循契约禁止跑 scripts/bundle.sh 与 peekaboo），合入主仓后需通过 Zero-Hijack 验证 --nav startup（zh-Hans/en、dark/light）下的行内抽屉排版、长命令行换行与按钮溢出表现。",
    "[startup-launchd-inspector-and-logs-01] src/views/startup_page/inspector_drawer.rs 当前 796 行（接近 800 行上限），后续若继续扩展抽屉内交互，建议将非 UI 状态机或单测拆至独立子模块。",
    "[runtime-sleep-blockers-inspector-01] Spec 中提及 HistoryKind::Runtime，但当前 crates/appcycle-core/src/models.rs 仅包含 Install/Update/Uninstall/Clean/Config；遵循 owned_paths 边界未修改 models.rs，暂复用 HistoryKind::Clean 记录终止历史（与 runtime_actions.rs 现有释放端口/强杀一致）。",
    "[runtime-sleep-blockers-inspector-01] 隔离分支内按契约未执行 scripts/bundle.sh 与 peekaboo 视觉验收，待主控合入后统一执行增量构建与 Zero-Hijack 深浅色视觉快检。",
    "[runtime-sleep-blockers-inspector-01] 可按需在后续票中补充命令面板直达「休眠拦截」页签或 CLI 导出支持。",
    "[cli-large-files-and-snapshots-ops-01] appcycle large-files 在传入 --kind/--stale-days/--duplicates 且同时传入 --limit 时，目前按规格先通过 scan_large_files/scan_large_files_in_custom_dir 取前 limit 项再过滤；若后续需要先过滤后截断，可在 core 层新增带过滤条件的扫描入口。",
    "[cli-large-files-and-snapshots-ops-01] appcycle snapshots 的 --apply 真实 tmutil 删除与 --dir 真实磁盘扫描未在单元测试中触发真实系统快照修改，合入主仓后可结合常规全量门禁做无损 dry-run 冒烟。",
    "[app-capabilities-schemes-inspector-01] src/views/app_detail_extra/capabilities.rs 经 cargo fmt 格式化后为 675 行（符合仓库 <= 800 行硬红线与 verify_guards.sh，但高于规格书参考建议的 <= 520 行，后续如需可继续拆分子渲染函数）；视觉截图验收与完整集成测试待主控合入后统一执行。",
    "[app-capabilities-schemes-inspector-01] 可在后续迭代为 URL Schemes 胶囊补充鼠标悬停提示或展示 CFBundleURLName / CFBundleTypeRole，以及对超大规模 CFBundleDocumentTypes 的按需重扫按钮。",
    "[UI QA #16] runtime_en_light（--nav runtime --lang en --appearance light）：新增第 4 枚「Sleep Blockers」子页签后，英文模式下左侧 4 个子页签与右侧工具按钮同处一行空间不足，导致左侧子页签折为 2 行且右侧按钮组垂直居中悬浮，触发 decision-gate ui-qa 的 layout_overlap_or_clip=0.4237 与 visual_craft=2.9433（肉眼复核无实际重叠、裁切或不可用）；建议将运行监控页签栏与右侧操作栏拆分为独立行或改为顶部对齐并收紧英文页签文案（关联票：runtime-sleep-blockers-inspector-01）。",
    "[discover-preinstall-preview-drawer-01] src/views/discover_page/preview_drawer.rs 为 499 行（满足 <= 800 行硬红线，但略高于规格书中建议的 420 行，若需可后续进一步精简）。",
    "[discover-preinstall-preview-drawer-01] UI 渲染与 Zero-Hijack 视觉快检（`--nav discover` 中英文与深浅色主题截图）未在隔离分支内执行，需在主仓合入后统一验收。",
    "[discover-preinstall-preview-drawer-01] `fetch_discover_install_preview` 的真实 `brew info --json=v2` 子进程分支未在本票单测中联调实测（单测已覆盖离线降级与 `merge_brew_package_info` 合并逻辑）。",
    "[brew-hub-tap-and-cleanup-preview-01] 主仓合入后需执行 Zero-Hijack 视觉快检（`--nav discover` 切至 Homebrew 控制台，核验中英文深浅色模式下的 Taps 行徽章/按钮与缓存清理干跑预演卡片排版）以及全量 `--bin appcycle` 测试。",
    "[brew-hub-tap-and-cleanup-preview-01] 由于移除了旧弹窗确认路径 `PendingRoadmapConfirm::BrewUntap` 与 `render_brew_taps_rows` 以满足 `-D warnings` 零死代码门禁，并发合入时请留意 `src/views/brew_hub_extra.rs`、`src/i18n/brew.rs`、`src/views/roadmap_state.rs`、`src/views/roadmap_confirm.rs` 与 `src/i18n/startup.rs` 的最小清理 diff。",
    "[extensions-pluginkit-toggle-and-orphan-batch-01] 隔离分支按契约未执行 scripts/bundle.sh 与 Zero-Hijack peekaboo 视觉截图，需合入主仓后统一查验 --nav startup（系统扩展页）在中英文及深浅色模式下的按钮对齐与内联确认条排版。",
    "[extensions-pluginkit-toggle-and-orphan-batch-01] 单元测试已覆盖 pluginkit 标识符校验/拦截分支与候选筛选/去重/缺失失败分类；真实 /usr/bin/pluginkit -e 启停及真实用户目录孤儿扩展移入废纸篓流程未在隔离单测中触发实机副作用。",
    "[storage-trend-forecast-and-compare-01] 在双基线区间对比模式下，render_kpi_row 第 4 个 KPI 标题仍沿用 src/i18n/storage_trend.rs 中的「距基线时长 / Since Baseline」（未修改非 owned_paths 的 i18n 文件），已通过对比目标行右侧区间徽章明确展示旧基线到新基线的正向时间跨度。",
    "[storage-trend-forecast-and-compare-01] 未在隔离分支内执行 scripts/bundle.sh 或 peekaboo Zero-Hijack 视觉截图，需在合入主仓后由主控在 --nav history 中英文深浅色模式下做视觉复检。",
    "[system-doctor-dashboard-01] 可在后续小票中为 `⌘K` 命令面板（`command_palette_actions.rs`）补充直接打开「设置 → 健康体检」的快捷条目；因不在本票 `owned_paths` 范围内暂未修改。",
    "[system-doctor-dashboard-01] 桌面端 GPUI 视图已通过编译、clippy 与纯逻辑单测；实际 `.app` 打包及 `--nav settings` Zero-Hijack 视觉截图验收留待主控合入主仓后统一执行。",
    "[migration-full-stack-bundle-01] Esc 键在 src/search_input.rs 关闭换机弹窗时未同步调用 clear_bundle_import_state()（遵循 owned_paths 隔离未改动该文件），主仓合入后可按需补齐一致清理。",
    "[migration-full-stack-bundle-01] 按隔离分支契约未在 worker 内运行 scripts/bundle.sh 与 peekaboo 视觉验收；合入主仓后建议对换机弹窗在导出一排换行及全栈摘要卡展开状态下的 620px 最大高度排版做一次 Zero-Hijack 视觉快检。",
    "[migration-full-stack-bundle-01] 多 worktree 复用主仓共享 CARGO_TARGET_DIR（scripts/with-build-lock.sh）时，若并行 worktree 基于较旧 commit 编译了 appcycle-core，其产物 mtime 会晚于主工作区已合并的新增模块（如 doctor::remediation、migration::bundle），导致 Cargo 增量指纹误复用旧版 libappcycle_core.rlib。建议后续在主控合入验收前对 workspace crate 执行 cargo clean -p appcycle-core 或在 scripts/with-build-lock.sh 中为不同 worktree 隔离/清理本地 workspace 产物指纹。",
    "[runtime-open-files-and-single-proc-inspector-01] Zero-Hijack 视觉快检（--nav runtime 下中英文与深浅色单进程家族检视与打开文件面板排版验证）按契约留待主控合入后统一执行",
    "[runtime-open-files-and-single-proc-inspector-01] 若需在打开文件列表为外置卷宗新增整卷筛选或一键定位挂载卷根路径，可作为后续增量优化推进",
    "[cli-ports-exposure-and-sleep-blockers-01] src/cli_runtime_ext.rs 含完整单元测试共 741 行（满足 ≤ 800 行仓库硬护栏，后续若继续扩展更多运行态子命令建议再拆测试/渲染子模块）；单元测试严格遵循无副作用原则，未在单测中对本机进程执行真实 terminate_single_process 查杀或强制依赖本机 pmset 活跃断言，可在合入主仓后结合真机 CLI 冒烟（appcycle ports --exposed --markdown / appcycle ps --sleep-blockers --markdown）做一次人工确认。",
    "[core-guards-modularize-and-formula-fix-01] crates/appcycle-core/src/discover.rs 当前为 796 行，后续新增 Discover 功能或单测建议将其拆分至 crates/appcycle-core/src/discover/ 子模块（如 tests.rs 或 github.rs）。",
    "[core-guards-modularize-and-formula-fix-01] scripts/verify_guards.sh 的第 3 项检查仅按文件名 starts_with(\"tests\") 跳过单测文件，本票通过给 *_tests.rs 顶部保留 #[cfg(test)] 保持兼容；后续若需统一支持 *_tests.rs 命名约定，可在专门护栏票中扩展 verify_guards.sh。",
    "[updates-toolchain-inventory-drawer-01] 若用户先展开抽屉再等待后台在线检查更新完成，需点击抽屉右上角「刷新」以同步最新的 target_version；后续可考虑在 updates 变更时自动触发一次轻量化重关联。",
    "[updates-toolchain-inventory-drawer-01] Rustup 由 inspect_installed_toolchains 单独计数，而 collect_all_installed_tools 仅探测各语言包清单，因此点击 Rustup 徽章时会显示空筛选提示并提供「全部」复位按钮。",
    "[updates-toolchain-inventory-drawer-01] 本隔离分支按契约未执行打包与 Zero-Hijack 截图，合入主仓后需通过 --nav updates 验收中英文与深浅色排版。",
    "[ui-modularize-esc-consistency-and-palette-01] src/views/command_palette_actions.rs 当前为 788 行（已满足 <= 800 行红线），后续若继续扩展命令表或单测，建议将 #[cfg(test)] 拆至独立测试文件。",
    "[ui-modularize-esc-consistency-and-palette-01] src/views/runtime_page/sleep_blockers.rs 做了 1 行最小接线改动（将 trigger_refresh_sleep_blockers 可见性从 pub(super) 调整为 pub(crate)），供 command_palette.rs 调用。",
    "[ui-modularize-esc-consistency-and-palette-01] 换机迁移弹窗 Esc 清理与真实窗口交互渲染（Zero-Hijack / Peekaboo）按契约留待合入主仓后统一视觉快检。",
    "[core-export-helpers-unify-and-dedup-01] extensions_clean/report.rs 保留了含 sanitize_terminal_text 终端安全清洗的私有 sanitize_md_cell，未与 escape_markdown_cell 强行合并以免削弱控制字符/ANSI 过滤。",
    "[core-export-helpers-unify-and-dedup-01] 7 个导出模块中各自重复的 ensure_export_dir / ensure_real_export_dir 目录非软链校验逻辑，后续可考虑进一步收敛至 fs_utils。",
    "[cli-apps-inventory-and-inspect-01] 合入主仓后，可在 src/i18n/cli.rs 的 help_text 中补充 `appcycle apps` / `appcycle apps inspect` 用法说明，并在 src/cli.rs 的 help_text_switches_between_locales_and_lists_core_commands 单测中同步校验（本票按契约未触碰被在途票占用的 src/i18n/cli.rs）。",
    "[cli-apps-inventory-and-inspect-01] 合入主仓后按统一流程补充全量 `./scripts/check.sh` 与无头 CLI 实机烟测（如 `appcycle apps --sort size --limit 5 --markdown` 与 `appcycle apps inspect <target> --security --json`）。",
    "[runtime-memory-cpu-telemetry-sparklines-01] 合入主仓后需通过 Zero-Hijack 视觉快检（--nav runtime 在 zh-Hans/en 与 dark/light 下）核验三联卡 Sparkline 柱状对齐、活跃负载卡「复制趋势」与「恢复全部冻结」并存时的截断表现。",
    "[runtime-memory-cpu-telemetry-sparklines-01] 若后续需要更细粒度的时间轴回溯，可在 TelemetryPoint 或交互层补充悬停 Tooltip 展示单柱采样时间戳与瞬时数值。",
    "[ui-vault-preload-trend-kpi-and-peek-sync-01] src/views/rollback_vault_view/reset_backups.rs 拆分测试后经标准 rustfmt 格式化为 740 行（已满足 <= 800 行硬红线且较原 792 行减少 52 行），但未强行压到 <= 680 行；如需进一步降至 <= 680 行，后续可将文案生成辅助（confirm_copy/restore_outcome_copy/delete_outcome_copy）继续拆入独立子模块。",
    "[ui-vault-preload-trend-kpi-and-peek-sync-01] src/app_actions_clean.rs 中实际执行系统清理选中项的方法名为 run_cleanup（规格书描述中称为 clean_selected_items），已在 run_cleanup 路径完成 Peek 缓存失效接线；clean_app_cache 与 clean_pending_removal 处理应用残留，未并入 cleanup_items 的 Peek 失效范围。",
    "[ui-vault-preload-trend-kpi-and-peek-sync-01] 未在隔离分支内执行 .app 打包与 peekaboo 真实渲染截图验证（按契约留待合入主仓后统一检查）。",
    "[custom-sources-github-autofill-and-health-01] 真实公网 GitHub API 识别与 HTTPS HEAD/Range 探活以及 --nav discover 打开管理自定义源弹窗的中英文/深浅色视觉验收需在合入主仓后由主控执行。",
    "[custom-sources-github-autofill-and-health-01] 若后续需要针对单条自定义源在行内单独重测或悬浮展示具体 HTTP 失败原因细节，可在 health.rs 徽章 tooltip 扩展。",
    "[cli-brew-ops-and-diagnostics-01] appcycle brew info <pkg> 当前按先 Formula 后 Cask 顺序探测；若后续需要显式区分同名 Formula/Cask，可按需增加 --formula / --cask 选项。",
    "[cli-brew-ops-and-diagnostics-01] appcycle brew services 目前复用 inspect_brew_inventory() 并发采集全量字段；若后续追求极致低延迟，可在 appcycle-core 抽离仅拉取 brew services list 的轻量函数。",
    "[large-files-folder-hotspots-and-dup-filter-01] src/views/large_files_view/hotspots.rs 总行数（含单元测试）为 424 行（其中生产代码约 310 行，远低于 800 行硬红线，略高于规格中建议的 400 行）；后续如继续扩充可视化交互，可将单测或卡片子渲染进一步拆薄。",
    "[large-files-folder-hotspots-and-dup-filter-01] 热点目录卡片「Space Lens / 空间透视」直达跳转与中英文/深浅色排版待主控合入后统一执行 Zero-Hijack 视觉验收。",
    "[apps-linked-ecosystem-lens-01] Spec 中提及的 SystemExtensionItem 在仓库实际领域模型中命名为 appcycle_core::extensions::ExtensionItem，已按实际类型精确对齐实现。",
    "[apps-linked-ecosystem-lens-01] 按照隔离分支契约，未在 worker 内执行 scripts/bundle.sh 或 peekaboo 视觉验收；合入主仓后需由主控执行全量门禁与 --nav apps（zh-Hans/en、dark/light）Zero-Hijack 视觉验收。",
    "[apps-linked-ecosystem-lens-01] 后续可扩展单条启动项/扩展的在 Finder 中显示快捷按钮，或支持详情页就地触发 BTM 关联启动项联动刷新。",
    "[default-apps-uti-inspector-and-category-filter-01] src/views/default_apps_view/probe_bar.rs 当前 654 行（含约 115 行单元测试），严格满足 <= 800 行硬红线，但略高于规格书建议的 460 行（主要由 rustfmt 垂直展开 GPUI 链式布局引起），后续可按需再提布局 helper。",
    "[default-apps-uti-inspector-and-category-filter-01] 按隔离分支契约未运行 scripts/bundle.sh 与 peekaboo 视觉验收，合入主仓后需执行全量门禁 ./scripts/check.sh 及深浅色/中英文 Zero-Hijack 视觉快检。",
    "[uninstall-modal-residual-picker-and-backup-01] Esc 键关闭弹窗路径（src/search_input.rs）未在 owned_paths 内改动；若用户按 Esc 关闭后立即再次打开同一 app_id 的卸载弹窗，thread_local! 状态将沿用上次勾选状态（跨应用打开或通过取消/遮罩/确认关闭均会自动重置），后续可在主仓合入时按需补接重置钩子。",
    "[uninstall-modal-residual-picker-and-backup-01] 主控合入后可在共享热缓存上执行 scripts/bundle.sh 与 Zero-Hijack 视觉验收（中英文、深浅色弹窗 520px 排版与滚动列表截断检查）。",
    "[uninstall-modal-residual-picker-and-backup-01] 当用户在弹窗同时勾选多个关联应用并开启卸载前备份时，当前按主目标应用（modal.app_id）的已选非共享配置执行备份（可覆盖主应用与被勾选关联应用独占的共享配置），后续可按需扩展为对所有被勾选关联应用逐一备份。",
    "[security-audit-duplicate-prune-and-detail-drawer-01] UI 视觉截图（Zero-Hijack + peekaboo）留待合入主仓后统一验收。",
    "[security-audit-duplicate-prune-and-detail-drawer-01] `crates/appcycle-core/src/security_audit/triage.rs` 当前为 798 行（符合 <= 800 行护栏），后续若继续扩展更多 Entitlements 规则或单测建议拆出独立子模块。",
    "[security-audit-duplicate-prune-and-detail-drawer-01] 重复副本去重完成后的本地缓存刷新暂沿用内存状态同步（`self.apps`、`roadmap.security_audit.report`、`reclaimed_total_bytes`、`volume_space`、`HistoryKind::Uninstall`），未额外触发全量快照写盘。",
    "[space-lens-multi-select-and-quick-bookmarks-01] src/views/space_lens_view/batch_bookmarks.rs 当前为 784 行（已满足 <= 800 行红线），后续若继续扩展多选或书签交互可进一步拆分测试或纯辅助函数。",
    "[space-lens-multi-select-and-quick-bookmarks-01] 多选与书签胶囊均使用双语文本与既有语义色板（accent/danger/surface），合入主仓后可结合 Zero-Hijack 视觉快检确认实际宽窄窗口下的换行排布效果。",
    "[UI QA Batch #22] APPCYCLE_FAST_BUNDLE=1 scripts/bundle.sh 失败 (24.8s): ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^ no `save_space_bookmarks` in `space_lens`\n   |     |                        |\n   |     |                        no `remove_space_bookmark` in `space_lens`\n   |     no `plan_space_batch_delete` in `space_lens`\n\nFor more information about this error, try `rustc --explain E0432`.\nerror: could not compile `appcycle` (bin \"appcycle\") due to 3 previous errors\n",
    "[doctor-history-trend-and-diff-01] crates/appcycle-core/src/doctor/history.rs (554 lines) and src/views/doctor_view/history_strip.rs (468 lines) pass the 800-line hard guard, though they exceed the 420-line soft target in the spec mainly due to comprehensive inline #[cfg(test)] suites and cargo fmt multi-line expansion.",
    "[doctor-history-trend-and-diff-01] Isolated worker did not run scripts/bundle.sh or peekaboo visual QA per contract; run Zero-Hijack visual verification on Settings -> Doctor (zh-Hans/en, dark/light) after merging the bundle.",
    "[cli-updates-and-purge-automation-01] src/cli_updates.rs 当前为 688 行（满足仓库 verify_guards.sh 的 <= 800 行硬红线，但高于规格书提及的 500 行参考上限；主因根包未直接依赖 serde 需手写字段序列化与完整单测夹具，后续可将 CliUpdatesApplyReport 下沉至 appcycle-core 并启用 #[derive(Serialize)] 以进一步瘦身）。",
    "[cli-updates-and-purge-automation-01] 按契约未修改已达 790 行的 src/i18n/cli.rs，help_text() 中 updates/purge 的新增选项文案需在后续拆分 i18n/cli 模块时同步补齐。",
    "[cli-updates-and-purge-automation-01] 真实升级执行（upgrade_homebrew_package / upgrade_toolchain_item_to）与磁盘清理（clean_purge_artifacts）属于外部副作用路径，分支内单测仅覆盖参数解析、过滤、安全拦截与规划分类，未在真实环境触发变更。",
    "[universal-slimmer-preview-and-sort-filter-01] src/views/universal_slim_view/actions.rs 添加了 1 行 #[cfg(test)] 于 visible_candidates 以消除 --all-targets 下的 dead_code 告警并保留现有单测。",
    "[universal-slimmer-preview-and-sort-filter-01] src/views/universal_slim_view/inspect_drawer.rs 受 rustfmt 链式排版影响为 726 行（满足全仓 <=800 行硬红线，高于规格书 440 行软预估），后续可按需再拆出独立 filter_bar 子模块。",
    "[universal-slimmer-preview-and-sort-filter-01] trigger_quit_running_slim_app 在 quit_app 返回 Ok(()) 后乐观将 view.apps 对应项 running 置为 false 并触发重扫；若个别应用退出异步延迟，后续可补一次进程存活校验。",
    "[universal-slimmer-preview-and-sort-filter-01] 遵循隔离分支约定未执行 bundle.sh 与 peekaboo，合入主仓后需由主控执行 --nav cleanup 中英文深浅色 Zero-Hijack 视觉快检。"
  ],
  "rounds": [
    {
      "round": 1,
      "kind": "round",
      "count": 3,
      "visual_qa": "累计满 3 票 UI 改动后自动触发批量快检",
      "delivered_total": 3,
      "at": "2026-12-31T20:33:37+08:00"
    },
    {
      "round": 2,
      "kind": "round",
      "count": 3,
      "visual_qa": "MINOR: Batch #1 共抓取 4 张隔离截图并完成 decision-gate (ui-qa) 评测（无残留隔离进程）：1) history_zh_dark: PASS, visual_craft=3.20, exit_code=0；2) apps_en_dark: REJECT (layout_overlap_or_clip=0.803), visual_cr",
      "delivered_total": 6,
      "at": "2026-12-31T20:44:37+08:00"
    },
    {
      "round": 3,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #2 Zero-Hijack 视觉快检全部 PASS（4/4，无残留隔离进程）：\n1. discover_zh_dark (--nav discover --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.01, exit_code=0\n2. discover_en_li",
      "delivered_total": 9,
      "at": "2026-12-31T20:53:33+08:00"
    },
    {
      "round": 4,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #3 Zero-Hijack UI 视觉快检全部 PASS（4/4，exit_code 均为 0，平均 visual_craft 3.19/4.0，已验证无残留隔离进程）：runtime_zh_dark.png PASS (visual_craft=3.03, exit_code=0)；cleanup_zh_dark.png PASS (visu",
      "delivered_total": 12,
      "at": "2026-12-31T21:01:24+08:00"
    },
    {
      "round": 5,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #4 Zero-Hijack 视觉快检全部 PASS（4/4，零崩溃、零白屏、零遮挡/裁切，隔离进程已彻底清理）：\n- history_zh_dark (--nav history --lang zh-Hans --appearance dark): PASS | visual_craft=3.18 | exit_code=0\n- cleanup",
      "delivered_total": 15,
      "at": "2026-12-31T21:12:51+08:00"
    },
    {
      "round": 6,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #5 Zero-Hijack 视觉快检全部通过（4/4 PASS，无残留隔离进程）：\n1. runtime_zh_dark (--nav runtime --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.07, exit_code=0；新增「复制诊断」「导出 JSON」",
      "delivered_total": 18,
      "at": "2026-12-31T21:21:20+08:00"
    },
    {
      "round": 7,
      "kind": "round",
      "count": 3,
      "visual_qa": "MINOR: Batch #6 Zero-Hijack 抽检 4 组视图（零崩溃/白屏/严重遮挡/文字裁切，所有 fail_reasons 均为空，隔离进程已全部清理）：apps_zh_dark: UNCERTAIN (visual_craft=2.57, exit_code=2); history_en_light: PASS (visual_craft=3.17, e",
      "delivered_total": 21,
      "at": "2026-12-31T21:28:34+08:00"
    },
    {
      "round": 8,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #7 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）：\n1. history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.13, exit_code=0（清晰呈现新增「回滚快照」子标签页，",
      "delivered_total": 24,
      "at": "2026-12-31T21:36:50+08:00"
    },
    {
      "round": 9,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #7 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）：\n1. history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.13, exit_code=0（清晰呈现新增「回滚快照」子标签页，",
      "delivered_total": 27,
      "at": "2026-12-31T21:43:21+08:00"
    },
    {
      "round": 10,
      "kind": "round",
      "count": 3,
      "visual_qa": "MINOR: Batch #8 Zero-Hijack 抽检完成（4 张截图，隔离进程已全部清理）：1) updates_zh_dark.png: PASS, visual_craft=3.12, exit_code=0；2) runtime_en_dark.png: REJECT (broken_media=0.7201, --no-scan 下部分应用图标位留空), ",
      "delivered_total": 30,
      "at": "2026-12-31T21:50:39+08:00"
    },
    {
      "round": 11,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #9 Zero-Hijack 视觉快检完成（共 4 张截图，均正常渲染且隔离进程已全部清理）：apps_zh_dark: UNCERTAIN (visual_craft=2.83, exit_code=2, fail_reasons=[]); startup_zh_dark: PASS (visual_craft=3.15, exit_code=",
      "delivered_total": 33,
      "at": "2026-12-31T21:56:57+08:00"
    },
    {
      "round": 12,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #10 Zero-Hijack UI QA 4/4 PASS (all exit_code=0, isolated processes verified cleaned): settings_zh_dark=PASS (visual_craft=3.24), cleanup_zh_dark=PASS (visual_craft=3.23, 「复制",
      "delivered_total": 36,
      "at": "2026-12-31T22:08:21+08:00"
    },
    {
      "round": 13,
      "kind": "round",
      "count": 3,
      "visual_qa": "MINOR: Batch #11 Zero-Hijack 视觉抽检共抓取 4 张截图（均已清理隔离进程，无残留）：1) discover_zh_dark.png (--nav discover --lang zh-Hans --appearance dark): verdict=UNCERTAIN, visual_craft=2.9565, exit_code=2, fa",
      "delivered_total": 39,
      "at": "2026-12-31T22:26:30+08:00"
    },
    {
      "round": 14,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #12 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）：cleanup_zh_dark.png (PASS, visual_craft=3.17, exit_code=0，可见新增「二进制瘦身」子标签且单行无溢出)；runtime_en_dark.png (PASS, visual_craft=3.13, exit_code",
      "delivered_total": 42,
      "at": "2026-12-31T22:34:48+08:00"
    },
    {
      "round": 15,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #13 Zero-Hijack 视觉快检全部通过（4/4 PASS，所有隔离进程已彻底清理）：\n- cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): PASS | visual_craft=3.17 | exit_code=0\n- cleanup_en_light ",
      "delivered_total": 45,
      "at": "2026-12-31T22:42:44+08:00"
    },
    {
      "round": 16,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #13 Zero-Hijack 视觉快检全部通过（4/4 PASS，所有隔离进程已彻底清理）：\n- cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): PASS | visual_craft=3.17 | exit_code=0\n- cleanup_en_light ",
      "delivered_total": 48,
      "at": "2026-12-31T22:47:57+08:00"
    },
    {
      "round": 17,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: 4/4 PASS (mean visual_craft=3.21): cleanup_zh_dark=PASS(3.12, exit=0), discover_en_dark=PASS(3.17, exit=0), apps_zh_light=PASS(3.26, exit=0), cleanup_en_light=PASS(3.29, exit=0). Z",
      "delivered_total": 51,
      "at": "2026-12-31T22:54:51+08:00"
    },
    {
      "round": 18,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #15 Zero-Hijack 视觉快检全部 PASS（4/4，exit_code=0，无残留隔离进程）：runtime_zh_dark.png PASS (visual_craft=3.04, exit_code=0)；history_zh_dark.png PASS (visual_craft=3.18, exit_code=0，二级筛选栏与",
      "delivered_total": 54,
      "at": "2026-12-31T23:10:37+08:00"
    },
    {
      "round": 19,
      "kind": "round",
      "count": 3,
      "visual_qa": "MINOR: Batch #16 Zero-Hijack 视觉快检（4 张截图，隔离进程已全部清理）：startup_zh_dark PASS (visual_craft=3.19, exit_code=0)；runtime_zh_dark PASS (visual_craft=3.18, exit_code=0)；runtime_en_light REJECT (vis",
      "delivered_total": 57,
      "at": "2026-12-31T23:19:26+08:00"
    },
    {
      "round": 20,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #17 Zero-Hijack 视觉快检全部通过（4/4 PASS，exit_code=0，无残留隔离进程）：discover_zh_dark.png PASS (visual_craft=3.10, exit_code=0)；discover_en_light.png PASS (visual_craft=3.14, exit_code=0)；",
      "delivered_total": 60,
      "at": "2026-12-31T23:29:28+08:00"
    },
    {
      "round": 21,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #18 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃/白屏/遮挡/裁切，隔离进程已彻底清理）：\n- history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.20, exit_code=0",
      "delivered_total": 63,
      "at": "2026-12-31T23:42:12+08:00"
    },
    {
      "round": 22,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #18 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃/白屏/遮挡/裁切，隔离进程已彻底清理）：\n- history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.20, exit_code=0",
      "delivered_total": 66,
      "at": "2026-12-31T23:50:23+08:00"
    },
    {
      "round": 23,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #19 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃、白屏、遮挡或文字裁切，隔离进程已全部清理）：\n- runtime_dark_zh (--nav runtime --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.06, exit_code=0\n-",
      "delivered_total": 69,
      "at": "2026-12-31T23:56:15+08:00"
    },
    {
      "round": 24,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #20 Zero-Hijack 视觉快检（4/4 PASS，无残留进程）：runtime_zh_dark (--nav runtime, zh-Hans, dark) PASS visual_craft=3.05 exit_code=0；history_en_dark (--nav history, en, dark) PASS visual_c",
      "delivered_total": 72,
      "at": "2027-01-01T00:06:46+08:00"
    },
    {
      "round": 25,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #20 Zero-Hijack 视觉快检（4/4 PASS，无残留进程）：runtime_zh_dark (--nav runtime, zh-Hans, dark) PASS visual_craft=3.05 exit_code=0；history_en_dark (--nav history, en, dark) PASS visual_c",
      "delivered_total": 75,
      "at": "2027-01-01T00:19:43+08:00"
    },
    {
      "round": 26,
      "kind": "round",
      "count": 3,
      "visual_qa": "PASS: Batch #21 Zero-Hijack UI 快检全部通过（4/4 PASS，隔离进程已全部清理）：\n- cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.19, exit_code=0\n- apps_en_dark",
      "delivered_total": 78,
      "at": "2027-01-01T00:27:27+08:00"
    },
    {
      "round": 27,
      "kind": "round",
      "count": 3,
      "visual_qa": "构建异常已挂账 (24.8s)",
      "delivered_total": 81,
      "at": "2027-01-01T00:39:21+08:00"
    }
  ],
  "cleanup_batches_done": 8,
  "ui_since_last_qa": 2,
  "pending_round_items": [
    {
      "id": "universal-slimmer-preview-and-sort-filter-01",
      "slug": "universal-slimmer-preview-and-sort-filter",
      "title": "Universal 二进制瘦身工作台升级：行内 Mach-O 分片明细抽屉、多维排序与一键退出运行中应用",
      "commit_sha": "9fcd85ab51bfabba3553afd79685f2d055e592b2",
      "gate": "guards+check.sh",
      "duration": "590.7s",
      "touches_ui": true,
      "summary": "已完成 universal-slimmer-preview-and-sort-filter-01 端到端实现与验证：在 crates/appcycle-core/src/slimmer/inspect.rs 实现安全遍历 .app/Contents 的逐文件 Fat Mach-O 透视（跳过软链、深度<=10、节点<=12000、Top 40 截断）、4 维状态快筛与 4 维排序、Markdown 明细导出及 6 组核心单测；在 src/views/universal_slim_view/ 落地筛选排序条、行尾「优雅退出 / Quit」与「明细 / Inspect」按钮及行内 Mach-O 分片明细抽屉（含占比微条、复制明细、Finder 定位与 Top 12 / 全部切换）。已通过 verify_guards.sh、cargo fmt --check、全工作区 clippy (-D warnings)、appcycle-core 全量单测（557 passed）与 universal_slim_view 定向单测（6 passed），并导出且验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    }
  ],
  "recent_ui_tickets": [
    {
      "id": "doctor-history-trend-and-diff-01",
      "slug": "doctor-history-trend-and-diff",
      "title": "全机健康体检历史趋势与前后对比工作台（分数变化趋势条 + 已解决/新增诊断项差分）",
      "commit_sha": "ec828d1ee122a7d1a3ddc79a8535a5d02c9f189a",
      "gate": "guards+check.sh",
      "duration": "482.8s",
      "touches_ui": true,
      "summary": "Completed doctor-history-trend-and-diff-01 via TDD: implemented DoctorHistoryEntry persistence (0o600 atomic nofollow write at ~/Library/Application Support/AppCycle/doctor-history.json, 30-entry cap, symlink/corrupt-JSON resilience) and pure diff engine (diff_doctor_with_previous, latest_diff_from_history) in crates/appcycle-core/src/doctor/history.rs; added cached GPUI history trend bar strip (last 14 runs), score/disk delta badges, resolved/added collapsed summary lines, and bilingual Clear action in src/views/doctor_view/history_strip.rs with minimal wiring in src/views/doctor_view.rs. All guards, fmt, workspace clippy, 22 core doctor tests, and 5 UI doctor_view tests passed; exported verified git bundle.",
      "ui_qa_views": [
        "--nav settings"
      ]
    },
    {
      "id": "universal-slimmer-preview-and-sort-filter-01",
      "slug": "universal-slimmer-preview-and-sort-filter",
      "title": "Universal 二进制瘦身工作台升级：行内 Mach-O 分片明细抽屉、多维排序与一键退出运行中应用",
      "commit_sha": "9fcd85ab51bfabba3553afd79685f2d055e592b2",
      "gate": "guards+check.sh",
      "duration": "590.7s",
      "touches_ui": true,
      "summary": "已完成 universal-slimmer-preview-and-sort-filter-01 端到端实现与验证：在 crates/appcycle-core/src/slimmer/inspect.rs 实现安全遍历 .app/Contents 的逐文件 Fat Mach-O 透视（跳过软链、深度<=10、节点<=12000、Top 40 截断）、4 维状态快筛与 4 维排序、Markdown 明细导出及 6 组核心单测；在 src/views/universal_slim_view/ 落地筛选排序条、行尾「优雅退出 / Quit」与「明细 / Inspect」按钮及行内 Mach-O 分片明细抽屉（含占比微条、复制明细、Finder 定位与 Top 12 / 全部切换）。已通过 verify_guards.sh、cargo fmt --check、全工作区 clippy (-D warnings)、appcycle-core 全量单测（557 passed）与 universal_slim_view 定向单测（6 passed），并导出且验证隔离 git bundle。",
      "ui_qa_views": [
        "--nav cleanup"
      ]
    }
  ]
}
LEDGER_STATE_END -->

## 当前状态
- **演化分支**：`auto-evolve/20261231`
- **基准分支**：`dev`
- **启动时间**：`2026-12-31T20:18:17+08:00`
- **最近完成轮次**：`27`
- **已交付项数**：`82`
- **已剥离黑名单项数**：`1`
- **延迟视觉验收队列数**：`0`
- **待收官清零挂账数**：`205`

## 已交付的功能
| # | ID | 标题 | Commit | 门禁 | 耗时 | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `history-audit-export-01` | 操作历史累计释放统计与 Markdown/JSON 审计导出 | `7236c9cf` | guards+check.sh | 232.6s | 完成票据 history-audit-export-01：加固 history.rs 原子防软链写入（0o600），新增 delta 解析、HistorySummary 历史累计释放统计、双语 Markdown/JSON 审计格式化及安全导出至 ~/Downloads；升级 history_page.rs 展示累计已释放统计与会话副文案、头部复制 Markdown/导出 JSON 按钮及单条摘要复 |
| 2 | `slimmer-dryrun-pure-macho-01` | Universal 二进制纯 Rust Mach-O Fat 解析与瘦身前空间预估 | `6c031411` | guards+check.sh | 267.4s | 完成 slimmer-dryrun-pure-macho-01：在 crates/appcycle-core/src/slimmer.rs 中实现纯 Rust Mach-O Fat32/Fat64 头解析（parse_fat_macho_reclaim_bytes、inspect_universal_macho_slice_bytes）并替换 /usr/bin/lipo -info 子进程探测，新 |
| 3 | `system-doctor-cli-01` | 全机健康体检引擎与 `appcycle doctor` CLI | `a8c5b5e8` | guards+check.sh | 694.9s | 已完成单票 `system-doctor-cli-01`：在 `crates/appcycle-core/src/doctor.rs` 实现确定性全机健康评分与诊断引擎（`evaluate_doctor_report`、`run_system_doctor`、`render_doctor_markdown`），并在 `src/cli_doctor.rs`、`src/cli.rs` 与 `src/i |
| 4 | `default-apps-batch-export-01` | 默认应用开发者类型扩展、一键批量设编辑器与方案导出 | `31931e43` | guards+check.sh | 242.0s | 完成单票 default-apps-batch-export-01：在 crates/appcycle-core/src/default_apps.rs 新增 yaml/xml/csv/shell/html/svg 6 个开发者与媒体 UTI 槽位及双语标签，实现 is_code_text_slot、common_code_editor_candidates、BatchDefaultResult/ |
| 5 | `brew-hub-brewfile-uses-01` | Homebrew 控制台一键导出 Brewfile 与反向依赖洞察 | `e0d6402c` | guards+check.sh | 387.9s | 已完成单票 brew-hub-brewfile-uses-01：在 crates/appcycle-core/src/brew_manage.rs 实现确定性 Brewfile 生成 (format_brewfile_from_inventory)、0o600 原子导出 (export_brewfile_to_dir / export_brewfile_to_downloads) 与 Formul |
| 6 | `project-purge-modern-ecosystems-filter-01` | 开发者项目清理升级：SwiftPM / 现代前端 / Flutter / Zig 产物识别与按类型筛选全选 | `db601653` | guards+check.sh | 218.1s | 完成单票 project-purge-modern-ecosystems-filter-01：在 crates/appcycle-core/src/project_purge.rs 新增 SwiftBuild、ModernWebCache、DartTool、ZigBuild 识别与清单校验及 summarize_purge_by_kind / filter_purge_artifacts 纯函数； |
| 7 | `space-lens-custom-folder-export-01` | 空间透视升级：原生任意目录选择、上级导航与目录占用 Markdown 导出 | `b0e376d5` | guards+check.sh | 254.7s | 已完成单票 space-lens-custom-folder-export-01：在 crates/appcycle-core/src/space_lens.rs（657 行）新增 parent_space_root、format_space_snapshot_markdown、export_space_snapshot_markdown_to_dir 与 export_space_snapsho |
| 8 | `runtime-ports-open-and-export-01` | 本地端口雷达「浏览器直达 + 报告导出」与托盘活跃端口快览 | `1ab3ee01` | guards+check.sh | 276.2s | 已完成单票 runtime-ports-open-and-export-01（commit 4e8d8e7fa7da9ef56e5873b906efb1c5bde5528a，已导出并校验 bundle）：1) 在 crates/appcycle-core/src/proc_ports.rs 实现 port_browser_url、format_ports_markdown、export_ports |
| 9 | `apfs-snapshot-create-and-export-01` | APFS 本地快照一键创建与 Markdown/JSON 审计导出 | `95d8c81a` | guards+check.sh | 286.5s | 完成单票 apfs-snapshot-create-and-export-01：在 appcycle-core 中实现 parse_created_snapshot_date 与 create_local_apfs_snapshot，新增独立子模块 apfs_snapshots_report.rs 实现中英双语 Markdown 审计清单与 ~/Downloads 原子 0o600 JSON 导出 |
| 10 | `updates-report-and-batch-toolchain-01` | 软件更新中心待更新报告导出与开发工具链批量升级 | `3b8d2098` | guards+check.sh | 383.7s | 已完成 updates-report-and-batch-toolchain-01：新增 crates/appcycle-core/src/updates_report.rs（Markdown 分组报告、0o600 原子 JSON 导出、防注入与去重的工具链终端升级命令生成），在 src/views/updates_actions.rs 与 updates_page.rs 接入复制清单、导出 JS |
| 11 | `storage-trend-timeline-and-export-01` | 空间趋势升级：交互式多基线容量柱状时间轴、单条基线删除与差异报告导出 | `c6e7186e` | guards+check.sh | 909.0s | 完成单票 `storage-trend-timeline-and-export-01`：新增核心子模块 `crates/appcycle-core/src/storage_trend_report.rs`（时间轴归一化 `build_timeline_points`、单条基线原子删除 `delete_baseline_from`/`delete_baseline_by_id`、中英 Markdow |
| 12 | `large-files-custom-folder-and-ai-radar-01` | 大文件雷达升级：自定义目录扫描、AI 模型权重识别、陈旧文件筛选与 Markdown 清单导出 | `a30a05da` | guards+check.sh | 393.3s | 端到端完成大文件雷达升级（custom folder / AI 模型权重识别 / 180天+陈旧筛选 / Markdown 复制与原子导出）：1) core 层 large_files.rs 新增 LargeFileKind::AiModel（覆盖 .gguf/.safetensors/.onnx/.ckpt/.pt/.pth/.mlmodel/.mlx/.ggml 及双语标签）与 scan_la |
| 13 | `startup-launchd-plist-audit-and-export-01` | launchd 自启动升级：plist 启动参数/触发规则解析复制与全量自启动审计报告导出 | `4472f694` | guards+check.sh | 529.8s | 已完成单票 startup-launchd-plist-audit-and-export-01：新增 crates/appcycle-core/src/startup/audit.rs（纯 Rust 安全解析 XML/Binary .plist 启动命令、RunAtLoad/KeepAlive/StartInterval、目录/日志路径与可读 XML 片段，生成单条排障卡片及全量筛选视图 Mark |
| 14 | `runtime-snapshot-report-and-cli-export-01` | 运行监控内存与进程家族诊断报告导出及 `appcycle ps --markdown` CLI 支持 | `25aea3d0` | guards+check.sh | 405.2s | 完成运行监控内存与进程家族诊断报告导出及 `appcycle ps --markdown` CLI 支持：在 appcycle-core/src/runtime/report.rs 实现 RuntimeReportSummary、summarize_runtime_snapshot、format_runtime_markdown（含双语、内存/CPU 排序、仅孤儿模式及表格与控制符清洗）与 0o6 |
| 15 | `apps-inventory-report-and-diagnostics-01` | 应用管理升级：筛选清单 Markdown/CSV 资产导出与单应用排障诊断信息一键复制 | `7380542a` | guards+check.sh | 548.9s | Completed ticket apps-inventory-report-and-diagnostics-01 via TDD: added crates/appcycle-core/src/scanner/report.rs (format_apps_inventory_markdown, format_apps_inventory_csv with RFC 4180 quoting and |
| 16 | `core-test-stability-and-export-helpers-cleanup-01` | Core 单测稳定性修复、导出辅助函数收敛与 doctor.rs 拆分 | `f988d3aa` | guards+core-fmt+clippy+test | 247.5s | 完成单票 core-test-stability-and-export-helpers-cleanup-01：修复 tests_runtime.rs 在隔离 worktree 下的 cwd 路径断言；将 doctor.rs 单元测试拆分为独立子模块 doctor/tests.rs（doctor.rs 降至 651 行）；在 fs_utils.rs 抽离 escape_markdown_cell、f |
| 17 | `extensions-orphan-audit-and-export-01` | 系统扩展中心未匹配宿主（孤儿扩展）一键快筛与安全审计报告导出 | `679578f7` | guards+check.sh | 349.8s | 已完成单票 extensions-orphan-audit-and-export-01：实现核心层扩展审计统计、语义查询（orphan:/孤儿:/system:/removable:）、中英双语 Markdown 审计报告生成（含孤儿优先警示与管道符/控制字符清洗）及 0o600 原子 JSON 导出；桌面端接入未匹配宿主一键快筛胶囊与复制清单/导出 JSON 工具栏按钮并记录 HistoryKi |
| 18 | `migration-diff-report-and-checklist-01` | 换机迁移中心新旧机差异统计与 Markdown 换机待办清单导出 | `dd7a8ccc` | guards+check.sh | 374.7s | 已完成单票 migration-diff-report-and-checklist-01：在 crates/appcycle-core/src/migration/report.rs 实现 MigrationDiffSummary、summarize_migration_diff、中英双语 Markdown 换机差异待办清单渲染 format_migration_diff_markdown（含控制 |
| 19 | `storage-trend-view-modularize-and-cleanup-01` | storage_trend_view.rs 模块化拆分与行数红线加固 | `327b8d47` | guards+check.sh | 178.8s | 完成 storage_trend_view.rs 模块化拆分与行数红线加固：将 render_trend_breakdown、render_delta_row、render_changes_card 及相关常量迁入 src/views/storage_trend_view/breakdown.rs（289 行），主模块 src/views/storage_trend_view.rs 降至 622  |
| 20 | `startup-audit-modularize-and-calendar-trigger-01` | 拆分 startup/audit.rs 测试子模块并补齐 StartCalendarInterval 日历触发摘要 | `79a523aa` | guards+core-fmt+clippy+test | 201.2s | 已完成 startup-audit-modularize-and-calendar-trigger-01：将 crates/appcycle-core/src/startup/audit.rs 的单元测试拆至 crates/appcycle-core/src/startup/audit/tests.rs（587 行 / 405 行，均低于 800 行），并在 StartupPlistInspect |
| 21 | `ui-cli-polish-slimmer-modal-brew-deps-and-help-01` | UI/CLI 整理：瘦身弹窗联动禁用、Brew AutoDeps 反查依赖与 CLI ps --markdown 帮助补齐 | `865d90e9` | guards+check.sh | 135.9s | 完成单票 ui-cli-polish-slimmer-modal-brew-deps-and-help-01：1) NativeConfirmModal 支持 confirm_disabled 禁用态，在 Universal 瘦身预估阻塞（blocked_reason）或无二进制（binary_count == 0）时同步置灰确认按钮并拦截点击与 Enter 提交；2) Homebrew Auto |
| 22 | `rollback-vault-center-and-prune-01` | 回滚保险箱中心（History -> 回滚快照）：全机更新快照总览、一键回滚与过期快照批量清理 | `28c78d1e` | guards+check.sh | 334.1s | 完成回滚保险箱中心（History -> 回滚快照）端到端交付：在 appcycle-core::rollback::vault 实现全机回滚快照汇总、大小写不敏感孤儿识别、按时间降序筛选过期快照与批量清理执行器及单元测试；在桌面端接入 HistorySubTab::Rollbacks、RollbackVaultUiState、PruneRollbacks/RestoreRollbackVault |
| 23 | `command-palette-power-actions-01` | 全局命令面板 (`⌘K`) 极客进化：进程家族秒冻结/解冻、应用 Finder 定位与一键系统体检 | `1a95bc70` | guards+check.sh | 317.5s | 完成单票 command-palette-power-actions-01：拆分纯匹配与意图解析逻辑至 src/views/command_palette_actions.rs（732 行）并挂载为 command_palette.rs（716 行）内部子模块；实现 freeze/resume/reveal 前缀意图解析、受保护进程家族过滤、Finder 定位、后台系统体检并复制 Markdown |
| 24 | `brew-services-diagnostics-and-logs-01` | Homebrew 后台服务 plist 诊断、尾部日志直览与诊断单复制 | `3ee92144` | guards+check.sh | 252.3s | 完成 Homebrew 后台服务 plist 诊断、尾部日志限流直览与 Markdown 诊断单复制：在 crates/appcycle-core/src/brew_manage/diagnostics.rs 实现安全 plist 解析（复用 plist_safe）、8 KiB / 40 行限流与拒绝符号链接/FIFO 的尾部日志读取、控制字符净化及双语 Markdown/控制台格式化；在 src |
| 25 | `updates-changelog-preview-and-restore-all-01` | 软件更新页变更说明展开预览、官方发布页直达与忽略规则批量恢复 | `2dfee108` | guards+check.sh | 286.3s | 已完成单票 updates-changelog-preview-and-restore-all-01：新增 updates_report::notes 变更说明清洗、安全/破坏性提示识别、HTTPS 官方发布页推导与单条 Markdown 生成，新增 AppSettings::clear_all_ignored，完成软件更新页变更说明内联抽屉与已忽略更新面板汇总及全部恢复功能，并通过全部定向单测、 |
| 26 | `cli-clean-automation-01` | 无头 CLI 安全清理子命令：`appcycle clean` 自动化预览、分类筛选与安全执行闭环 | `5d1df89d` | guards+check.sh | 337.4s | 已完成单票 cli-clean-automation-01：在 crates/appcycle-core/src/cleanup/batch.rs 实现 CleanupPlanOptions、CleanupSkipReason、CleanupPlan、CleanupApplyReport、parse_cleanup_kind_token、build_cleanup_plan、execute_cle |
| 27 | `runtime-focus-freeze-and-process-inspector-01` | 运行监控「一键减负批量冻结」与子进程命令行/工作目录深度检视器 | `b6163a85` | guards+check.sh | 311.7s | 完成运行监控「一键减负批量冻结」筛选引擎与子进程只读命令行/工作目录深度检视器：新增 crates/appcycle-core/src/runtime/inspector.rs（含 select_heavy_freeze_candidates、parse_ps_inspect_line、inspect_process_detail、format_process_inspect_markdown 及 |
| 28 | `large-files-duplicate-radar-01` | 大文件雷达精确重复副本侦测与一键保留最新去重 | `ca3d7ebb` | guards+check.sh | 315.9s | 完成大文件雷达精确重复副本侦测引擎与 UI 一键保留最新去重，通过全量 appcycle-core 单测、appcycle large_files 单测、全工作区 clippy 与仓库护栏检查，并导出已校验的隔离 bundle。 |
| 29 | `app-selective-reset-and-backup-01` | 应用精准分类重置与重置前配置一键备份 | `55f16fde` | guards+check.sh | 579.5s | Implemented selective per-category app reset and pre-reset configuration backup across appcycle-core and GPUI UI, with background execution and unit tests, committed as 61c7dcca97baf764e8ce46e1a916123 |
| 30 | `btm-audit-report-and-zombie-batch-clean-01` | macOS 后台任务（BTM）审计报告导出与可直管僵尸项一键批量清理 | `6f506822` | guards+check.sh | 215.1s | 完成单票 btm-audit-report-and-zombie-batch-clean-01：新增 core 层 BTM 审计统计/用户态安全僵尸筛选/双语 Markdown 报告/0o600 原子 JSON 导出模块，并在 UI 层 btm_actions 与 btm_view 接入「清理僵尸 (N)」「复制审计」「导出 JSON」工具栏按钮与批量清理执行逻辑，通过 fmt、guards、wo |
| 31 | `universal-batch-slimmer-and-cli-01` | 全机 Universal 二进制批量瘦身引擎与 `appcycle slim` 无头 CLI | `ac5de763` | guards+check.sh | 298.6s | 已完成票据 universal-batch-slimmer-and-cli-01：在 crates/appcycle-core/src/slimmer/batch.rs 落地全机 Universal 二进制批量扫描与安全瘦身引擎（scan_universal_apps、format_slim_report_markdown、slim_apps_batch），在 src/cli_slim.rs 实现 |
| 32 | `tray-popover-freeze-and-quick-ops-01` | 菜单栏托盘浮窗极客控台升级：高占应用秒冻结/解冻与端口保鲜 | `7dfaa67a` | guards+check.sh | 222.8s | 完成单票 tray-popover-freeze-and-quick-ops-01：在 src/views/tray_runtime_card.rs 与 src/views/tray_popover.rs 中实现高占应用秒冻结/解冻胶囊按钮（冻结/解冻 / Freeze/Thaw）及已冻结态标识、全部解冻 (N) / Thaw All (N) 快捷入口、浮窗创建/重获焦点时的监听端口按需保鲜（en |
| 33 | `settings-profile-backup-and-restore-01` | 配置中心一键导出/导入配置档案（Profile JSON）与安全校验闭环 | `f3c22ff8` | guards+check.sh | 339.6s | 完成配置中心一键导出/导入配置档案（Profile JSON）与安全校验闭环：在 appcycle-core 实现版本化 SettingsProfileArchive 与 SettingsProfileImportResult、0o600 原子拒软链导出（含 Downloads 防同秒覆写导出）、兼容版本化与裸 AppSettings JSON 的安全解析清洗（拒高版本 schema_versio |
| 34 | `cleanup-item-peek-and-report-01` | 系统清理页升级：清理项内联目录透视（Peek）与 Markdown 审计清单导出 | `d281469f` | guards+check.sh | 205.1s | 已完成单票 cleanup-item-peek-and-report-01（系统清理页清理项内联目录透视 Peek 与 Markdown 审计清单导出）：1）在 crates/appcycle-core/src/cleanup/inspect.rs 实现只读目录透视（peek_cleanup_target / peek_cleanup_path，使用 symlink_metadata 不跟随符号链 |
| 35 | `discover-batch-install-queue-01` | 应用发现页装机勾选清单：批量静默安装队列与一键复制 Brewfile | `1bba3504` | guards+check.sh | 227.8s | 完成应用发现页装机勾选清单（discover-batch-install-queue-01）：在 crates/appcycle-core/src/discover/queue.rs 实现安全 token 校验、可批量安装判定、队列摘要统计、Brewfile 生成与条目还原；在 src/views/roadmap_state.rs 挂载 DiscoverQueueState；在 src/views |
| 36 | `brew-formula-pin-and-info-01` | Homebrew 控制台升级：Formula 版本锁定（Pin/Unpin）与包元数据/Caveats 深度检视器 | `cf0c67f3` | guards+check.sh | 748.4s | 已完成单票 brew-formula-pin-and-info-01 的 TDD 端到端交付：1) Core 层在 crates/appcycle-core/src/brew_manage/pin_info.rs 实现 BrewPackageInfo、parse_pinned_formulas、is_formula_pinned、pin_brew_formula、unpin_brew_formul |
| 37 | `cli-startup-and-btm-audit-01` | 无头 CLI 自启动与后台任务审计：appcycle startup 筛选、安全启停与报告导出 | `96dd9160` | guards+check.sh | 425.4s | 已完成单票 `cli-startup-and-btm-audit-01`（`appcycle startup` 无头 CLI 自启动与 BTM 后台任务审计、报告导出及安全启停）：新建 `src/cli_startup.rs`（732 行）实现参数校验与互斥拦截、`launchd` 列表/筛选/`--json`/`--markdown`、`--btm [--zombies]` 审计输出、以及仅限非 |
| 38 | `app-bundle-anatomy-lens-01` | 应用包深度透视：.app 内部体积解剖、运行框架/Electron 版本识别与包结构报告 | `3a267634` | guards+check.sh | 441.7s | Implemented app-bundle-anatomy-lens-01 using TDD: added pure-Rust read-only .app bundle anatomy inspection and runtime framework detection (Electron with Info.plist version extraction, Tauri, MacCatal |
| 39 | `reset-backup-vault-and-restore-01` | 应用重置备份保险箱与一键原子还原（History → 回滚快照双保险箱） | `0825835e` | guards+check.sh | 1487.9s | 完成单票 reset-backup-vault-and-restore-01：在 Core 层新增 residuals::backup_vault 实现重置备份扫描、统计汇总、安全原子还原与目录删除，并在 UI 层 History -> 回滚快照 顶部升级为双保险箱分段视图（应用版本快照 / 重置配置备份），支持 KPI 汇总、内联二次确认、Finder 定位、双语提示及 History/释放空间 |
| 40 | `universal-batch-slimmer-ui-01` | 全机 Universal 二进制批量瘦身工作台（Cleanup -> 二进制瘦身） | `cb8b18d5` | guards+check.sh | 464.3s | 端到端交付 Cleanup -> 二进制瘦身（Universal 二进制批量瘦身工作台）：在 appcycle-core 补齐 Markdown 报告 0o600 原子防重名导出与单元测试；扩展 CleanupSubTab::UniversalSlim 与 UniversalSlimUiState；新建 universal_slim_view（含 actions/list 子模块，实现后台扫描、两 |
| 41 | `runtime-orphans-triage-and-report-01` | 运行监控孤儿/暗桩进程智能分流、一键批量清理与审计导出 | `4f1df454` | guards+check.sh | 488.0s | 完成单票 runtime-orphans-triage-and-report-01：在 crates/appcycle-core/src/runtime/orphans_audit.rs 实现孤儿与后台暗桩进程分类筛选（支持名称/路径/PID/启动项标签）、汇总指标、严格安全批量白名单（仅非受保护且 pid > 1 的 UninstalledResidual）、防注入双语 Markdown 审计格 |
| 42 | `default-apps-plan-import-and-restore-01` | 默认应用中心升级：方案 JSON 导入、差异预览与一键批量还原 | `9b507039` | guards+check.sh | 232.4s | 完成 default-apps-plan-import-and-restore-01：在 appcycle-core/default_apps/plan_import.rs 实现安全 JSON 读取（拒软链/O_NOFOLLOW/<=2MiB/<=128 槽位/is_valid_bundle_id 校验）、五态差异规划引擎与仅对 WillChange 项执行的批量还原函数；在 src/views/ |
| 43 | `space-lens-breakdown-and-top-files-01` | 空间透视升级：目录类型占比条、智能筛选与当前目录 Top 大文件透视 | `c289a1b5` | guards+check.sh | 319.0s | 完成 space-lens-breakdown-and-top-files-01：新增 crates/appcycle-core/src/space_lens/breakdown.rs（SpaceEntryFilter、filter_space_entries、SpaceCategory、analyze_space_breakdown 及严格有界且跳过软链的 scan_dir_top_files  |
| 44 | `apps-bulk-select-and-batch-uninstall-01` | 应用管理页多选模式：批量安全卸载队列与选中清单导出 | `b8ffd783` | guards+check.sh | 626.8s | 已完成应用管理页多选模式与批量安全卸载队列及选中清单导出端到端实现：在 crates/appcycle-core/src/batch_uninstall.rs 实现受保护/系统应用拦截、保留应用共享残留保护、跨选中应用残留去重、Markdown 资产清单导出与隔离 tempdir 真实批量移除执行引擎；在 src/views/apps_page/bulk_ops.rs、src/views/apps |
| 45 | `apfs-snapshots-retention-prune-01` | APFS 本地快照保留策略批量裁剪工作台 | `575bc51b` | guards+check.sh | 279.3s | 已完成单票 apfs-snapshots-retention-prune-01（APFS 本地快照保留策略批量裁剪工作台）：在 appcycle-core 新增 retention 子模块实现确定性裁剪规划、最新 1 份保底护栏、串行批量删除与双语摘要，并在桌面 UI apfs_snapshots_view 新增智能保留裁剪工作台与内联二次确认、历史审计及 Toast 反馈；所有护栏、fmt、wo |
| 46 | `project-purge-sort-search-and-report-01` | 开发者项目清理多维排序、陈旧智选与审计导出 | `0fd26dff` | guards+check.sh | 248.2s | 完成开发者项目清理（Project Purge）多维排序、零重扫陈旧智选与审计导出：1) 在 crates/appcycle-core/src/project_purge/report.rs 实现 PurgeSortMode（SizeDesc / StaleDesc / NameAsc）、sort_purge_groups、select_stale_purge_artifacts、format_p |
| 47 | `cli-toolchain-audit-and-upgrade-01` | 无头 CLI 开发工具链盘点与安全批量升级：`appcycle toolchain` | `337dbbac` | guards+check.sh | 412.1s | 完成单票 cli-toolchain-audit-and-upgrade-01：在 crates/appcycle-core/src/toolchain/report.rs 实现开发工具链盘点摘要、9 大生态名称规范化与精确前缀过滤、双语 Markdown 报告生成与安全批量升级执行器，并在 crates/appcycle-core/src/toolchain.rs 导出；在 src/cli_to |
| 48 | `brew-hub-doctor-and-health-01` | Homebrew 控制台原生 brew doctor 健康诊断与修复建议 | `ad17e8c2` | guards+check.sh | 272.0s | 已完成 Homebrew 控制台原生 brew doctor 健康诊断引擎与内联诊断卡片（brew-hub-doctor-and-health-01）：在 crates/appcycle-core/src/brew_manage/doctor.rs 实现超时受控执行、Warning 分段解析、6 类告警识别、白名单安全修复命令提取及双语 Markdown 报告生成；在 src/views/brew |
| 49 | `adopt-center-filter-and-brewfile-01` | Homebrew 纳管中心策略筛选与 Cask Brewfile 一键导出 | `4bc92083` | guards+check.sh | 301.3s | 按 TDD 完成 Homebrew 纳管中心策略筛选、风险数量透视及 Brewfile / CLI / Markdown 一键导出功能：在 crates/appcycle-core/src/adopt/plan.rs 实现 AdoptStrategyFilter、AdoptPlanSummary、summarize_adopt_candidates、matches_adopt_filter 与安全 |
| 50 | `runtime-ports-exposure-and-batch-release-01` | 本地端口雷达安全暴露审计与开发端口一键批量释放 | `7b438718` | guards+check.sh | 388.0s | 已完成 runtime-ports-exposure-and-batch-release-01 端到端交付：1) 在 crates/appcycle-core/src/runtime/ports_exposure.rs 实现暴露面分级 (classify_port_exposure)、汇总 (summarize_port_exposures)、筛选 (filter_ports_by_exposur |
| 51 | `history-filter-and-retention-prune-01` | 操作历史中心组合筛选与安全保留裁剪 | `e4c2e091` | guards+check.sh | 349.1s | 完成单票 history-filter-and-retention-prune-01：在 crates/appcycle-core/src/history/query.rs 实现类型/释放空间/时间范围（今天/近两天/更早，兼容中英文相对标签与 YYYY-MM-DD / MM-DD 绝对日期）组合筛选与分层保留裁剪引擎；在 src/views/history_page/query_bar.rs 与 |
| 52 | `updates-selective-batch-and-skip-running-01` | 软件更新中心多选定向批量升级与跳过运行中应用 | `b1c1a77c` | guards+check.sh | 491.9s | 已完成单票 updates-selective-batch-and-skip-running-01：在 crates/appcycle-core/src/updates_report/plan.rs 实现稳定勾选键、运行中应用匹配（优先 bundle_id、其次同源忽略大小写名称、工具链返回 false）、批升级资格判定、build_selective_upgrade_plan 与 collect |
| 53 | `startup-launchd-inspector-and-logs-01` | launchd 自启动深度检视器与日志尾部直览 | `d1d8e5f7` | guards+check.sh | 981.1s | 端到端完成 launchd 自启动深度检视器与日志尾部直览（startup-launchd-inspector-and-logs-01）：在 crates/appcycle-core/src/startup/logs.rs 实现路径安全校验与有界尾部日志读取、双路快照组装及中英文 Markdown 排障单生成（6 项单测通过）；在 src/views/startup_page/inspector_ |
| 54 | `runtime-sleep-blockers-inspector-01` | 运行监控休眠拦截雷达：实时透视 pmset 防休眠断言、安全终止与报告导出 | `e5792e34` | guards+check.sh | 405.7s | 已完成单票 runtime-sleep-blockers-inspector-01：在 appcycle-core 新增原生 /usr/bin/pmset -g assertions 解析引擎（sleep_blockers.rs），支持系统级态势计数、进程级断言与 Details/Created for PID 元信息提取、超 24 小时时长解析、关键系统/电源守护进程保护护栏、类别/关键词筛选及 |
| 55 | `cli-large-files-and-snapshots-ops-01` | 无头 CLI 空间与 APFS 快照运维升级 | `6bd8e4de` | guards+check.sh | 923.0s | 完成单票 cli-large-files-and-snapshots-ops-01：新增核心层大文件过滤引擎 crates/appcycle-core/src/large_files/filter.rs（LargeFileQueryFilter、parse_large_file_kind_arg、filter_large_files_report 及 6 项单测），新增无头 CLI 运维子模块 s |
| 56 | `app-capabilities-schemes-inspector-01` | 应用详情协议与文档能力透视：纯 Rust 解析 Info.plist URL Schemes 与支持文件类型 | `f26b736f` | guards+check.sh | 289.0s | 已完成 app-capabilities-schemes-inspector-01：在 crates/appcycle-core/src/scanner/capabilities.rs 实现纯 Rust 零子进程 Info.plist 协议与文档能力解析（兼容 bool/string/integer 多形态 LSUIElement/LSBackgroundOnly、URL Schemes 去重保序 |
| 57 | `discover-preinstall-preview-drawer-01` | 应用发现页安装前深度预览抽屉：实时元数据、依赖/Caveats 检视与安装命令一键复制 | `081bcb26` | guards+check.sh | 350.7s | 已完成 `discover-preinstall-preview-drawer-01` 的核心预检引擎与发现页内联预览抽屉 UI 实现、TDD 单元测试、定向验证、提交及隔离 Bundle 导出验证。 |
| 58 | `brew-hub-tap-and-cleanup-preview-01` | Homebrew 控制台第三方 Tap 仓库管理与缓存清理干跑预演 | `cd65b1e3` | guards+check.sh | 316.2s | 完成 Homebrew 控制台第三方 Tap 仓库管理与缓存清理干跑预演（brew-hub-tap-and-cleanup-preview-01）：在 appcycle-core::brew_manage::tap_cleanup 实现严格两段式 Tap 校验、官方核心源识别、GitHub URL 推导、防注入安全 untap_brew_repo 与 brew cleanup --dry-run  |
| 59 | `extensions-pluginkit-toggle-and-orphan-batch-01` | 系统扩展中心 AppPlugin 一键启停与用户级孤儿扩展批量清理 | `974e7fea` | guards+check.sh | 357.4s | 完成单票 extensions-pluginkit-toggle-and-orphan-batch-01：在 crates/appcycle-core/src/extensions_clean/ops.rs 实现 pluginkit 标识符严格校验（拦截注入与 com.apple.*）、AppPlugin 启停判定与 toggle_app_plugin、用户级孤儿扩展筛选去重与批量安全清理汇总（仅 |
| 60 | `storage-trend-forecast-and-compare-01` | 空间增长趋势消耗速率与满盘预测及双基线区间对比 | `48ad0744` | guards+check.sh | 375.8s | 完成单票 storage-trend-forecast-and-compare-01：在 appcycle-core::storage_trend::forecast 实现日均消耗速率、满盘 ETA 与分级、Top 3 日均增速应用排序、双基线正向归一化对比与双语格式化；在桌面端 storage_trend_view 接线预测卡片与「对比目标（当前实时 / 历史基线 B）」切换器（含 thread |
| 61 | `system-doctor-dashboard-01` | 全机健康体检可视化工作台（Settings → 健康体检）与一键跳转治理 | `da82fc6b` | guards+check.sh | 415.8s | 已完成单票 `system-doctor-dashboard-01`：在 `crates/appcycle-core/src/doctor/remediation.rs` 新增 `DoctorFixTarget`、`DoctorSeverityFilter`、`fix_target_for_finding`、`filter_doctor_findings`、`count_doctor_findin |
| 62 | `migration-full-stack-bundle-01` | 换机迁移中心升级：全栈 Mac 换机档案一键导出与导入差异还原 | `b6fcedfb` | guards+check.sh | 407.4s | 已完成单票 migration-full-stack-bundle-01（全栈 Mac 换机档案一键导出与导入差异还原）：在 crates/appcycle-core/src/migration/bundle.rs 实现 MacMigrationBundle 聚合构建、0o600 原子导出、O_NOFOLLOW + 4 MiB 安全校验加载、导入差异分析（Brewfile/默认应用/自定义源/工具 |
| 63 | `runtime-open-files-and-single-proc-inspector-01` | 运行监控进程打开文件/卷宗锁定透视与单进程家族直达检视 | `6b5c54ec` | guards+check.sh | 446.4s | 完成运行监控进程打开文件/卷宗锁定透视与单进程家族直达检视（runtime-open-files-and-single-proc-inspector-01）：在 appcycle-core/runtime/open_files.rs 实现 lsof -n -P -w -p <pid> -F ftn 纯解析引擎、只读探测与 Markdown 报告生成并补齐单测；在 runtime_page/open |
| 64 | `cli-ports-exposure-and-sleep-blockers-01` | 无头 CLI 运行态深度运维：端口暴露审计/批量释放与休眠拦截排查 | `a7988cf6` | guards+check.sh | 355.0s | 已完成单票 cli-ports-exposure-and-sleep-blockers-01 的 TDD 实现、定向验证与隔离 bundle 导出： 1. 在 src/cli_runtime.rs 挂载 cli_runtime_ext 子模块并扩展 PsCliOptions / parse_ps_options，支持 appcycle ps --sleep-blockers [--actionab |
| 65 | `core-guards-modularize-and-formula-fix-01` | Core 红线拆分、Discover Formula 校验修复与跨 Worktree 热缓存加固 | `3bdf2d9d` | guards+core-fmt+clippy+test | 287.9s | 完成单票 core-guards-modularize-and-formula-fix-01：将 residuals/reset.rs (575 行) 与 batch_uninstall.rs (555 行) 的单元测试拆分至独立模块 reset_tests.rs (223 行) 与 batch_uninstall_tests.rs (233 行)；修复 discover.rs 中 Formula |
| 66 | `updates-toolchain-inventory-drawer-01` | 软件更新中心本机开发工具链全景盘点抽屉与环境诊断导出 | `3891f6c2` | guards+check.sh | 472.0s | 已完成单票 updates-toolchain-inventory-drawer-01：在 crates/appcycle-core/src/toolchain/inventory_view.rs 实现 ToolchainPackageEntry、build_toolchain_package_entries、inspect_toolchain_packages、filter_toolchain_ |
| 67 | `ui-modularize-esc-consistency-and-palette-01` | UI 红线拆分、弹窗 Esc 状态一致性与命令面板直达补齐 | `ff9852b2` | guards+check.sh | 246.6s | 已完成单票 ui-modularize-esc-consistency-and-palette-01：将 inspector_drawer.rs 单元测试拆至 inspector_drawer_tests.rs（主文件降至 683 行）；修复 search_input.rs 中 Esc 关闭重置弹窗（同步重置 ResetModalUiState 且在 busy 时拦截关闭）与换机迁移弹窗（同步调用 |
| 68 | `core-export-helpers-unify-and-dedup-01` | 核心层导出辅助收敛与全量防同秒覆写加固 | `876d69e5` | guards+core-fmt+clippy+test | 257.8s | 已完成 core-export-helpers-unify-and-dedup-01：移除 7 个 core 导出模块中的私有重复 Markdown 转义与本地时间戳实现，统一收敛至 crate::fs_utils::{escape_markdown_cell, compact_local_timestamp_now}；全量接入 crate::fs_utils::unique_export_pat |
| 69 | `cli-apps-inventory-and-inspect-01` | 无头 CLI 应用资产多维盘点与深度检视子命令 (`appcycle apps`) | `ad2aaeea` | guards+check.sh | 738.3s | 已完成单票 cli-apps-inventory-and-inspect-01：在 crates/appcycle-core/src/scanner/cli_query.rs 实现多维筛选/排序/截断（AppArchFilter、AppListSort、AppListQuery、query_apps）、确定性目标解析（resolve_app_target，精确 bundle_id > 精确 nam |
| 70 | `runtime-memory-cpu-telemetry-sparklines-01` | 运行监控实时内存/Swap/CPU 趋势迷你图（Sparklines）与峰值回溯 | `e6080f35` | guards+check.sh | 327.5s | 已完成 runtime-memory-cpu-telemetry-sparklines-01：在 appcycle-core 新增 36 点环形采样缓冲与抗抖动趋势统计引擎（telemetry_history.rs），在运行监控刷新与待机内存探针路径接入采样记录（runtime_actions.rs），并在运行监控三联态势卡接入纯 GPUI 22px 微柱状 Sparkline、峰值/趋势脚标与一 |
| 71 | `ui-vault-preload-trend-kpi-and-peek-sync-01` | UI 体验与红线整理：回滚保险箱预加载拆模、趋势对比 KPI 语义与清理 Peek 缓存同步 | `88488eb8` | guards+check.sh | 387.1s | 已完成单票 ui-vault-preload-trend-kpi-and-peek-sync-01：拆分回滚保险箱重置备份单测并在进入回滚快照页时联动预加载重置备份计数；在空间趋势双基线对比模式下将第 4 张 KPI 卡片标题动态切换为“对比区间时长 / Comparison Span”；在系统清理完成删除后同步失效对应路径的 Peek 缓存与展开/加载状态。全部检查（fmt、verify_gua |
| 72 | `custom-sources-github-autofill-and-health-01` | Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检 | `3087d9a0` | guards+check.sh | 476.4s | 完成 Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检：在 appcycle-core::discover::custom_health 实现仓库输入解析、macOS 安装包架构与扩展名智能优选、/usr/bin/curl GitHub Release 预填、HTTPS 协议严格校验与 HEAD/403-405 Range 回退巡检；在 custom_sou |
| 73 | `cli-brew-ops-and-diagnostics-01` | 无头 CLI Homebrew 深度运维与健康诊断升级 (`appcycle brew`) | `0238ac70` | guards+check.sh | 535.7s | 已完成票据 cli-brew-ops-and-diagnostics-01：新增 crates/appcycle-core/src/brew_manage/report.rs（双语 Markdown 报告渲染与单元格/控制字符转义）、抽取并升级 src/cli_brew.rs（支持 inventory/doctor/services/info/cleanup --dry-run/autoremov |
| 74 | `large-files-folder-hotspots-and-dup-filter-01` | 大文件雷达升级：热点目录聚合透视、仅看重复快筛与 Space Lens 直达 | `f6134cfe` | guards+check.sh | 512.3s | 已完成大文件雷达升级单票（large-files-folder-hotspots-and-dup-filter-01）：在 appcycle-core 新增热点目录聚合模块 large_files::folders（LargeFileFolderHotspot、aggregate_large_file_folders、item_matches_folder）并附完整单元测试；在 large_fil |
| 75 | `apps-linked-ecosystem-lens-01` | 应用详情「关联后台生态」全景卡片（启动项 + 系统扩展 + BTM 直达治理） | `cbe0c413` | guards+check.sh | 978.8s | 已完成单票 apps-linked-ecosystem-lens-01（TDD 先行）：1) 在 crates/appcycle-core/src/app_ecosystem.rs 实现 AppEcosystemSnapshot、多信号精准匹配引擎 collect_app_ecosystem（launchd bundle_id/路径/安全尾段匹配与 <4 字符和 com.apple.* 防误匹配、 |
| 76 | `default-apps-uti-inspector-and-category-filter-01` | 默认应用中心升级：分类快筛与任意扩展名/UTI/协议实时探测改绑 | `ed67e3ae` | guards+check.sh | 479.1s | 已完成单票 default-apps-uti-inspector-and-category-filter-01 的 TDD 实现与验证：在 appcycle-core::default_apps::probe 中实现文件扩展名/UTI/URL Scheme 输入规范化、macOS CoreServices 原生 UTI 解析（含开发后缀静态回退表）、实时探测与安全改绑校验；在 default_ap |
| 77 | `uninstall-modal-residual-picker-and-backup-01` | 卸载确认弹窗升级：残留分类精细勾选与卸载前配置一键备份 | `0d579cc1` | guards+check.sh | 480.8s | 完成单票 uninstall-modal-residual-picker-and-backup-01：在 crates/appcycle-core 新增 uninstall_plan 模块实现卸载残留预设（CleanAll/KeepConfig/AppOnly）、共享目录保护汇总、可备份配置筛选与复位保险箱复用备份；在 src/views/uninstall_modal 扩展 520px 弹窗，新 |
| 78 | `security-audit-duplicate-prune-and-detail-drawer-01` | 安全审计中心升级：应用签名权限内联取证抽屉与重复副本安全去重 | `a17babf5` | guards+check.sh | 411.7s | 完成单票 security-audit-duplicate-prune-and-detail-drawer-01：在 appcycle-core::security_audit::triage 中实现重复副本主副本推荐算法、.app 本体安全去重移除（含保护路径与系统目录护栏）、报告同步重算、敏感权限中英文风险解读与单应用取证摘要格式化；在桌面端 security_audit_view 与 tri |
| 79 | `space-lens-multi-select-and-quick-bookmarks-01` | 空间透视升级：多选批量安全清理与自定义目录快捷书签 | `2edb4cfb` | guards+check.sh | 301.7s | 完成空间透视多选批量安全清理与自定义目录快捷书签闭环（Core 领域逻辑 + GPUI 视图接入 + 单元测试 + 隔离 Bundle 导出验证）。 |
| 80 | `doctor-history-trend-and-diff-01` | 全机健康体检历史趋势与前后对比工作台（分数变化趋势条 + 已解决/新增诊断项差分） | `ec828d1e` | guards+check.sh | 482.8s | Completed doctor-history-trend-and-diff-01 via TDD: implemented DoctorHistoryEntry persistence (0o600 atomic nofollow write at ~/Library/Application Support/AppCycle/doctor-history.json, 30-entry cap, |
| 81 | `cli-updates-and-purge-automation-01` | 无头 CLI 更新自动化与项目清理增强（`appcycle updates` 批量升级 + `appcycle purge` 生态/目录筛选） | `ae55bb56` | guards+check.sh | 736.9s | 完成单票 cli-updates-and-purge-automation-01：将 appcycle updates 与 appcycle purge 抽离至独立子模块 src/cli_updates.rs（688 行）与 src/cli_purge.rs（492 行）并在 src/cli.rs（583 行）完成委托接线与共享参数解析辅助。updates 支持 --source（all/home |
| 82 | `universal-slimmer-preview-and-sort-filter-01` | Universal 二进制瘦身工作台升级：行内 Mach-O 分片明细抽屉、多维排序与一键退出运行中应用 | `9fcd85ab` | guards+check.sh | 590.7s | 已完成 universal-slimmer-preview-and-sort-filter-01 端到端实现与验证：在 crates/appcycle-core/src/slimmer/inspect.rs 实现安全遍历 .app/Contents 的逐文件 Fat Mach-O 透视（跳过软链、深度<=10、节点<=12000、Top 40 截断）、4 维状态快筛与 4 维排序、Markdown |

## CLOSING_CLEANUP_QUEUE（待整理波/收官清零挂账）
1. [history-audit-export-01] 合入主仓后需执行 Zero-Hijack 视觉验收（--nav history，中英文深浅色模式），核验第 4 张统计卡副文案、头部 3 枚操作按钮及单条「复制」按钮无截断或布局溢出。
2. [history-audit-export-01] 同一秒内连续点击「导出 JSON」会原子覆写同一秒命名文件 AppCycle-History-<YYYYMMDD-HHMMSS>.json，后续如需要可按需追加序号后缀防覆盖。
3. [slimmer-dryrun-pure-macho-01] 在 worktree 目录运行全量 cargo test --locked -p appcycle-core 时，240 项中 239 项通过，仅既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因工作树路径不含 "AppCycle" 而失败（与本票无关）。
4. [slimmer-dryrun-pure-macho-01] 按隔离分支契约，未在本分支执行 scripts/bundle.sh 或 peekaboo --nav apps 视觉验收，合入主仓后由主控统一执行。
5. [system-doctor-cli-01] crates/appcycle-core/src/doctor.rs 当前为 797 行（<= 800 红线），后续若继续扩展诊断规则或单测，建议将 Markdown 渲染或单元测试拆分为独立子模块。
6. [system-doctor-cli-01] 规格中建议命令示例曾写为 `appcycle runtime --orphans`，实际 CLI 子命令为 `appcycle ps --orphans`，已对齐真实可用命令。
7. [system-doctor-cli-01] 未在本隔离分支内运行全量 `scripts/check.sh`、`bundle.sh` 与 `peekaboo` 视觉验收（按契约合入主仓后由主控统一执行）。
8. [default-apps-batch-export-01] crates/appcycle-core 全量单测中既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 AppCycle 而失败（与本票无关）；合入主仓后需由主控运行完整 ./scripts/check.sh 与 Zero-Hijack --nav settings 视觉验收。
9. [UI QA #1] 右侧 App 详情区在同时包含运行态条与多款同系列应用卡片时，长内容仍需向下滚动查看关联文件列表；本轮已通过收紧垂直间距与元信息单行截断在默认窗口高度下避免 'Related Files & Caches' 标题停在下缘半截裁切，后续可按需评估给滚动容器底部增加轻量渐隐提示。
10. [UI QA #1] apps_en_dark (--nav apps): decision-gate 触发 REJECT (visual_craft=2.98, layout_overlap_or_clip=0.803)。人工复核为右侧详情可滚动区底部的 'Related Files & Caches (5)' 标题在默认窗口高度下恰停在滚动容器下缘被半截裁切且紧贴底部操作栏，属既有滚动容器边缘视觉微瑕，无崩溃或核心功能不可用，非本批票引入。
11. [UI QA #1] history_en_light (--nav history --lang en): 英文界面下历史记录相对时间仍显示中文 '今天 15:41'，建议后续统一按当前语言格式化相对时间。
12. [brew-hub-brewfile-uses-01] 合并主仓后需在热缓存上执行 Zero-Hijack `--nav discover`（中英文深浅色）视觉快检，确认 Homebrew 控制台顶部操作栏（5 按钮）与 Leaves 行尾“反查依赖”按钮的窄窗换行与排版效果。
13. [brew-hub-brewfile-uses-01] `AutoDeps` 列表当前无行尾操作按钮，本次按规格仅在 `render_removable`（Leaves）接入“反查依赖 / Used By”；后续如需要可评估为 `AutoDeps` 也开放只读反查依赖按钮。
14. [brew-hub-brewfile-uses-01] 在隔离 worktree 路径运行全量 `cargo test --locked -p appcycle-core` 时，原有测试 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因断言 `cwd.contains("AppCycle")` 出现 1 项与本票无关的目录名失败（其余 249 项全部通过）；合并回主仓 `AppCycle` 目录后可复验全绿。
15. [project-purge-modern-ecosystems-filter-01] 全量运行 cargo test --locked -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof (crates/appcycle-core/src/tests_runtime.rs:116) 因隔离 worktree 目录名不含 "AppCycle" 而失败（252 passed, 1 failed）；本票相关定向测试 3 项全绿。
16. [project-purge-modern-ecosystems-filter-01] 按隔离工人契约未在分支内打包或运行 peekaboo；合入主仓后需执行 --nav cleanup 中英文深浅色模式 Zero-Hijack 视觉验收。
17. [space-lens-custom-folder-export-01] 合并回主仓后需由主控运行 Zero-Hijack `--nav cleanup` 视觉验收（隔离分支内未执行 bundle.sh 与 peekaboo）。
18. [space-lens-custom-folder-export-01] 隔离 worktree 路径下 `cargo test --locked -p appcycle-core` 共 258 项测试中 257 项通过，仅既有测试 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因断言工作目录包含 `AppCycle` 而在隔离 worktree 目录失败（合入主仓后可复验）。
19. [space-lens-custom-folder-export-01] 当前 `compact_local_timestamp` 独立实现于 `space_lens.rs`（与 `brew_manage.rs` / `history.rs` 结构类似），后续可按需统一提取到 `fs_utils.rs`。
20. [runtime-ports-open-and-export-01] 为遵守规格书“不改动 lib.rs”约束，在 crates/appcycle-core/src/runtime.rs 增加了 1 行最小重导出（pub use crate::proc_ports::{export_ports_json, format_ports_markdown, port_browser_url};），合入主仓时留意即可。
21. [runtime-ports-open-and-export-01] crates/appcycle-core 全量测试中仅既有用例 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 "AppCycle" 断言失败（262/263 通过），proc_ports 全部 3 个新增单测及 appcycle 二进制全部 38 个单测均 100% 通过。
22. [runtime-ports-open-and-export-01] 当前托盘快捷面板若未曾打开过端口页，v.runtime.snapshot.ports 尚未触发按需扫描（受 runtime_actions.rs 轮询条件控制）；如需在未进入端口页时也实时展示托盘活跃端口，可在后续单独评估轻量后台扫描频率。
23. [runtime-ports-open-and-export-01] 合入主仓后按规则运行 --nav runtime（中英文深浅色）Zero-Hijack 视觉快检与托盘浮窗（364×548）溢出复验。
24. [apfs-snapshot-create-and-export-01] 未在隔离分支内执行真实 /usr/bin/tmutil localsnapshot 创建（避免在宿主产生快照副作用及潜在权限弹窗），已通过单元测试覆盖日期解析、双语提示、Markdown 表格与 0o600 原子 JSON 导出逻辑。
25. [apfs-snapshot-create-and-export-01] 在 worktree 路径下全量运行 cargo test --locked -p appcycle-core 时，tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言 cwd 包含 \"AppCycle\" 而失败（worktree 目录名为 workflow-self-345d8810，非本票变更引入）；apfs_snapshots 全部 18 个单元测试及 cli_evolution 全部 2 个单元测试均通过。
26. [apfs-snapshot-create-and-export-01] 按契约未在隔离分支执行 scripts/bundle.sh 与 peekaboo 视觉验收，合入主仓后需在热缓存上执行增量全量门禁与 --nav cleanup 中英深浅色 Zero-Hijack 视觉快检。
27. [apfs-snapshot-create-and-export-01] 如需更精细的亚秒级空闲超时控制，可后续评估在 admin_helper_script.rs 的 Perl 主循环中改用 Time::HiRes 单调时钟（需确保 PING 返回剩余秒数仍保持整数格式并通过安全回归护栏）。
28. [updates-report-and-batch-toolchain-01] 在隔离 worktree 路径（不含 "AppCycle"）下运行全量 -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言 cwd.contains("AppCycle") 失败（与本票改动无关，合入主仓后复测）。
29. [updates-report-and-batch-toolchain-01] 按隔离分支交付契约未执行 scripts/bundle.sh 与 peekaboo 视觉截图；合入主仓后需由主控在热缓存上执行完整 ./scripts/check.sh 与 --nav updates（中英文深浅色）Zero-Hijack 视觉快检。
30. [updates-report-and-batch-toolchain-01] 当前 start_batch_toolchain_upgrade 串行调用 appcycle_core::toolchain::upgrade_toolchain_item，若未来需逐个显示工具链内部细粒度日志或传递 target_version 校验（如 Go 工具链），可进一步扩展带进度的核心接口。
31. [storage-trend-timeline-and-export-01] 合入主仓后需执行 Zero-Hijack `--nav history`（切换至空间趋势）视觉截图验收（按隔离工人契约未在 worker 内打包 .app 或运行 peekaboo）。
32. [storage-trend-timeline-and-export-01] `src/views/storage_trend_view.rs` 当前为 793 行（符合 <= 800 行上限）；若后续继续扩展更多交互卡片，建议将时间轴或导出面板拆为独立子模块。
33. [storage-trend-timeline-and-export-01] 全量跑 `cargo test --locked -p appcycle-core` 时，既有用例 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 因隔离 worktree 路径不含 `AppCycle` 字样而失败（与本票无关），本票相关 `storage_trend`（9/9）与 `--bin appcycle`（36/36）全部通过。
34. [large-files-custom-folder-and-ai-radar-01] crates/appcycle-core 内的既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因断言进程 cwd 包含 "AppCycle"，在隔离 worktree 路径下失败（与本票改动无关，合入主仓后正常）。
35. [large-files-custom-folder-and-ai-radar-01] 若用户通过“选择目录”显式选择受保护目录（例如 ~/Downloads），当前逻辑会安全拒绝并提示错误且保留原目录/恢复默认状态；合入主仓后可在真实窗口下用 --nav cleanup 进一步视觉验收深浅色与中英文排版。
36. [startup-launchd-plist-audit-and-export-01] 合入主仓后请在主控端运行 bundle.sh 与 --nav startup（zh-Hans/en、dark/light）Zero-Hijack 视觉验收，确认页头 3 枚按钮与行尾「复制配置 / Copy Plist」按钮的视觉对齐与宽窄适配。
37. [startup-launchd-plist-audit-and-export-01] 在非主仓 worktree 目录（路径不含 AppCycle）下运行全量 cargo test -p appcycle-core 时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 会因工作目录名称断言失败（与本票改动无关）。
38. [runtime-snapshot-report-and-cli-export-01] crates/appcycle-core/src/tests_runtime.rs:116 的现有单测 native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 断言 cwd.contains("AppCycle")，在不含 AppCycle 字样的隔离 worktree 目录（workflow-self-a1c91f2b）下会失败，合入主仓后应通过全量门禁，亦可后续在独立票中改为动态匹配当前仓库名。
39. [runtime-snapshot-report-and-cli-export-01] UI 新增的「复制诊断 / Copy Report」与「导出 JSON / Export JSON」按钮已按深浅色主题与 whitespace_nowrap 规范接入，待主控合入后统一走 bundle.sh 与 Zero-Hijack 视觉快检。
40. [apps-inventory-report-and-diagnostics-01] Visual inspection via bundle.sh + peekaboo on --nav apps (zh-Hans/en, dark/light) was intentionally deferred per isolation contract for post-merge verification on the main repo.
41. [apps-inventory-report-and-diagnostics-01] In cargo test --locked -p appcycle-core, 283/284 passed; pre-existing tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof failed only because the isolated worktree path does not contain "AppCycle".
42. [apps-inventory-report-and-diagnostics-01] format_app_diagnostics_markdown reports AppEntry::running state cleanly; optionally passing live runtime footprint bytes from AppCycleView.runtime.app_footprint_bytes(app.id) could enrich diagnostics further in a future iteration without changing the current spec signature.
43. [core-test-stability-and-export-helpers-cleanup-01] 其他未在本票 owned_paths 范围内的模块（如 startup/audit.rs、proc_ports.rs、runtime/report.rs、scanner/report.rs、updates_report.rs、storage_trend_report.rs、brew_manage.rs）仍保留私有 escape_md_cell 或局部时间戳实现，后续可按需统一收敛至 fs_utils。
44. [core-test-stability-and-export-helpers-cleanup-01] space_lens.rs 与 large_files/report.rs 的导出逻辑目前仍直接拼接单次时间戳文件名，本次按规格书仅在 history.rs 与 default_apps.rs 接入 unique_export_path 防同秒覆写；如需全量防覆写可在后续独立小单扩展。
45. [core-test-stability-and-export-helpers-cleanup-01] 仅运行了 crates/appcycle-core 的 clippy（--no-deps）与全部 298 项单测；整个 workspace 范围的 clippy 与 --bin appcycle 门禁待合入主仓后统一跑全。
46. [extensions-orphan-audit-and-export-01] crates/appcycle-core/src/lib.rs 做了 1 处最小可见性接线（mod extensions_clean -> pub mod extensions_clean），使桌面端 crate 可直接调用新增的 extensions_clean::report 导出函数而无需修改 760 行的 extensions.rs。
47. [extensions-orphan-audit-and-export-01] 在隔离 worktree 目录运行全量 appcycle-core 测试时，既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因目录名不含 AppCycle 而失败（与本票无关）；定向 extensions 全部 6 项测试及 bin appcycle 的 report_actions 测试均全绿。
48. [extensions-orphan-audit-and-export-01] 主仓合入后建议统一运行 scripts/bundle.sh 与 Zero-Hijack 视觉快检（验证 Startup -> 系统扩展 在中英文深浅色模式下的胶囊与按钮排版）。
49. [migration-diff-report-and-checklist-01] crates/appcycle-core/src/tests_runtime.rs 的 native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 在隔离 worktree 路径（不含 "AppCycle" 子串）下会失败，属于既有的工作区路径断言，与本票无关。
50. [migration-diff-report-and-checklist-01] 本票未执行 .app 打包与 Zero-Hijack 视觉截图，待合入主仓后统一进行批量视觉快检（含 720px 弹窗中英文深浅色模式下的导入差异按钮条与分类胶囊排版核验）。
51. [storage-trend-view-modularize-and-cleanup-01] 主控合入后可运行 ./scripts/check.sh 及 Zero-Hijack --nav history（切换至空间增长趋势）复核视觉无回归。
52. [startup-audit-modularize-and-calendar-trigger-01] crates/appcycle-core/src/startup/audit.rs 当前为 587 行（远低于 800 行硬红线，略高于任务单参考估算的 550 行），后续如继续扩展 Markdown 报告导出或更多 launchd 字段解析，可再拆出独立 report 子模块。
53. [ui-cli-polish-slimmer-modal-brew-deps-and-help-01] 合入主仓后可由主控运行 Zero-Hijack 视觉快检，核对 Homebrew AutoDeps 窄窗下行尾「反查依赖 / Used By」按钮排版及瘦身确认框禁用态视觉样式。
54. [UI QA #6] GPUI 当前未引入 pointer-events: none 渐变覆盖层，已在 app-detail-scroll 底部增加 pb(28px) 留白并以 border_strong 强化与底部操作栏的衔接层次；后续如需渐隐遮罩可评估在 GPUI 渲染层安全实现。
55. [UI QA #6] apps_zh_dark (--nav apps, zh-Hans, dark) decision-gate 评分 visual_craft=2.57 (UNCERTAIN, exit_code=2)：详情页底部双行操作栏略显紧凑，且「关联文件与缓存」滚动区域底部边缘与操作栏衔接处可增加渐变遮罩或内边距以提升视觉层次。
56. [UI QA #6] discover_zh_dark (--nav discover, zh-Hans, dark) decision-gate 评分 visual_craft=2.97 (UNCERTAIN, exit_code=2)：筛选胶囊与热搜标签在深色模式下同行排布略偏紧凑，空目录占位卡片可适当微调对比度。
57. [rollback-vault-center-and-prune-01] src/i18n/startup.rs 新增 6 行最小匹配接线，将 PendingRoadmapConfirm::{PruneRollbacks, RestoreRollbackVault} 委托给 roadmap_confirm 中的双语文案辅助函数。
58. [rollback-vault-center-and-prune-01] src/views/rollback_vault_view.rs 经 cargo fmt 格式化后为 731 行（通过全仓 <= 800 行护栏，但高于规格书建议的 520 行），后续如需进一步精简可拆出异步动作子模块。
59. [rollback-vault-center-and-prune-01] 按隔离分支契约未执行 bundle.sh 或 peekaboo 视觉截图；合入主仓后需用 --nav history 验证中英文、深浅色下的回滚快照子标签页渲染。
60. [command-palette-power-actions-01] 合入主仓后需按验收标准运行 Zero-Hijack 视觉快检（--nav apps 下中英文深浅色界面与 ⌘K 弹窗单行排版实机验收）。
61. [command-palette-power-actions-01] 当前未对 RunDoctorCopyReport / CheckUpdatesNow 的异步 GPUI 调度链路做带 UI 窗口的集成测试，建议合入后在本地桌面环境触发一次 ⌘K 实际执行验证剪贴板写入与 Toast 提示。
62. [command-palette-power-actions-01] 多 worktree 共享 CARGO_TARGET_DIR 时，旧分支 worktree 可能在 target/ 中留下陈旧的 appcycle-core 增量 rlib（fingerprint/mtime 错配导致主仓 cargo test 报虚假 E0432）。建议后续在合入门禁失败重试或 with-build-lock.sh 切换 worktree 时，考虑自动清理本仓 crate（如 cargo clean -p appcycle-core）而非整目录，同时也能避免增量缓存累积过大（本次释放了 22.6 GiB）。
63. [brew-services-diagnostics-and-logs-01] 内置折叠控制台抽屉（src/views/brew_console.rs）按倒序（最新行在上）展示最近 80 条记录；当前已保留标准正序写入（摘要→stdout→stderr）以保证「复制日志 / Copy Log」符合时间顺序，若后续希望单次服务的 stdout+stderr 都达 40 行时顶部仍直接可见摘要标题，可在控制台视图增加分组卡片或调节展示条数。
64. [brew-services-diagnostics-and-logs-01] 主控合入 bundle 后需在完整桌面环境跑 Zero-Hijack 视觉快检，验证 Brew Hub -> 后台服务 在中英文及深浅色主题下「日志 / Logs」「复制诊断 / Copy Diag」按钮的紧凑对齐与折叠控制台展开效果。
65. [updates-changelog-preview-and-restore-all-01] 本次严格遵循隔离分支契约，未在本地打包 .app 或执行 Peekaboo 视觉验收；合入主仓后建议在 Dark/Light 与中英文模式下核验软件更新卡片按钮区、展开抽屉及已忽略汇总栏的紧凑排布。
66. [updates-changelog-preview-and-restore-all-01] 当前按钮与汇总栏文案通过模块内 pick_for(loc, zh, en) 实现双语对齐，后续如统一收口至 src/i18n/updates.rs 可一并迁移。
67. [cli-clean-automation-01] 按票面约束未修改 src/i18n/cli.rs；合入主仓后可在 help_text 中补充 appcycle clean 用法说明与对应单测。
68. [cli-clean-automation-01] 隔离分支内仅执行定向 clippy、appcycle-core cleanup 与 appcycle cli 单测；合入主仓后需在主控运行全量 ./scripts/check.sh 验证。
69. [runtime-focus-freeze-and-process-inspector-01] 单进程家族（process_count == 1）当前沿用原有不可展开样式，若需支持直接检视单进程命令行/工作目录，可在后续小票中为主行补充轻量检视触发入口；本次聚焦规格要求的已展开子进程明细行。
70. [runtime-focus-freeze-and-process-inspector-01] 隔离分支内按契约未执行 scripts/bundle.sh 与 peekaboo 视觉截图验收，需在主仓合入后由主控执行 Zero-Hijack 深浅色与中英文 UI 视觉快检。
71. [large-files-duplicate-radar-01] crates/appcycle-core/src/large_files/report.rs 的两处单测结构体字面量补充了 ..Default::default() 以适配 LargeFilesReport 新增的 duplicate_groups 字段。
72. [large-files-duplicate-radar-01] 若扫描结果超过 200 项触发截断（items.truncate(effective_limit)），重复侦测目前基于截断后的 Top 200 大文件执行；若用户同时激活类型或陈旧度过滤，一键勾选会将所有重复组的冗余副本加入 selected_paths，但移除按钮按设计仅作用于当前可见项，后续可视需求决定是否增加「仅看重复大文件」筛选胶囊。
73. [UI QA #8] 可在下一轮 Zero-Hijack 抽检中复验 runtime_en_dark.png 的 broken_media 指标（本次已通过 verify_guards.sh 与完整 check.sh，未重新执行 bundle 实拍）。
74. [UI QA #8] runtime_en_dark.png 在 --no-scan 隔离启动下，部分应用家族行（WeChat、Antigravity、ego lite、1Password）左侧图标位为空白占位（未回退到如 Python/loginwindow 的首字母头像），导致 decision-gate 触发 broken_media=0.7201 (REJECT, exit_code=1)；但页面布局、新增 Freeze Heavy (1 · 593.8 MB) 按钮及排版均完整无遮挡（visual_craft=3.08）。
75. [app-selective-reset-and-backup-01] crates/appcycle-core/src/residuals/reset.rs is currently 799 lines (within the 800-line guard); future additions should split its unit tests or backup helpers into a submodule.
76. [app-selective-reset-and-backup-01] Pressed Esc in search_input.rs clears reset_confirm_app_id without resetting roadmap.reset_modal (opening another app re-initializes cleanly; Cancel/backdrop/completion clear reset_modal explicitly).
77. [app-selective-reset-and-backup-01] Visual QA via scripts/bundle.sh and peekaboo was intentionally skipped in the isolated worker branch and should be run by the coordinator after merge.
78. [app-selective-reset-and-backup-01] Future enhancement: add an in-app UI viewer/restore flow for reset-backups/manifest.json snapshots.
79. [btm-audit-report-and-zombie-batch-clean-01] 合入主仓后需在真机 GUI 状态下跑 Zero-Hijack 视觉快检（确认 Startup -> BTM 视图顶部工具栏在窄窗口下按钮自适应换行与深浅色主题对比度）。
80. [btm-audit-report-and-zombie-batch-clean-01] 批量清理用户级僵尸项当前为直接点击触发（已严格限定 ~/Library/LaunchAgents/ 且排除 com.apple. 与软链）；如需二次确认弹窗，可在后续迭代中为 PendingRoadmapConfirm 新增枚举分支。
81. [universal-batch-slimmer-and-cli-01] AppEntry 在核心模型中无 is_system 字段，已在 scan_universal_apps 中以 app.protected // app.source == AppSource::System 及路径存在性替代过滤受保护系统应用。
82. [universal-batch-slimmer-and-cli-01] 实际调用 macOS lipo/codesign 对真实 .app 执行 --apply --yes 的端到端 CLI 运行未在隔离分支内触发，留待主控合入后按需实测；核心扫描/安全跳过/Markdown 渲染与 CLI 参数/安全拦截均已通过单元测试。
83. [tray-popover-freeze-and-quick-ops-01] 合入主仓后需通过 Zero-Hijack 在深浅色与中英文模式下复核托盘浮窗（364px 宽）及 --nav runtime 页面排版。
84. [tray-popover-freeze-and-quick-ops-01] 当前端口保鲜仅在 !ports_scanned 时触发一次扫描以避免高频开销；若用户从未打开过“监听端口”页且之后新起开发端口，后续再次弹出浮窗时可考虑按 TTL（如 30s 节流）增量重扫端口。
85. [settings-profile-backup-and-restore-01] appcycle_core::discover::pick_import_json_path / pick_export_json_path 当前对话框标题文案写死为自定义源提示，后续如需在非 owned_paths 的 discover.rs 中抽出带自定义 prompt 参数的重载，可让导出/导入弹窗提示更贴合配置档案语境。
86. [settings-profile-backup-and-restore-01] 合入主仓后需按验收标准在主仓执行 Zero-Hijack --nav settings 的中英文深浅色模式视觉快检，确认配置档案卡片排版。
87. [cleanup-item-peek-and-report-01] 本次隔离分支内按契约未执行 scripts/bundle.sh 打包与 peekaboo 真实桌面截图验收，合入主仓后可统一在暗色/浅色主题与中英文下做一次 Zero-Hijack 视觉快检，重点确认清理项内联抽屉展开后的行距与多标签徽标对齐。
88. [cleanup-item-peek-and-report-01] 若用户完成一次系统清理删除操作，PEEK_STATE 中已缓存的路径快照不会自动失效，当前可通过抽屉右上角「重新扫描 / Refresh」手动刷新，后续如需自动同步可在清理执行完成后清理对应缓存键。
89. [discover-batch-install-queue-01] crates/appcycle-core/src/discover.rs 中 install_discover_item 对 DiscoverSource::Formula 仍使用 is_valid_cask_token 校验，含 '+'/'/' 或大写字母的 Formula（如 gtk+3、tap/formula）在队列允许勾选但实际调用 brew install 时会被原函数拦截；遵循本票仅在 discover.rs 增加 pub mod queue; 的范围约束未改原函数，后续可统一改为 queue::is_valid_formula_token。
90. [discover-batch-install-queue-01] DiscoverQueueEntry 按规格书未保留 download_url 字段；若本机无 Homebrew 且队列仅含 Cask，批量安装将返回提示需 Homebrew 或无直链错误，合入主仓后按需决定是否前置提示安装 Homebrew。
91. [discover-batch-install-queue-01] 按契约未在隔离分支内执行 scripts/bundle.sh 与 peekaboo 视觉截图验收，需合入主仓后统一跑增量全量门禁与深浅色/中英文视觉快检。
92. [brew-formula-pin-and-info-01] 合入主仓后需在真机热缓存上执行增量全量门禁与 Zero-Hijack 视觉快检（含 dark/light 与 zh-Hans/en 下 Leaves/AutoDeps/Casks 行尾按钮防折行及内联详情卡片排版检查）
93. [brew-formula-pin-and-info-01] 可在后续迭代为内联详情卡片中的依赖胶囊增加一键跳转检视交互（当前为最多 12 枚只读胶囊 +N 折叠提示）
94. [cli-startup-and-btm-audit-01] BTM 扫描（scan_btm_entries）与实际 launchd 启停（toggle_startup_item）涉及本机 sfltool/launchctl 系统状态，本次在隔离分支内通过单元测试验证了参数解析、筛选逻辑、安全护栏与 JSON 组装，未在真实用户 LaunchAgents 上执行写入式启停实操；合入主仓后可在真实环境做一次端到端只读 `--json`/`--markdown` 冒烟验证。
95. [cli-startup-and-btm-audit-01] 当前仅运行了定向 CLI 单测（`cargo test --locked --bin appcycle cli`，24 passed / 63 filtered out），合入主仓后需按常规门禁运行全量 `./scripts/check.sh`。
96. [cli-startup-and-btm-audit-01] 多 worktree 共享热 CARGO_TARGET_DIR 时，若旧基线 worktree 后于主仓构建 appcycle-core，其较新的 .rlib 与 .d 指纹可能导致主仓误判 appcycle-core 为 Fresh 并链接旧版符号；建议后续在合并门禁脚本或 with-build-lock.sh 中，对主仓合并检查前执行一次轻量 touch crates/appcycle-core/src/lib.rs（或仅清理 workspace 自身产物 cargo clean -p appcycle-core -p appcycle），既保留三方依赖热缓存又杜绝跨 worktree 脏缓存。
97. [app-bundle-anatomy-lens-01] UI visual verification deferred to coordinator merge phase (Zero-Hijack --nav apps screenshot QA in dark/light and zh-Hans/en modes, per worker contract).
98. [app-bundle-anatomy-lens-01] Optional future enhancement: detect additional nested framework/plugin resource localizations beyond top-level Resources and Frameworks/*.framework if needed.
99. [reset-backup-vault-and-restore-01] 「重置配置备份」按规格在首次切换至该分段时异步加载 list_reset_backups()，切换前分段角标显示为 (0)；如需进入回滚快照页即显示真实计数，可在主控合入后于 trigger_load_rollback_vault 联动触发预加载。
100. [reset-backup-vault-and-restore-01] 隔离分支内按契约未运行 scripts/bundle.sh 与 peekaboo 视觉截图，待合入主仓后统一跑全量门禁与中英文/深浅色 Zero-Hijack 视觉快检。
101. [UI QA #11] 历史记录条目中的 title/detail 为持久化存储的写入时语言文本（时间戳与分类徽章已随当前语言实时本地化），如需历史条目正文跨语言动态切换，需后续演进改为结构化事件模板存储。
102. [UI QA #11] 本次改动已通过 verify_guards.sh 与完整 check.sh 验证，未重复打包运行新一轮 Zero-Hijack 截图抽检，待主控下一批次视觉快检复核 visual_craft 得分。
103. [UI QA #11] discover_zh_dark.png 在 --no-scan 初始空状态下 visual_craft=2.9565 (UNCERTAIN, exit_code=2)，无红线问题，空状态卡片留白较多导致视觉完成度略低于 3.0 阈值
104. [UI QA #11] history_en_light.png 浅色模式下 visual_craft=2.9717 (UNCERTAIN, exit_code=2)，无红线问题、无裁切或遮挡，浅色卡片层次与对比度略逊于深色模式（且历史记录条目内容保留写入时语言）
105. [universal-batch-slimmer-ui-01] 命令面板（command_palette.rs）暂未增加直达 CleanupSubTab::UniversalSlim 的快捷命令，合入主仓后可按需补充以避免本次并发修改 conflict。
106. [universal-batch-slimmer-ui-01] 当前批量瘦身扫描通过 scan_universal_apps(..., None) 聚合统计受阻应用数量并展示运行中/非 ARM64 受阻项；若需在列表中同时展示商店/沙盒受阻应用详情，后续可扩展核心层扫描过滤参数。
107. [universal-batch-slimmer-ui-01] 视觉快检（bundle.sh + peekaboo）按隔离分支契约留待合入主仓后由主控统一执行。
108. [runtime-orphans-triage-and-report-01] src/views/runtime_orphans_extra.rs 当前为 548 行（远低于 800 行硬性护栏，但略高于任务单参考建议的 480 行，后续如继续扩充可拆出按钮/状态辅助子文件）。
109. [runtime-orphans-triage-and-report-01] 本隔离分支未执行 .app 打包与 Zero-Hijack 视觉截图，待合入主仓后统一跑 `--nav runtime` 中英文与深浅色主题渲染验收。
110. [default-apps-plan-import-and-restore-01] pick_import_json_path 目前沿用 discover.rs 中的既定文件选择器提示语；若需为默认应用方案定制专属提示语，可在后续单独票据中参数化 pick_import_json_path。
111. [default-apps-plan-import-and-restore-01] 合入主仓后需在真机 macOS 上通过 Zero-Hijack 流程检查浅色/深色与中英文模式下的导入差异预览卡片视觉排版。
112. [space-lens-breakdown-and-top-files-01] 在深层 Top 文件扫描中若单目录文件极多且触发 MAX_NODES=80_000 截断，当前静默返回已扫描到的 Top 10 结果；后续可视需求补充 truncated 标记提示用户。
113. [space-lens-breakdown-and-top-files-01] 当前智能筛选切换仅作用于主列表（treemap 与类型占比条仍反映整目录全景构成），若后续需要联动筛选 treemap 可按需扩展。
114. [apps-bulk-select-and-batch-uninstall-01] src/views/apps_page/bulk_ops.rs 当前 637 行（满足 <=800 行仓库护栏，略高于任务单中 <=550 行建议），后续如有需要可将弹窗子组件拆出。
115. [apps-bulk-select-and-batch-uninstall-01] crates/appcycle-core/src/batch_uninstall.rs 当前 790 行（满足 <=800 行仓库护栏），后续若继续扩充单测可考虑将 #[cfg(test)] 拆入独立 tests_batch_uninstall.rs。
116. [apps-bulk-select-and-batch-uninstall-01] 按隔离分支交付契约未在工人分支内打包 .app 或运行 peekaboo 视觉截图，需合入主仓后统一进行 --nav apps 中英文深浅色模式视觉快检。
117. [apfs-snapshots-retention-prune-01] 合入主仓后可统一执行全量 ./scripts/check.sh 及 Zero-Hijack 后台视觉验收（检查深浅色主题与中英文下策略胶囊、预览文案与内联确认条渲染）。
118. [apfs-snapshots-retention-prune-01] 若后续需支持自定义保留数量或按天保留，可直接扩展 ApfsRetentionPolicy 并复用 plan_apfs_retention 与内联确认框架。
119. [project-purge-sort-search-and-report-01] 已按隔离交付契约跳过 .app 打包与 peekaboo 截图，合入主仓后可补做 Zero-Hijack 视觉快检（中英文 + 深浅色下开发者项目清理工具栏换行与按钮排版）。
120. [cli-toolchain-audit-and-upgrade-01] 当前 --eco 过滤严格支持规格书列出的 9 类生态（npm/pnpm/bun/cargo/rustup/uv/pipx/go/gh），未把 inspect_installed_toolchains 中的 NVM 单独作为 --eco 筛选值暴露；如有需要后续可在 SUPPORTED_TOOLCHAIN_ECOSYSTEMS 中补充 nvm。
121. [cli-toolchain-audit-and-upgrade-01] 本次单元与定向测试覆盖参数解析、生态过滤、Markdown 报告转义及空/异常升级短路；真实联网探测与包管理器现场升级路径未在离线单元测试中触发外部命令执行。
122. [brew-hub-doctor-and-health-01] 主仓合入后建议执行 Zero-Hijack 视觉验收：打开 Discover -> Homebrew 控制台，检查中英文及深浅色模式下顶部「环境诊断 / Brew Doctor」按钮与内联诊断展开卡片的间距与滚动容器表现。
123. [brew-hub-doctor-and-health-01] 如后续 `brew doctor` 出现多行建议命令或含环境变量导出的 PATH 修复指引，可在只读卡片中按需扩充多条命令列表预览（当前按规格仅提取首条白名单命令供一键复制）。
124. [adopt-center-filter-and-brewfile-01] 隔离分支未运行 scripts/bundle.sh 与 peekaboo 视觉截图，待合入主仓后由主控执行增量全量门禁与中英文/深浅色 Zero-Hijack 视觉快检。
125. [adopt-center-filter-and-brewfile-01] 本票严格限定在 owned_paths 内未修改 adopt_actions.rs；当前在点击遮罩与「取消」按钮时会重置策略筛选，若需在重新打开弹窗或启动批量接管后自动重置筛选，可在合入后于 open_batch_adopt_modal 补充接线。
126. [runtime-ports-exposure-and-batch-release-01] 合入主仓后可补充 Zero-Hijack 视觉快检（检查端口页暗/亮双主题下暴露面徽章、筛选胶囊与批量释放按钮换行与对比度）。
127. [runtime-ports-exposure-and-batch-release-01] 如需在后续迭代增强，可为批量释放成功事件接入 HistoryKind::Clean 操作历史记录及按 PID 合并展示其监听端口列表的 Tooltip。
128. [history-filter-and-retention-prune-01] 合入主仓后由主控执行全量 scripts/check.sh 门禁及 Zero-Hijack 深浅色/中英文视觉验收（含 >30/>50 条记录下的保留裁剪按钮与空态重置态）。
129. [history-filter-and-retention-prune-01] 当 history.json 通过老版本仅包含“X 天前”等非标准相对标签时，当前归类为 Older；如有历史样本出现此类格式可按需扩充解析分支。
130. [updates-selective-batch-and-skip-running-01] 合入主仓后需补跑 --nav updates（zh-Hans/en、dark/light）Zero-Hijack 视觉验收与全量 ./scripts/check.sh
131. [updates-selective-batch-and-skip-running-01] 当前「忽略选中」统一写入 settings.ignore_app 永久忽略规则，若后续需要可追加「仅跳过当前版本」切换项
132. [updates-selective-batch-and-skip-running-01] 多选态与跳过运行中开关使用模块内 thread_local 状态，不跨应用重启持久化（未改动 settings schema）
133. [startup-launchd-inspector-and-logs-01] 视觉布局尚未在隔离分支内执行真实窗口渲染与截图验收（遵循契约禁止跑 scripts/bundle.sh 与 peekaboo），合入主仓后需通过 Zero-Hijack 验证 --nav startup（zh-Hans/en、dark/light）下的行内抽屉排版、长命令行换行与按钮溢出表现。
134. [startup-launchd-inspector-and-logs-01] src/views/startup_page/inspector_drawer.rs 当前 796 行（接近 800 行上限），后续若继续扩展抽屉内交互，建议将非 UI 状态机或单测拆至独立子模块。
135. [runtime-sleep-blockers-inspector-01] Spec 中提及 HistoryKind::Runtime，但当前 crates/appcycle-core/src/models.rs 仅包含 Install/Update/Uninstall/Clean/Config；遵循 owned_paths 边界未修改 models.rs，暂复用 HistoryKind::Clean 记录终止历史（与 runtime_actions.rs 现有释放端口/强杀一致）。
136. [runtime-sleep-blockers-inspector-01] 隔离分支内按契约未执行 scripts/bundle.sh 与 peekaboo 视觉验收，待主控合入后统一执行增量构建与 Zero-Hijack 深浅色视觉快检。
137. [runtime-sleep-blockers-inspector-01] 可按需在后续票中补充命令面板直达「休眠拦截」页签或 CLI 导出支持。
138. [cli-large-files-and-snapshots-ops-01] appcycle large-files 在传入 --kind/--stale-days/--duplicates 且同时传入 --limit 时，目前按规格先通过 scan_large_files/scan_large_files_in_custom_dir 取前 limit 项再过滤；若后续需要先过滤后截断，可在 core 层新增带过滤条件的扫描入口。
139. [cli-large-files-and-snapshots-ops-01] appcycle snapshots 的 --apply 真实 tmutil 删除与 --dir 真实磁盘扫描未在单元测试中触发真实系统快照修改，合入主仓后可结合常规全量门禁做无损 dry-run 冒烟。
140. [app-capabilities-schemes-inspector-01] src/views/app_detail_extra/capabilities.rs 经 cargo fmt 格式化后为 675 行（符合仓库 <= 800 行硬红线与 verify_guards.sh，但高于规格书参考建议的 <= 520 行，后续如需可继续拆分子渲染函数）；视觉截图验收与完整集成测试待主控合入后统一执行。
141. [app-capabilities-schemes-inspector-01] 可在后续迭代为 URL Schemes 胶囊补充鼠标悬停提示或展示 CFBundleURLName / CFBundleTypeRole，以及对超大规模 CFBundleDocumentTypes 的按需重扫按钮。
142. [UI QA #16] runtime_en_light（--nav runtime --lang en --appearance light）：新增第 4 枚「Sleep Blockers」子页签后，英文模式下左侧 4 个子页签与右侧工具按钮同处一行空间不足，导致左侧子页签折为 2 行且右侧按钮组垂直居中悬浮，触发 decision-gate ui-qa 的 layout_overlap_or_clip=0.4237 与 visual_craft=2.9433（肉眼复核无实际重叠、裁切或不可用）；建议将运行监控页签栏与右侧操作栏拆分为独立行或改为顶部对齐并收紧英文页签文案（关联票：runtime-sleep-blockers-inspector-01）。
143. [discover-preinstall-preview-drawer-01] src/views/discover_page/preview_drawer.rs 为 499 行（满足 <= 800 行硬红线，但略高于规格书中建议的 420 行，若需可后续进一步精简）。
144. [discover-preinstall-preview-drawer-01] UI 渲染与 Zero-Hijack 视觉快检（`--nav discover` 中英文与深浅色主题截图）未在隔离分支内执行，需在主仓合入后统一验收。
145. [discover-preinstall-preview-drawer-01] `fetch_discover_install_preview` 的真实 `brew info --json=v2` 子进程分支未在本票单测中联调实测（单测已覆盖离线降级与 `merge_brew_package_info` 合并逻辑）。
146. [brew-hub-tap-and-cleanup-preview-01] 主仓合入后需执行 Zero-Hijack 视觉快检（`--nav discover` 切至 Homebrew 控制台，核验中英文深浅色模式下的 Taps 行徽章/按钮与缓存清理干跑预演卡片排版）以及全量 `--bin appcycle` 测试。
147. [brew-hub-tap-and-cleanup-preview-01] 由于移除了旧弹窗确认路径 `PendingRoadmapConfirm::BrewUntap` 与 `render_brew_taps_rows` 以满足 `-D warnings` 零死代码门禁，并发合入时请留意 `src/views/brew_hub_extra.rs`、`src/i18n/brew.rs`、`src/views/roadmap_state.rs`、`src/views/roadmap_confirm.rs` 与 `src/i18n/startup.rs` 的最小清理 diff。
148. [extensions-pluginkit-toggle-and-orphan-batch-01] 隔离分支按契约未执行 scripts/bundle.sh 与 Zero-Hijack peekaboo 视觉截图，需合入主仓后统一查验 --nav startup（系统扩展页）在中英文及深浅色模式下的按钮对齐与内联确认条排版。
149. [extensions-pluginkit-toggle-and-orphan-batch-01] 单元测试已覆盖 pluginkit 标识符校验/拦截分支与候选筛选/去重/缺失失败分类；真实 /usr/bin/pluginkit -e 启停及真实用户目录孤儿扩展移入废纸篓流程未在隔离单测中触发实机副作用。
150. [storage-trend-forecast-and-compare-01] 在双基线区间对比模式下，render_kpi_row 第 4 个 KPI 标题仍沿用 src/i18n/storage_trend.rs 中的「距基线时长 / Since Baseline」（未修改非 owned_paths 的 i18n 文件），已通过对比目标行右侧区间徽章明确展示旧基线到新基线的正向时间跨度。
151. [storage-trend-forecast-and-compare-01] 未在隔离分支内执行 scripts/bundle.sh 或 peekaboo Zero-Hijack 视觉截图，需在合入主仓后由主控在 --nav history 中英文深浅色模式下做视觉复检。
152. [system-doctor-dashboard-01] 可在后续小票中为 `⌘K` 命令面板（`command_palette_actions.rs`）补充直接打开「设置 → 健康体检」的快捷条目；因不在本票 `owned_paths` 范围内暂未修改。
153. [system-doctor-dashboard-01] 桌面端 GPUI 视图已通过编译、clippy 与纯逻辑单测；实际 `.app` 打包及 `--nav settings` Zero-Hijack 视觉截图验收留待主控合入主仓后统一执行。
154. [migration-full-stack-bundle-01] Esc 键在 src/search_input.rs 关闭换机弹窗时未同步调用 clear_bundle_import_state()（遵循 owned_paths 隔离未改动该文件），主仓合入后可按需补齐一致清理。
155. [migration-full-stack-bundle-01] 按隔离分支契约未在 worker 内运行 scripts/bundle.sh 与 peekaboo 视觉验收；合入主仓后建议对换机弹窗在导出一排换行及全栈摘要卡展开状态下的 620px 最大高度排版做一次 Zero-Hijack 视觉快检。
156. [migration-full-stack-bundle-01] 多 worktree 复用主仓共享 CARGO_TARGET_DIR（scripts/with-build-lock.sh）时，若并行 worktree 基于较旧 commit 编译了 appcycle-core，其产物 mtime 会晚于主工作区已合并的新增模块（如 doctor::remediation、migration::bundle），导致 Cargo 增量指纹误复用旧版 libappcycle_core.rlib。建议后续在主控合入验收前对 workspace crate 执行 cargo clean -p appcycle-core 或在 scripts/with-build-lock.sh 中为不同 worktree 隔离/清理本地 workspace 产物指纹。
157. [runtime-open-files-and-single-proc-inspector-01] Zero-Hijack 视觉快检（--nav runtime 下中英文与深浅色单进程家族检视与打开文件面板排版验证）按契约留待主控合入后统一执行
158. [runtime-open-files-and-single-proc-inspector-01] 若需在打开文件列表为外置卷宗新增整卷筛选或一键定位挂载卷根路径，可作为后续增量优化推进
159. [cli-ports-exposure-and-sleep-blockers-01] src/cli_runtime_ext.rs 含完整单元测试共 741 行（满足 ≤ 800 行仓库硬护栏，后续若继续扩展更多运行态子命令建议再拆测试/渲染子模块）；单元测试严格遵循无副作用原则，未在单测中对本机进程执行真实 terminate_single_process 查杀或强制依赖本机 pmset 活跃断言，可在合入主仓后结合真机 CLI 冒烟（appcycle ports --exposed --markdown / appcycle ps --sleep-blockers --markdown）做一次人工确认。
160. [core-guards-modularize-and-formula-fix-01] crates/appcycle-core/src/discover.rs 当前为 796 行，后续新增 Discover 功能或单测建议将其拆分至 crates/appcycle-core/src/discover/ 子模块（如 tests.rs 或 github.rs）。
161. [core-guards-modularize-and-formula-fix-01] scripts/verify_guards.sh 的第 3 项检查仅按文件名 starts_with("tests") 跳过单测文件，本票通过给 *_tests.rs 顶部保留 #[cfg(test)] 保持兼容；后续若需统一支持 *_tests.rs 命名约定，可在专门护栏票中扩展 verify_guards.sh。
162. [updates-toolchain-inventory-drawer-01] 若用户先展开抽屉再等待后台在线检查更新完成，需点击抽屉右上角「刷新」以同步最新的 target_version；后续可考虑在 updates 变更时自动触发一次轻量化重关联。
163. [updates-toolchain-inventory-drawer-01] Rustup 由 inspect_installed_toolchains 单独计数，而 collect_all_installed_tools 仅探测各语言包清单，因此点击 Rustup 徽章时会显示空筛选提示并提供「全部」复位按钮。
164. [updates-toolchain-inventory-drawer-01] 本隔离分支按契约未执行打包与 Zero-Hijack 截图，合入主仓后需通过 --nav updates 验收中英文与深浅色排版。
165. [ui-modularize-esc-consistency-and-palette-01] src/views/command_palette_actions.rs 当前为 788 行（已满足 <= 800 行红线），后续若继续扩展命令表或单测，建议将 #[cfg(test)] 拆至独立测试文件。
166. [ui-modularize-esc-consistency-and-palette-01] src/views/runtime_page/sleep_blockers.rs 做了 1 行最小接线改动（将 trigger_refresh_sleep_blockers 可见性从 pub(super) 调整为 pub(crate)），供 command_palette.rs 调用。
167. [ui-modularize-esc-consistency-and-palette-01] 换机迁移弹窗 Esc 清理与真实窗口交互渲染（Zero-Hijack / Peekaboo）按契约留待合入主仓后统一视觉快检。
168. [core-export-helpers-unify-and-dedup-01] extensions_clean/report.rs 保留了含 sanitize_terminal_text 终端安全清洗的私有 sanitize_md_cell，未与 escape_markdown_cell 强行合并以免削弱控制字符/ANSI 过滤。
169. [core-export-helpers-unify-and-dedup-01] 7 个导出模块中各自重复的 ensure_export_dir / ensure_real_export_dir 目录非软链校验逻辑，后续可考虑进一步收敛至 fs_utils。
170. [cli-apps-inventory-and-inspect-01] 合入主仓后，可在 src/i18n/cli.rs 的 help_text 中补充 `appcycle apps` / `appcycle apps inspect` 用法说明，并在 src/cli.rs 的 help_text_switches_between_locales_and_lists_core_commands 单测中同步校验（本票按契约未触碰被在途票占用的 src/i18n/cli.rs）。
171. [cli-apps-inventory-and-inspect-01] 合入主仓后按统一流程补充全量 `./scripts/check.sh` 与无头 CLI 实机烟测（如 `appcycle apps --sort size --limit 5 --markdown` 与 `appcycle apps inspect <target> --security --json`）。
172. [runtime-memory-cpu-telemetry-sparklines-01] 合入主仓后需通过 Zero-Hijack 视觉快检（--nav runtime 在 zh-Hans/en 与 dark/light 下）核验三联卡 Sparkline 柱状对齐、活跃负载卡「复制趋势」与「恢复全部冻结」并存时的截断表现。
173. [runtime-memory-cpu-telemetry-sparklines-01] 若后续需要更细粒度的时间轴回溯，可在 TelemetryPoint 或交互层补充悬停 Tooltip 展示单柱采样时间戳与瞬时数值。
174. [ui-vault-preload-trend-kpi-and-peek-sync-01] src/views/rollback_vault_view/reset_backups.rs 拆分测试后经标准 rustfmt 格式化为 740 行（已满足 <= 800 行硬红线且较原 792 行减少 52 行），但未强行压到 <= 680 行；如需进一步降至 <= 680 行，后续可将文案生成辅助（confirm_copy/restore_outcome_copy/delete_outcome_copy）继续拆入独立子模块。
175. [ui-vault-preload-trend-kpi-and-peek-sync-01] src/app_actions_clean.rs 中实际执行系统清理选中项的方法名为 run_cleanup（规格书描述中称为 clean_selected_items），已在 run_cleanup 路径完成 Peek 缓存失效接线；clean_app_cache 与 clean_pending_removal 处理应用残留，未并入 cleanup_items 的 Peek 失效范围。
176. [ui-vault-preload-trend-kpi-and-peek-sync-01] 未在隔离分支内执行 .app 打包与 peekaboo 真实渲染截图验证（按契约留待合入主仓后统一检查）。
177. [custom-sources-github-autofill-and-health-01] 真实公网 GitHub API 识别与 HTTPS HEAD/Range 探活以及 --nav discover 打开管理自定义源弹窗的中英文/深浅色视觉验收需在合入主仓后由主控执行。
178. [custom-sources-github-autofill-and-health-01] 若后续需要针对单条自定义源在行内单独重测或悬浮展示具体 HTTP 失败原因细节，可在 health.rs 徽章 tooltip 扩展。
179. [cli-brew-ops-and-diagnostics-01] appcycle brew info <pkg> 当前按先 Formula 后 Cask 顺序探测；若后续需要显式区分同名 Formula/Cask，可按需增加 --formula / --cask 选项。
180. [cli-brew-ops-and-diagnostics-01] appcycle brew services 目前复用 inspect_brew_inventory() 并发采集全量字段；若后续追求极致低延迟，可在 appcycle-core 抽离仅拉取 brew services list 的轻量函数。
181. [large-files-folder-hotspots-and-dup-filter-01] src/views/large_files_view/hotspots.rs 总行数（含单元测试）为 424 行（其中生产代码约 310 行，远低于 800 行硬红线，略高于规格中建议的 400 行）；后续如继续扩充可视化交互，可将单测或卡片子渲染进一步拆薄。
182. [large-files-folder-hotspots-and-dup-filter-01] 热点目录卡片「Space Lens / 空间透视」直达跳转与中英文/深浅色排版待主控合入后统一执行 Zero-Hijack 视觉验收。
183. [apps-linked-ecosystem-lens-01] Spec 中提及的 SystemExtensionItem 在仓库实际领域模型中命名为 appcycle_core::extensions::ExtensionItem，已按实际类型精确对齐实现。
184. [apps-linked-ecosystem-lens-01] 按照隔离分支契约，未在 worker 内执行 scripts/bundle.sh 或 peekaboo 视觉验收；合入主仓后需由主控执行全量门禁与 --nav apps（zh-Hans/en、dark/light）Zero-Hijack 视觉验收。
185. [apps-linked-ecosystem-lens-01] 后续可扩展单条启动项/扩展的在 Finder 中显示快捷按钮，或支持详情页就地触发 BTM 关联启动项联动刷新。
186. [default-apps-uti-inspector-and-category-filter-01] src/views/default_apps_view/probe_bar.rs 当前 654 行（含约 115 行单元测试），严格满足 <= 800 行硬红线，但略高于规格书建议的 460 行（主要由 rustfmt 垂直展开 GPUI 链式布局引起），后续可按需再提布局 helper。
187. [default-apps-uti-inspector-and-category-filter-01] 按隔离分支契约未运行 scripts/bundle.sh 与 peekaboo 视觉验收，合入主仓后需执行全量门禁 ./scripts/check.sh 及深浅色/中英文 Zero-Hijack 视觉快检。
188. [uninstall-modal-residual-picker-and-backup-01] Esc 键关闭弹窗路径（src/search_input.rs）未在 owned_paths 内改动；若用户按 Esc 关闭后立即再次打开同一 app_id 的卸载弹窗，thread_local! 状态将沿用上次勾选状态（跨应用打开或通过取消/遮罩/确认关闭均会自动重置），后续可在主仓合入时按需补接重置钩子。
189. [uninstall-modal-residual-picker-and-backup-01] 主控合入后可在共享热缓存上执行 scripts/bundle.sh 与 Zero-Hijack 视觉验收（中英文、深浅色弹窗 520px 排版与滚动列表截断检查）。
190. [uninstall-modal-residual-picker-and-backup-01] 当用户在弹窗同时勾选多个关联应用并开启卸载前备份时，当前按主目标应用（modal.app_id）的已选非共享配置执行备份（可覆盖主应用与被勾选关联应用独占的共享配置），后续可按需扩展为对所有被勾选关联应用逐一备份。
191. [security-audit-duplicate-prune-and-detail-drawer-01] UI 视觉截图（Zero-Hijack + peekaboo）留待合入主仓后统一验收。
192. [security-audit-duplicate-prune-and-detail-drawer-01] `crates/appcycle-core/src/security_audit/triage.rs` 当前为 798 行（符合 <= 800 行护栏），后续若继续扩展更多 Entitlements 规则或单测建议拆出独立子模块。
193. [security-audit-duplicate-prune-and-detail-drawer-01] 重复副本去重完成后的本地缓存刷新暂沿用内存状态同步（`self.apps`、`roadmap.security_audit.report`、`reclaimed_total_bytes`、`volume_space`、`HistoryKind::Uninstall`），未额外触发全量快照写盘。
194. [space-lens-multi-select-and-quick-bookmarks-01] src/views/space_lens_view/batch_bookmarks.rs 当前为 784 行（已满足 <= 800 行红线），后续若继续扩展多选或书签交互可进一步拆分测试或纯辅助函数。
195. [space-lens-multi-select-and-quick-bookmarks-01] 多选与书签胶囊均使用双语文本与既有语义色板（accent/danger/surface），合入主仓后可结合 Zero-Hijack 视觉快检确认实际宽窄窗口下的换行排布效果。
196. [UI QA Batch #22] APPCYCLE_FAST_BUNDLE=1 scripts/bundle.sh 失败 (24.8s): ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^ no `save_space_bookmarks` in `space_lens`    /     /                        /    /     /                        no `remove_space_bookmark` in `space_lens`    /     no `plan_space_batch_delete` in `space_lens`  For more information about this error, try `rustc --explain E0432`. error: could not compile `appcycle` (bin "appcycle") due to 3 previous errors
197. [doctor-history-trend-and-diff-01] crates/appcycle-core/src/doctor/history.rs (554 lines) and src/views/doctor_view/history_strip.rs (468 lines) pass the 800-line hard guard, though they exceed the 420-line soft target in the spec mainly due to comprehensive inline #[cfg(test)] suites and cargo fmt multi-line expansion.
198. [doctor-history-trend-and-diff-01] Isolated worker did not run scripts/bundle.sh or peekaboo visual QA per contract; run Zero-Hijack visual verification on Settings -> Doctor (zh-Hans/en, dark/light) after merging the bundle.
199. [cli-updates-and-purge-automation-01] src/cli_updates.rs 当前为 688 行（满足仓库 verify_guards.sh 的 <= 800 行硬红线，但高于规格书提及的 500 行参考上限；主因根包未直接依赖 serde 需手写字段序列化与完整单测夹具，后续可将 CliUpdatesApplyReport 下沉至 appcycle-core 并启用 #[derive(Serialize)] 以进一步瘦身）。
200. [cli-updates-and-purge-automation-01] 按契约未修改已达 790 行的 src/i18n/cli.rs，help_text() 中 updates/purge 的新增选项文案需在后续拆分 i18n/cli 模块时同步补齐。
201. [cli-updates-and-purge-automation-01] 真实升级执行（upgrade_homebrew_package / upgrade_toolchain_item_to）与磁盘清理（clean_purge_artifacts）属于外部副作用路径，分支内单测仅覆盖参数解析、过滤、安全拦截与规划分类，未在真实环境触发变更。
202. [universal-slimmer-preview-and-sort-filter-01] src/views/universal_slim_view/actions.rs 添加了 1 行 #[cfg(test)] 于 visible_candidates 以消除 --all-targets 下的 dead_code 告警并保留现有单测。
203. [universal-slimmer-preview-and-sort-filter-01] src/views/universal_slim_view/inspect_drawer.rs 受 rustfmt 链式排版影响为 726 行（满足全仓 <=800 行硬红线，高于规格书 440 行软预估），后续可按需再拆出独立 filter_bar 子模块。
204. [universal-slimmer-preview-and-sort-filter-01] trigger_quit_running_slim_app 在 quit_app 返回 Ok(()) 后乐观将 view.apps 对应项 running 置为 false 并触发重扫；若个别应用退出异步延迟，后续可补一次进程存活校验。
205. [universal-slimmer-preview-and-sort-filter-01] 遵循隔离分支约定未执行 bundle.sh 与 peekaboo，合入主仓后需由主控执行 --nav cleanup 中英文深浅色 Zero-Hijack 视觉快检。

## 已剥离黑名单
| ID | 标题 | 原因 | 时间 |
| --- | --- | --- | --- |
| `security-audit-export-01` | 安全审计合规态势可视化与 Markdown/JSON 报告导出 | BudgetExceeded (1500s): budget of 1500 s exceeded | `2026-12-31T20:46:51+08:00` |

## UI_QA_DEFERRED 延迟视觉验收队列
（暂无）

## 轮次验收与视觉评分日志
| 轮次 | 交付数 | 视觉快检 | 累计交付 | 时间 |
| --- | --- | --- | --- | --- |
| R1 | 3 | 累计满 3 票 UI 改动后自动触发批量快检 | 3 | `2026-12-31T20:33:37+08:00` |
| R2 | 3 | MINOR: Batch #1 共抓取 4 张隔离截图并完成 decision-gate (ui-qa) 评测（无残留隔离进程）：1) history_zh_dark: PASS, visual_craft=3.20, exit_code=0；2) apps_en_dark: REJECT (layout_overla | 6 | `2026-12-31T20:44:37+08:00` |
| R3 | 3 | PASS: Batch #2 Zero-Hijack 视觉快检全部 PASS（4/4，无残留隔离进程）： 1. discover_zh_dark (--nav discover --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.01, exi | 9 | `2026-12-31T20:53:33+08:00` |
| R4 | 3 | PASS: Batch #3 Zero-Hijack UI 视觉快检全部 PASS（4/4，exit_code 均为 0，平均 visual_craft 3.19/4.0，已验证无残留隔离进程）：runtime_zh_dark.png PASS (visual_craft=3.03, exit_code=0)；clea | 12 | `2026-12-31T21:01:24+08:00` |
| R5 | 3 | PASS: Batch #4 Zero-Hijack 视觉快检全部 PASS（4/4，零崩溃、零白屏、零遮挡/裁切，隔离进程已彻底清理）： - history_zh_dark (--nav history --lang zh-Hans --appearance dark): PASS / visual_craft=3. | 15 | `2026-12-31T21:12:51+08:00` |
| R6 | 3 | PASS: Batch #5 Zero-Hijack 视觉快检全部通过（4/4 PASS，无残留隔离进程）： 1. runtime_zh_dark (--nav runtime --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.07, exi | 18 | `2026-12-31T21:21:20+08:00` |
| R7 | 3 | MINOR: Batch #6 Zero-Hijack 抽检 4 组视图（零崩溃/白屏/严重遮挡/文字裁切，所有 fail_reasons 均为空，隔离进程已全部清理）：apps_zh_dark: UNCERTAIN (visual_craft=2.57, exit_code=2); history_en_light: | 21 | `2026-12-31T21:28:34+08:00` |
| R8 | 3 | PASS: Batch #7 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）： 1. history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.13, exi | 24 | `2026-12-31T21:36:50+08:00` |
| R9 | 3 | PASS: Batch #7 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）： 1. history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.13, exi | 27 | `2026-12-31T21:43:21+08:00` |
| R10 | 3 | MINOR: Batch #8 Zero-Hijack 抽检完成（4 张截图，隔离进程已全部清理）：1) updates_zh_dark.png: PASS, visual_craft=3.12, exit_code=0；2) runtime_en_dark.png: REJECT (broken_media=0.72 | 30 | `2026-12-31T21:50:39+08:00` |
| R11 | 3 | PASS: Batch #9 Zero-Hijack 视觉快检完成（共 4 张截图，均正常渲染且隔离进程已全部清理）：apps_zh_dark: UNCERTAIN (visual_craft=2.83, exit_code=2, fail_reasons=[]); startup_zh_dark: PASS (vis | 33 | `2026-12-31T21:56:57+08:00` |
| R12 | 3 | PASS: Batch #10 Zero-Hijack UI QA 4/4 PASS (all exit_code=0, isolated processes verified cleaned): settings_zh_dark=PASS (visual_craft=3.24), cleanup_zh_dark=PA | 36 | `2026-12-31T22:08:21+08:00` |
| R13 | 3 | MINOR: Batch #11 Zero-Hijack 视觉抽检共抓取 4 张截图（均已清理隔离进程，无残留）：1) discover_zh_dark.png (--nav discover --lang zh-Hans --appearance dark): verdict=UNCERTAIN, visual_cr | 39 | `2026-12-31T22:26:30+08:00` |
| R14 | 3 | PASS: Batch #12 Zero-Hijack 视觉快检（4/4 PASS，无残留隔离进程）：cleanup_zh_dark.png (PASS, visual_craft=3.17, exit_code=0，可见新增「二进制瘦身」子标签且单行无溢出)；runtime_en_dark.png (PASS, vi | 42 | `2026-12-31T22:34:48+08:00` |
| R15 | 3 | PASS: Batch #13 Zero-Hijack 视觉快检全部通过（4/4 PASS，所有隔离进程已彻底清理）： - cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): PASS / visual_craft=3.17 / exit_ | 45 | `2026-12-31T22:42:44+08:00` |
| R16 | 3 | PASS: Batch #13 Zero-Hijack 视觉快检全部通过（4/4 PASS，所有隔离进程已彻底清理）： - cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): PASS / visual_craft=3.17 / exit_ | 48 | `2026-12-31T22:47:57+08:00` |
| R17 | 3 | PASS: 4/4 PASS (mean visual_craft=3.21): cleanup_zh_dark=PASS(3.12, exit=0), discover_en_dark=PASS(3.17, exit=0), apps_zh_light=PASS(3.26, exit=0), cleanup_en_l | 51 | `2026-12-31T22:54:51+08:00` |
| R18 | 3 | PASS: Batch #15 Zero-Hijack 视觉快检全部 PASS（4/4，exit_code=0，无残留隔离进程）：runtime_zh_dark.png PASS (visual_craft=3.04, exit_code=0)；history_zh_dark.png PASS (visual_craf | 54 | `2026-12-31T23:10:37+08:00` |
| R19 | 3 | MINOR: Batch #16 Zero-Hijack 视觉快检（4 张截图，隔离进程已全部清理）：startup_zh_dark PASS (visual_craft=3.19, exit_code=0)；runtime_zh_dark PASS (visual_craft=3.18, exit_code=0)；r | 57 | `2026-12-31T23:19:26+08:00` |
| R20 | 3 | PASS: Batch #17 Zero-Hijack 视觉快检全部通过（4/4 PASS，exit_code=0，无残留隔离进程）：discover_zh_dark.png PASS (visual_craft=3.10, exit_code=0)；discover_en_light.png PASS (visual | 60 | `2026-12-31T23:29:28+08:00` |
| R21 | 3 | PASS: Batch #18 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃/白屏/遮挡/裁切，隔离进程已彻底清理）： - history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visu | 63 | `2026-12-31T23:42:12+08:00` |
| R22 | 3 | PASS: Batch #18 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃/白屏/遮挡/裁切，隔离进程已彻底清理）： - history_zh_dark.png (--nav history --lang zh-Hans --appearance dark): verdict=PASS, visu | 66 | `2026-12-31T23:50:23+08:00` |
| R23 | 3 | PASS: Batch #19 Zero-Hijack 视觉快检全部 PASS（4/4，均无崩溃、白屏、遮挡或文字裁切，隔离进程已全部清理）： - runtime_dark_zh (--nav runtime --lang zh-Hans --appearance dark): verdict=PASS, visual | 69 | `2026-12-31T23:56:15+08:00` |
| R24 | 3 | PASS: Batch #20 Zero-Hijack 视觉快检（4/4 PASS，无残留进程）：runtime_zh_dark (--nav runtime, zh-Hans, dark) PASS visual_craft=3.05 exit_code=0；history_en_dark (--nav histor | 72 | `2027-01-01T00:06:46+08:00` |
| R25 | 3 | PASS: Batch #20 Zero-Hijack 视觉快检（4/4 PASS，无残留进程）：runtime_zh_dark (--nav runtime, zh-Hans, dark) PASS visual_craft=3.05 exit_code=0；history_en_dark (--nav histor | 75 | `2027-01-01T00:19:43+08:00` |
| R26 | 3 | PASS: Batch #21 Zero-Hijack UI 快检全部通过（4/4 PASS，隔离进程已全部清理）： - cleanup_zh_dark (--nav cleanup --lang zh-Hans --appearance dark): verdict=PASS, visual_craft=3.19,  | 78 | `2027-01-01T00:27:27+08:00` |
| R27 | 3 | 构建异常已挂账 (24.8s) | 81 | `2027-01-01T00:39:21+08:00` |
