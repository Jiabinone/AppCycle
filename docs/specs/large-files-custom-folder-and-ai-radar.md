# 大文件雷达升级：自定义目录扫描、AI 模型权重识别、陈旧文件筛选与 Markdown 清单导出

## 1. 背景与痛点
当前大文件雷达（`Cleanup -> 大文件雷达`）存在 4 个高频使用短板：
1. **扫描目录硬编码**：仅固定扫描 `~/Downloads`、`~/Desktop`、`~/Documents`、`~/Movies`、`~/Pictures`、`~/Music` 6 个目录，无法扫描外置盘（`/Volumes/...`）、自定义工作目录或本地大模型存放目录（如 `~/Models`、`~/.ollama/models`）。
2. **本地 AI 模型权重无法独立归类**：macOS 开发者与 AI 用户磁盘中动辄数 GB–数十 GB 的 `.gguf`、`.safetensors`、`.onnx`、`.ckpt`、`.pt`、`.pth`、`.mlmodel`、`.mlx`、`.ggml` 文件目前全部落入「其他 / Other」，无法快速识别与按类型筛选。
3. **缺少陈旧大文件一键筛选**：虽然行内已对 ≥ 180 天的文件展示黄色年限徽章，但用户无法一键过滤出「仅看沉睡 ≥ 180 天」的大文件进行批量清理。
4. **缺少大文件清单导出**：相邻的「空间透视」已支持复制/导出 Markdown，但大文件雷达无法导出当前扫描与筛选结果用于磁盘治理复盘或归档。

## 2. 目标与范围
### 2.1 核心领域层（`crates/appcycle-core/src/large_files.rs` 与子模块 `large_files/report.rs`）
- **新增 `LargeFileKind::AiModel` 分类**：
  - 中文标签 `模型权重`，英文标签 `AI Model`。
  - 在 `LargeFileKind::classify_extension` 中识别 `.gguf`、`.safetensors`、`.onnx`、`.ckpt`、`.pt`、`.pth`、`.mlmodel`、`.mlx`、`.ggml`。
- **自定义目录扫描与安全删除**：
  - 新增 `scan_large_files_in_custom_dir(dir: &Path, min_mb: u64, limit: usize) -> Result<LargeFilesReport, String>`：
    - 拒绝不存在、非目录、符号链接或命中 `is_space_protected_path` 的受保护目录，返回中英文错误提示；
    - 扫描指定自定义根目录时允许用户显式选择的根目录本身为隐藏目录（如 `~/.ollama`），但子层仍沿用受保护路径、opaque bundle 与符号链接保护。
  - 删除接口保持既有 `remove_large_files(paths, allowed_roots, use_trash)` 安全护栏（符号链接拒绝、受保护路径拒绝、opaque bundle 拒绝、dev/ino TOCTOU 校验、必须在 `allowed_roots` 范围内），UI 在自定义目录模式下传入该自定义目录作为 `allowed_roots`。
- **Markdown 报告格式化与原子导出**（放于独立子模块 `crates/appcycle-core/src/large_files/report.rs`，通过 `large_files.rs` 声明 `pub mod report;` 暴露，不修改 `lib.rs`）：
  - `format_large_files_markdown(report: &LargeFilesReport, visible_items: &[LargeFileItem], loc: Locale) -> String`：输出扫描范围、最小阈值、当前命中文件数与总占用、以及 Top 100 表格（排名、文件名、分类、最后修改年限、物理大小、路径，对 `|` 做安全转义）。
  - `export_large_files_markdown_to_dir` / `export_large_files_markdown_to_downloads`：使用 `write_file_atomic_nofollow` 原子写入 `~/Downloads/AppCycle-LargeFiles-<YYYYMMDD-HHMMSS>.md`（`0o600` 权限、拒绝符号链接目录或目标文件）。

### 2.2 桌面端 UI 与 i18n（`src/views/roadmap_state.rs`、`src/views/large_files_view.rs`、`src/views/large_files_view/actions.rs`、`src/i18n/large_files.rs`）
- 在 `LargeFilesUiState` 新增：
  - `pub(crate) custom_root: Option<String>`
  - `pub(crate) stale_only: bool`
- 在大文件雷达顶部控制卡与筛选栏新增：
  - **「选择目录 / Choose Folder」** 按钮：调用 `appcycle_core::project_purge::pick_directory_path` 打开 macOS 原生文件夹选择器，选中后设为 `custom_root` 并立即触发扫描；
  - 当 `custom_root.is_some()` 时展示当前自定义目录徽章与 **「恢复默认目录 / Default Folders」** 按钮；
  - **「复制 Markdown / Copy MD」** 与 **「导出 Markdown / Export MD」** 按钮（动作与导出逻辑抽离到 `src/views/large_files_view/actions.rs`，保证所有文件 ≤ 800 行）；
  - 筛选栏新增 **「仅看陈旧 (180天+) / Stale (180d+)」** 胶囊与 `AiModel` 独立色标徽章；
  - 选中删除（`execute_large_files_remove`）在自定义目录模式下传入 `[expand_home(custom_root)]` 作为 `allowed_roots`，同时遵守 `stale_only` 过滤条件，确保所见即所删。
- 中英双语文案完整落在 `src/i18n/large_files.rs`，禁止硬编码或渲染开发者备注。

## 3. 非目标与安全红线
- 不修改 `crates/appcycle-core/src/lib.rs`、`src/app_view.rs`、`src/views/mod.rs`、`Cargo.toml`。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 任何单文件不得超过 800 行。

## 4. 验收标准
1. 单元测试覆盖：`AiModel` 扩展名识别、自定义目录扫描成功与受保护/符号链接目录拒绝、自定义目录下安全删除与越界路径拒绝、Markdown 报告中英文渲染与符号链接防劫持落盘。
2. `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
3. `--nav cleanup` 下切换至「大文件雷达」中英文深浅色模式布局整齐无溢出，新按钮均可正常交互。
