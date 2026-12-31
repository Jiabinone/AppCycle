# AppCycle 自动进化账本 (Evolution Ledger)

<!-- LEDGER_STATE_START
{
  "branch": "auto-evolve/20261231",
  "base_branch": "dev",
  "started_at": "2026-12-31T20:18:17+08:00",
  "last_completed_round": 1,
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
    }
  ],
  "blacklist": [],
  "ui_qa_deferred": [],
  "closing_cleanup_queue": [
    "[history-audit-export-01] appcycle-core 全量单测中有 1 条既有用例 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 在隔离 worktree（路径不含 \"AppCycle\"）下断言 cwd.contains(\"AppCycle\") 失败，需合入主仓后在主仓跑全量检查复核。",
    "[history-audit-export-01] 合入主仓后需执行 Zero-Hijack 视觉验收（--nav history，中英文深浅色模式），核验第 4 张统计卡副文案、头部 3 枚操作按钮及单条「复制」按钮无截断或布局溢出。",
    "[history-audit-export-01] 同一秒内连续点击「导出 JSON」会原子覆写同一秒命名文件 AppCycle-History-<YYYYMMDD-HHMMSS>.json，后续如需要可按需追加序号后缀防覆盖。",
    "[slimmer-dryrun-pure-macho-01] 在 worktree 目录运行全量 cargo test --locked -p appcycle-core 时，240 项中 239 项通过，仅既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因工作树路径不含 \"AppCycle\" 而失败（与本票无关）。",
    "[slimmer-dryrun-pure-macho-01] 当预估返回 blocked_reason（MAS/沙盒）或 binary_count == 0 时，当前仅原地更新确认弹窗 detail 文案；后续如需进一步提升体验，可考虑在 NativeConfirmModal 中联动置灰或隐藏确认按钮。",
    "[slimmer-dryrun-pure-macho-01] 按隔离分支契约，未在本分支执行 scripts/bundle.sh 或 peekaboo --nav apps 视觉验收，合入主仓后由主控统一执行。",
    "[system-doctor-cli-01] crates/appcycle-core/src/doctor.rs 当前为 797 行（<= 800 红线），后续若继续扩展诊断规则或单测，建议将 Markdown 渲染或单元测试拆分为独立子模块。",
    "[system-doctor-cli-01] 规格中建议命令示例曾写为 `appcycle runtime --orphans`，实际 CLI 子命令为 `appcycle ps --orphans`，已对齐真实可用命令。",
    "[system-doctor-cli-01] 未在本隔离分支内运行全量 `scripts/check.sh`、`bundle.sh` 与 `peekaboo` 视觉验收（按契约合入主仓后由主控统一执行）。",
    "[default-apps-batch-export-01] export_default_apps_json 使用 YYYYMMDD-HHMMSS 时间戳命名，若同一秒内连续多次导出会原子覆写同秒文件（后续可按需增加同秒冲突序号）。",
    "[default-apps-batch-export-01] crates/appcycle-core 全量单测中既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 AppCycle 而失败（与本票无关）；合入主仓后需由主控运行完整 ./scripts/check.sh 与 Zero-Hijack --nav settings 视觉验收。"
  ],
  "rounds": [
    {
      "round": 1,
      "kind": "round",
      "count": 3,
      "visual_qa": "累计满 3 票 UI 改动后自动触发批量快检",
      "delivered_total": 3,
      "at": "2026-12-31T20:33:37+08:00"
    }
  ],
  "cleanup_batches_done": 0,
  "ui_since_last_qa": 3,
  "pending_round_items": [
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
    }
  ],
  "recent_ui_tickets": [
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
    }
  ]
}
LEDGER_STATE_END -->

## 当前状态
- **演化分支**：`auto-evolve/20261231`
- **基准分支**：`dev`
- **启动时间**：`2026-12-31T20:18:17+08:00`
- **最近完成轮次**：`1`
- **已交付项数**：`4`
- **已剥离黑名单项数**：`0`
- **延迟视觉验收队列数**：`0`
- **待收官清零挂账数**：`11`

## 已交付的功能
| # | ID | 标题 | Commit | 门禁 | 耗时 | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `history-audit-export-01` | 操作历史累计释放统计与 Markdown/JSON 审计导出 | `7236c9cf` | guards+check.sh | 232.6s | 完成票据 history-audit-export-01：加固 history.rs 原子防软链写入（0o600），新增 delta 解析、HistorySummary 历史累计释放统计、双语 Markdown/JSON 审计格式化及安全导出至 ~/Downloads；升级 history_page.rs 展示累计已释放统计与会话副文案、头部复制 Markdown/导出 JSON 按钮及单条摘要复 |
| 2 | `slimmer-dryrun-pure-macho-01` | Universal 二进制纯 Rust Mach-O Fat 解析与瘦身前空间预估 | `6c031411` | guards+check.sh | 267.4s | 完成 slimmer-dryrun-pure-macho-01：在 crates/appcycle-core/src/slimmer.rs 中实现纯 Rust Mach-O Fat32/Fat64 头解析（parse_fat_macho_reclaim_bytes、inspect_universal_macho_slice_bytes）并替换 /usr/bin/lipo -info 子进程探测，新 |
| 3 | `system-doctor-cli-01` | 全机健康体检引擎与 `appcycle doctor` CLI | `a8c5b5e8` | guards+check.sh | 694.9s | 已完成单票 `system-doctor-cli-01`：在 `crates/appcycle-core/src/doctor.rs` 实现确定性全机健康评分与诊断引擎（`evaluate_doctor_report`、`run_system_doctor`、`render_doctor_markdown`），并在 `src/cli_doctor.rs`、`src/cli.rs` 与 `src/i |
| 4 | `default-apps-batch-export-01` | 默认应用开发者类型扩展、一键批量设编辑器与方案导出 | `31931e43` | guards+check.sh | 242.0s | 完成单票 default-apps-batch-export-01：在 crates/appcycle-core/src/default_apps.rs 新增 yaml/xml/csv/shell/html/svg 6 个开发者与媒体 UTI 槽位及双语标签，实现 is_code_text_slot、common_code_editor_candidates、BatchDefaultResult/ |

## CLOSING_CLEANUP_QUEUE（待整理波/收官清零挂账）
1. [history-audit-export-01] appcycle-core 全量单测中有 1 条既有用例 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 在隔离 worktree（路径不含 "AppCycle"）下断言 cwd.contains("AppCycle") 失败，需合入主仓后在主仓跑全量检查复核。
2. [history-audit-export-01] 合入主仓后需执行 Zero-Hijack 视觉验收（--nav history，中英文深浅色模式），核验第 4 张统计卡副文案、头部 3 枚操作按钮及单条「复制」按钮无截断或布局溢出。
3. [history-audit-export-01] 同一秒内连续点击「导出 JSON」会原子覆写同一秒命名文件 AppCycle-History-<YYYYMMDD-HHMMSS>.json，后续如需要可按需追加序号后缀防覆盖。
4. [slimmer-dryrun-pure-macho-01] 在 worktree 目录运行全量 cargo test --locked -p appcycle-core 时，240 项中 239 项通过，仅既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因工作树路径不含 "AppCycle" 而失败（与本票无关）。
5. [slimmer-dryrun-pure-macho-01] 当预估返回 blocked_reason（MAS/沙盒）或 binary_count == 0 时，当前仅原地更新确认弹窗 detail 文案；后续如需进一步提升体验，可考虑在 NativeConfirmModal 中联动置灰或隐藏确认按钮。
6. [slimmer-dryrun-pure-macho-01] 按隔离分支契约，未在本分支执行 scripts/bundle.sh 或 peekaboo --nav apps 视觉验收，合入主仓后由主控统一执行。
7. [system-doctor-cli-01] crates/appcycle-core/src/doctor.rs 当前为 797 行（<= 800 红线），后续若继续扩展诊断规则或单测，建议将 Markdown 渲染或单元测试拆分为独立子模块。
8. [system-doctor-cli-01] 规格中建议命令示例曾写为 `appcycle runtime --orphans`，实际 CLI 子命令为 `appcycle ps --orphans`，已对齐真实可用命令。
9. [system-doctor-cli-01] 未在本隔离分支内运行全量 `scripts/check.sh`、`bundle.sh` 与 `peekaboo` 视觉验收（按契约合入主仓后由主控统一执行）。
10. [default-apps-batch-export-01] export_default_apps_json 使用 YYYYMMDD-HHMMSS 时间戳命名，若同一秒内连续多次导出会原子覆写同秒文件（后续可按需增加同秒冲突序号）。
11. [default-apps-batch-export-01] crates/appcycle-core 全量单测中既有测试 tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof 因隔离 worktree 目录名不含 AppCycle 而失败（与本票无关）；合入主仓后需由主控运行完整 ./scripts/check.sh 与 Zero-Hijack --nav settings 视觉验收。

## 已剥离黑名单
（暂无）

## UI_QA_DEFERRED 延迟视觉验收队列
（暂无）

## 轮次验收与视觉评分日志
| 轮次 | 交付数 | 视觉快检 | 累计交付 | 时间 |
| --- | --- | --- | --- | --- |
| R1 | 3 | 累计满 3 票 UI 改动后自动触发批量快检 | 3 | `2026-12-31T20:33:37+08:00` |
