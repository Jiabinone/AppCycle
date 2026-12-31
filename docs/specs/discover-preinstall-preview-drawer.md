# Spec: 应用发现页安装前深度预览抽屉（Pre-Install Inspect Drawer）

## 1. 背景与痛点
在「应用发现 (`--nav discover`)」搜索 Cask 应用、CLI 工具或 GitHub 开源项目时，列表卡片当前仅展示名称、简短描述、版本号与「官网 / 安装」按钮。用户在点击「安装」之前无法确认：
- 对应的精确终端安装命令（如 `brew install --cask ghostty`、`brew install ripgrep`）或 `Brewfile` 声明行；
- Homebrew Cask/Formula 的详细依赖链、冲突包、许可证（License）、安装注意事项（Caveats）与仓库主页；
- 自定义源 / GitHub 项目的直链域名与安装方式安全提示。

这导致极客用户常常被迫切回终端先跑一遍 `brew info <pkg>` 再决定是否安装。

## 2. 目标与范围
在「应用发现 (`--nav discover`)」每条搜索结果卡片新增轻量 **预览 / Inspect** 切换按钮与内联展开抽屉，实现安装前透明决策闭环：
1. **核心预检引擎 (`crates/appcycle-core/src/discover/preview.rs`)**：
   - 基于 `DiscoverItem` 即时构建离线可用的基础安装计划（精确终端安装命令、标准 `Brewfile` 单行声明、来源域名摘要与离线/缺失 Homebrew 提示）；
   - 对 `DiscoverSource::Cask` / `DiscoverSource::Formula`（以及带 `cask:` 标识的 `Custom` 条目），当本机存在 Homebrew 且非离线模式时，复用 `crate::brew_manage::inspect_brew_package_info(&token, is_cask)` 异步补齐完整元数据（许可证、依赖列表、冲突项、Caveats 安装提示、安装路径/Tap 来源）；
   - 当本机未安装 Homebrew 或处于离线模式时，优雅降级展示本地构建的命令、Brewfile 声明与来源链接，不报错崩溃；
   - 提供 `format_discover_preview_markdown` 供一键复制完整预检摘要。
2. **内联展开预览抽屉 (`src/views/discover_page/preview_drawer.rs`)**：
   - 每条发现卡片操作区在「官网」与「安装」旁新增紧凑按钮「详情 / Inspect」（展开态高亮为「收起 / Hide」）；
   - 点击后在当前卡片下方展开统一质感的内联抽屉，同时仅保持 1 条展开以防列表冗长；
   - 抽屉内展示：
     - 终端安装命令代码块 + 「复制命令 / Copy Cmd」按钮；
     - `Brewfile` 声明行 + 「复制 Brewfile / Copy Brewfile」按钮；
     - Homebrew 实时详情（加载态提示、许可证、Tap 来源、依赖胶囊列表最多 12 枚 `+N`、Caveats 警示块）；
     - 「复制预检报告 / Copy Summary」按钮。

## 3. 核心数据结构与接口（`crates/appcycle-core/src/discover/preview.rs`）
在 `crates/appcycle-core/src/discover.rs` 仅新增 1 行 `pub mod preview;`（772 行 -> 773 行）。

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverInstallPreview {
    pub item_id: String,
    pub name: String,
    pub source_label: String,
    pub version: String,
    pub install_command: Option<String>,
    pub brewfile_line: Option<String>,
    pub homepage: Option<String>,
    pub download_host: Option<String>,
    pub license: Option<String>,
    pub tap: Option<String>,
    pub dependencies: Vec<String>,
    pub caveats: Option<String>,
    pub brew_metadata_loaded: bool,
    pub metadata_note: Option<String>,
}
```

### 核心函数
- `pub fn build_base_install_preview(item: &DiscoverItem, loc: Locale) -> DiscoverInstallPreview`
  - 纯函数，零 I/O：
    - `Cask`：若 token 合法生成 `brew install --cask <id>` 与 `cask "<id>"`；
    - `Formula`：若 token 合法（复用 `crate::discover::queue::is_valid_formula_token`）生成 `brew install <id>` 与 `brew "<id>"`；
    - `Custom`：若 `badge` 含 `cask: ` 且 token 合法，生成对应 Cask 命令与 Brewfile 行；否则展示下载链接宿主域名；
    - `GitHub`：展示仓库主页与 Release 资产下载域名（纯字符串提取 host，无外部 crate）。
- `pub fn fetch_discover_install_preview(item: &DiscoverItem, offline: bool, loc: Locale) -> DiscoverInstallPreview`
  - 先调用 `build_base_install_preview`，再在 `!offline` 且属于 Cask/Formula/Custom-Cask 且 token 合法时调用 `crate::brew_manage::inspect_brew_package_info(&token, is_cask)` 合并 `license`、`tap`、`dependencies`、`caveats`；若失败则在 `metadata_note` 填入友好降级提示而不丢弃基础预览。
- `pub fn format_discover_preview_markdown(preview: &DiscoverInstallPreview, loc: Locale) -> String`
  - 输出结构化 Markdown 预检摘要（包含安装命令、Brewfile 行、许可证、依赖与 Caveats）。

## 4. UI 接线与交互设计
- `src/views/discover_page.rs`（682 行 -> ~712 行）：
  - 顶部新增 `mod preview_drawer;`；
  - 在结果卡片操作按钮组增加 `self.render_discover_inspect_button(idx, &item, cx)`；
  - 将单条卡片包入垂直容器，在卡片主体下方挂载 `self.render_discover_preview_drawer(&item, cx)`（仅当该项为当前展开项时渲染）。
- `src/views/discover_page/preview_drawer.rs`（新建，严格 `<= 420` 行）：
  - 使用模块内 `OnceLock<Mutex<DiscoverPreviewUiState>>` 维护当前展开的 `key`、`loading_key` 与 `cache: HashMap<String, DiscoverInstallPreview>`；
  - 点击「详情 / Inspect」时若未缓存则立即展示基础离线预览并同步在后台线程拉取 Homebrew 实时元数据；
  - 所有操作按钮均使用 `flex_shrink_0` + `whitespace_nowrap`，完整支持中英文切换与深浅色主题。

## 5. 验收与红线
- `crates/appcycle-core/src/discover.rs`、`crates/appcycle-core/src/discover/preview.rs`、`src/views/discover_page.rs`、`src/views/discover_page/preview_drawer.rs` 全部 `<= 800` 行；
- 生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，零新增外部 crate；
- 单元测试覆盖：Cask / Formula / GitHub / Custom 4 种来源的 `build_base_install_preview` 命令与 Brewfile 生成、非法 token 拒绝注入、URL 域名提取、离线模式降级与 Markdown 报告渲染。
