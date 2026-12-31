# Spec: 应用深度透视——URL 协议与支持文档类型检视器（Info.plist Capabilities Lens）

## 1. 背景与痛点
macOS 开发者与重度用户在排查「为什么点击 `vscode://` / `obsidian://` / `cursor://` / `raycast://` 跳到了旧版应用」「某个 `.app` 到底声明接管了哪些文件扩展名」「这款应用是不是纯菜单栏常驻（`LSUIElement`）或最低要求哪个 macOS 版本（`LSMinimumSystemVersion`）」时，通常只能手动打开终端 `plutil` 或翻找 `Contents/Info.plist`。AppCycle 应用详情页已具备安全档案与包体积解剖，但尚未透视应用在 `Info.plist` 中声明的协议、文档类型与系统环境能力。

## 2. 目标与范围
在「应用管理 (`--nav apps`)」右侧详情面板新增按需展开的 **协议与文档能力 / URL Schemes & File Types** 透视卡：
1. **纯 Rust 零子进程 `Info.plist` 能力解析器**（复用既有 `plist` crate，零新增依赖、毫秒级离线读取）：
   - 提取 `CFBundleURLTypes` 下的全部去重 URL Schemes（如 `vscode://`、`cursor://`、`mailto://`）及对应 `CFBundleURLName` / `CFBundleTypeRole`；
   - 提取 `CFBundleDocumentTypes` 下的全部去重文件扩展名（`CFBundleTypeExtensions`）与 UTI 类型（`LSItemContentTypes`）及角色（`Editor` / `Viewer`）；
   - 提取核心运行环境元信息：`LSMinimumSystemVersion`（最低系统版本）、`LSApplicationCategoryType`（应用类别，映射可读标签）、`LSUIElement`（菜单栏/无 Dock 图标代理应用）、`LSBackgroundOnly`（纯后台应用）、`NSHighResolutionCapable`、`NSSupportsAutomaticGraphicsSwitching`。
2. **交互式能力透视卡**：
   - 默认折叠为紧凑标题栏，点击展开时按需异步解析并按 `app.path` 缓存（与 `bundle_anatomy` 一致，不拖慢列表切换首帧）；
   - 展示系统环境徽标条（最低 macOS 版本、代理应用/纯后台标记、类别）；
   - 展示 URL Schemes 胶囊列表：点击任意胶囊一键复制 `<scheme>://` 到剪贴板并弹 Toast；
   - 展示支持的文件扩展名与 UTI 列表（默认展示前 18 枚扩展名并支持「展开全部 / 收起」切换，避免 Photoshop/VS Code 等上百种扩展名撑爆详情页高度）；
   - 提供「复制能力报告 / Copy Report」按钮，一键输出结构化 Markdown。

## 3. 核心数据结构与接口（`crates/appcycle-core/src/scanner/capabilities.rs`）
在 `crates/appcycle-core/src/scanner.rs` 仅新增 1 行 `pub mod capabilities;`（545 行 -> 546 行）。

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlSchemeEntry {
    pub scheme: String,
    pub name: Option<String>,
    pub role: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentTypeSummary {
    pub extensions: Vec<String>,     // 统一小写、去前导点、去重并排序
    pub content_types: Vec<String>,  // UTI 去重并排序
    pub editor_count: usize,
    pub viewer_count: usize,
    pub total_declarations: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppCapabilitiesReport {
    pub app_name: String,
    pub bundle_id: String,
    pub min_macos_version: Option<String>,
    pub category_raw: Option<String>,
    pub is_agent_ui_element: bool,
    pub is_background_only: bool,
    pub url_schemes: Vec<UrlSchemeEntry>,
    pub documents: DocumentTypeSummary,
}
```

### 核心函数
- `pub fn parse_info_plist_capabilities(dict: &plist::Dictionary, app_name: &str, bundle_id: &str) -> AppCapabilitiesReport`
  - 兼容 `LSUIElement` / `LSBackgroundOnly` 在 macOS `Info.plist` 中既可能是布尔值 `true` 也可能是字符串 `"1"` / `"YES"` / `"true"` 或整数 `1` 的历史差异；
  - 对 `CFBundleURLSchemes` 去空白、转小写、去重保序（忽略非法空串或控制字符）；
  - 对 `CFBundleTypeExtensions` 去除前导 `.`、转小写、过滤通配符 `*` 后去重排序；
  - 对 `LSApplicationCategoryType` 提供辅助函数 `pretty_app_category(raw: &str, loc: Locale) -> String`（如 `public.app-category.developer-tools` -> `开发工具 / Developer Tools`）。
- `pub fn inspect_app_capabilities(app_path: &Path, app_name: &str, bundle_id: &str) -> Result<AppCapabilitiesReport, String>`
  - 读取 `<app_path>/Contents/Info.plist`（限制单文件读取上限 8 MiB 防异常畸形大文件），调用 `plist::Value::from_reader` + `parse_info_plist_capabilities`。
- `pub fn format_app_capabilities_markdown(report: &AppCapabilitiesReport, loc: Locale) -> String`
  - 输出包含环境属性、URL Schemes 与支持扩展名/UTI 的清晰 Markdown 报告。

## 4. UI 接线与交互设计
- `src/views/app_detail_extra.rs`（674 行 -> ~678 行）：
  - 顶部新增 `mod capabilities;`；
  - 在 `render_bundle_anatomy_card` 之后紧接 `.child(self.render_app_capabilities_card(app, cx))`。
- `src/views/app_detail_extra/capabilities.rs`（新建，严格 `<= 520` 行）：
  - 使用模块内 `OnceLock<Mutex<CapabilitiesUiState>>` 维护 `expanded_app_path`、`cache: HashMap<String, Result<AppCapabilitiesReport, String>>`、`loading_path` 及 `show_all_extensions: bool`；
  - 默认折叠显示紧凑入口卡片（标题「协议与文档能力 / URL Schemes & File Types」+ 若已缓存则展示 `N 协议 · M 扩展名` 摘要徽标 + 展开/收起指示箭头）；
  - 展开后：
    1. 顶部元信息条：最低 macOS 版本、菜单栏代理/后台标记、应用分类徽标 + 「复制报告 / Copy Report」按钮；
    2. URL Schemes 区域：可点击胶囊（显示 `scheme://`，点击复制到剪贴板并弹 Toast），无声明时显示克制空态提示；
    3. 文档类型区域：显示前 18 个 `.ext` 胶囊（按字母排序）与 `Editor / Viewer` 统计，超过 18 个时提供「展开全部 (+N) / Show All (+N)」按钮；下方紧凑列出前 8 个主要 UTI（含剩余计数）。
  - 全量双语对齐，深浅色主题严格使用 `Palette` 语义色。

## 5. 验收与红线
- 所有新增与改动文件严格 `<= 800` 行；
- 生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，零新增外部 crate；
- 单元测试覆盖：布尔/字符串/整数形态的 `LSUIElement` 解析、多组 `CFBundleURLTypes` 去重、`CFBundleDocumentTypes` 扩展名归一化与 `*` 过滤、UTI 去重、大文件保护与缺 `Info.plist` 错误处理、Markdown 报告格式。
