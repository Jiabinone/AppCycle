# Spec: 安全审计中心内联取证抽屉与重复应用副本安全一键去重

## 1. 背景与痛点
`Settings → 安全审计`（`src/views/security_audit_view.rs`）已完成全机签名、公证、沙盒、敏感 Entitlements 扫描与重复 `.app` 副本检测，但在实际排查与治理时存在两个明显断层：
1. **取证效率低**：风险列表行仅显示紧凑元信息与标签，用户无法原地展开查看完整的签名证书主体（Authority）、Team ID、Hardened Runtime / Sandbox / 公证状态明细以及每条敏感 Entitlement 的通俗安全含义，也无法一键复制单应用安全取证摘要用于工单/排障；
2. **重复副本治理断层**：重复副本分组虽然精准检测出同 `bundle_id` 的多份 `.app` 并估算出可回收空间，但行尾仅提供“在 Finder 中显示”与“查看应用”，缺少“智能推荐保留主副本 + 冗余旧副本一键安全移入废纸篓”的闭环。

> 说明：本规格聚焦交互式单应用原地取证与重复副本去重治理，不涉及全量合规报告导出，且严格遵循仓库红线（零 `xattr`、零 `.unwrap()`）。

## 2. 产品目标与核心能力
### 2.1 Core 领域层（`crates/appcycle-core/src/security_audit/triage.rs`）
在 `crates/appcycle-core/src/security_audit.rs` 顶部新增 `pub mod triage;`（不触碰 `lib.rs`）：
- **重复副本主副本智能推荐**：
  - `pick_recommended_keep_app_id(group: &DuplicateAppGroup) -> Option<usize>`：按以下确定性优先级选择推荐保留的主副本：
    1. 版本号更高者优先（纯 Rust 分段数字/词法版本号比较）；
    2. 位于 `/Applications/` 系统应用目录优先于 `~/Applications/` 或临时目录；
    3. 同等条件下按 `app_id` 稳定打破平局。
- **重复副本安全移入废纸篓**：
  - `DuplicatePruneResult` 结构体（`removed_name`, `removed_path`, `reclaimed_bytes`, `used_trash`）；
  - `prune_duplicate_app_copy(copy: &DuplicateAppCopy, use_trash: bool) -> Result<DuplicatePruneResult, String>`：
    - 强制安全护栏：路径必须以 `.app` 结尾、存在（非悬空）、不得命中 `crate::trash::is_protected_path`、不得位于 `/System/` 或 `/usr/`；
    - 仅移除选中的 `.app` 本体（**绝不删除**共享的 `~/Library` 用户数据，避免破坏保留的主副本配置！）；
    - 调用 `crate::trash::remove_item(&copy.path, use_trash)` 并返回释放字节数。
- **单应用取证解读与摘要生成**：
  - `describe_entitlement_risk(entitlement: &str, loc: Locale) -> &'static str`：为常见敏感 Entitlement（如 `get-task-allow`、`disable-library-validation`、`allow-unsigned-executable-memory`、`allow-dyld-environment-variables`、摄像头/麦克风/定位/通讯录/全盘/系统扩展等）提供面向最终用户的简明中英文风险说明；
  - `format_single_app_audit_summary(item: &SecurityAuditItem, loc: Locale) -> String`：格式化单应用纯文本/Markdown 取证摘要供一键复制。

### 2.2 Desktop UI 层（`src/views/security_audit_view.rs` + `src/views/security_audit_view/triage_ui.rs`）
- **应用行内安全取证抽屉**：
  - 每条审计结果行尾增加「详情 / Inspect」切换按钮（展开后高亮），支持原地展开/收起紧凑详情抽屉（模块内 `thread_local!` 状态，单次展开一条避免列表过长）；
  - 抽屉内分栏展示：安装路径（支持点击「在 Finder 中显示」）、签名证书与 Team ID、公证/Hardened Runtime/Sandbox/System Extension 状态胶囊、以及每条敏感 Entitlement 的双语风险解读；
  - 抽屉右上角提供「复制取证摘要 / Copy Summary」按钮，点击写入剪贴板并弹 Toast。
- **重复副本智能去重治理**：
  - 在「重复副本 / Duplicates」视图中，每个分组自动为推荐主副本标出绿色「推荐保留 / Keep」徽标；
  - 非主副本行尾增加「移入废纸篓 / Move to Trash」按钮，采用**行内两步确认**（点击一次变为「确认移除 / Confirm」+「取消 / Cancel」，防误触）；
  - 确认移除后在后台线程调用 `prune_duplicate_app_copy`，成功后：
    - 从 `self.apps` 与当前 `roadmap.security_audit.report` 中同步剔除已删副本并重算重复分组；
    - 累加 `self.reclaimed_total_bytes`、刷新 `self.volume_space`、写入 `HistoryKind::Uninstall` 记录并弹 Toast 提示（明确告知已保留主副本与用户数据）。

## 3. 技术与安全红线
- 严禁触碰 `xattr`（包括注释外任何标识符）；严禁 `.unwrap()` / `.expect()` / `panic!()`；
- `src/views/security_audit_view.rs`（当前 672 行）仅做最小接线，所有新增抽屉渲染、确认状态与副本治理动作全部下沉至 `src/views/security_audit_view/triage_ui.rs`，确保每个文件严格 `<= 800` 行；
- 重复副本去重**仅移除冗余 `.app` 本体**，严禁误删共享残留目录；
- 全量中英文双语对齐（`pick_for`），零开发者内部备注。

## 4. 验收标准
- Core 单测覆盖：版本号比较与 `/Applications` 优先的主副本推荐、受保护路径/非 `.app` 路径安全拦截、临时目录 `.app` 安全移除、Entitlement 风险解读与单应用取证摘要格式化；
- UI 逻辑单测覆盖：抽屉展开切换与重复副本行内确认状态机；
- 通过 `./scripts/verify_guards.sh`、`cargo clippy` 与相关单元测试。
