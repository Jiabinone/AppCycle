use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppSource {
    Homebrew,
    AppStore,
    Manual,
    System,
}

impl AppSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Homebrew => "Homebrew",
            Self::AppStore => "App Store",
            Self::Manual => "手动安装",
            Self::System => "系统内置",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arch {
    Arm64,
    Universal,
    Intel,
    Unknown,
}

impl Arch {
    pub fn label(self) -> &'static str {
        match self {
            Self::Arm64 => "Apple Silicon",
            Self::Universal => "Universal",
            Self::Intel => "Intel (Rosetta)",
            Self::Unknown => "未知架构",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Arm64 => "ARM64",
            Self::Universal => "Universal",
            Self::Intel => "Intel",
            Self::Unknown => "未知",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResidualFile {
    pub id: usize,
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
    pub is_cache: bool,
    pub selected: bool,
    #[serde(default)]
    pub shared_with: Vec<String>,
}

impl ResidualFile {
    pub fn size_mb(&self) -> u64 {
        self.size_bytes / (1024 * 1024)
    }

    /// 残留文件风险分级（参考 Uninstally / AppCleaner 安全评分机制）。
    pub fn safety_label(&self) -> &'static str {
        if !self.shared_with.is_empty() {
            "共享数据 · 谨慎"
        } else if self.path.starts_with("/Library/") {
            "系统级 · 谨慎"
        } else if self.is_cache {
            "安全清理"
        } else if self.category == "Preferences" || self.category == "LaunchAgents" {
            "配置项"
        } else {
            "用户数据 · 谨慎"
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: usize,
    pub name: String,
    pub icon_text: String,
    pub icon_color: u32,
    pub icon_png_path: Option<PathBuf>,
    pub bundle_id: String,
    pub version: String,
    #[serde(default)]
    pub build_version: Option<String>,
    pub new_version: Option<String>,
    #[serde(default)]
    pub sparkle_feed: Option<String>,
    pub source: AppSource,
    pub arch: Arch,
    pub signed_by: String,
    pub path: String,
    pub binary_size_bytes: u64,
    pub last_opened_days: u32,
    pub last_opened_label: String,
    pub running: bool,
    pub protected: bool,
    #[serde(default)]
    pub web_app_url: Option<String>,
    pub residuals: Vec<ResidualFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebAppKind {
    Safari,
    Chrome,
    Edge,
    Brave,
    Vivaldi,
    Arc,
    Opera,
    Doubao,
    Chromium,
}

impl WebAppKind {
    pub fn source_label(self) -> &'static str {
        match self {
            Self::Safari => "Safari 网页应用",
            Self::Chrome => "Chrome 网页应用",
            Self::Edge => "Edge 网页应用",
            Self::Brave => "Brave 网页应用",
            Self::Vivaldi => "Vivaldi 网页应用",
            Self::Arc => "Arc 网页应用",
            Self::Opera => "Opera 网页应用",
            Self::Doubao => "豆包网页应用",
            Self::Chromium => "Chromium 网页应用",
        }
    }

    pub fn arch_label(self) -> &'static str {
        match self {
            Self::Safari => "WebKit 网页应用容器",
            Self::Chrome => "Chrome 网页应用容器",
            Self::Edge => "Edge 网页应用容器",
            Self::Brave => "Brave 网页应用容器",
            Self::Vivaldi => "Vivaldi 网页应用容器",
            Self::Arc => "Arc 网页应用容器",
            Self::Opera => "Opera 网页应用容器",
            Self::Doubao => "豆包网页应用容器",
            Self::Chromium => "Chromium 网页应用容器",
        }
    }

    pub fn suite_key(self) -> &'static str {
        match self {
            Self::Safari => "safari-webapp",
            Self::Chrome => "chrome-webapp",
            Self::Edge => "edge-webapp",
            Self::Brave => "brave-webapp",
            Self::Vivaldi => "vivaldi-webapp",
            Self::Arc => "arc-webapp",
            Self::Opera => "opera-webapp",
            Self::Doubao => "doubao-webapp",
            Self::Chromium => "chromium-webapp",
        }
    }
}

impl AppEntry {
    /// 识别 Safari（Sonoma+）与 Chrome/Edge/Brave/Vivaldi/Arc/Opera/豆包/Chromium 系列 PWA 网页应用。
    pub fn web_app_kind(&self) -> Option<WebAppKind> {
        let bid = self.bundle_id.to_lowercase();
        let path_low = self.path.to_lowercase();

        if bid.starts_with("com.apple.safari.webapp.") {
            return Some(WebAppKind::Safari);
        }
        if bid.starts_with("com.google.chrome.app.")
            || bid.starts_with("com.google.chrome.canary.app.")
            || bid.starts_with("com.google.chrome.beta.app.")
            || bid.starts_with("com.google.chrome.dev.app.")
            || path_low.contains("/chrome apps.localized/")
            || path_low.contains("/chrome canary apps.localized/")
            || path_low.contains("/chrome beta apps.localized/")
        {
            return Some(WebAppKind::Chrome);
        }
        if bid.starts_with("com.microsoft.edgemac.app.")
            || bid.starts_with("com.microsoft.edgemac.beta.app.")
            || bid.starts_with("com.microsoft.edgemac.dev.app.")
            || bid.starts_with("com.microsoft.edgemac.canary.app.")
            || path_low.contains("/edge apps.localized/")
        {
            return Some(WebAppKind::Edge);
        }
        if bid.starts_with("com.brave.browser.app.")
            || bid.starts_with("com.brave.browser.beta.app.")
            || bid.starts_with("com.brave.browser.nightly.app.")
            || path_low.contains("/brave browser apps.localized/")
        {
            return Some(WebAppKind::Brave);
        }
        if bid.starts_with("com.vivaldi.vivaldi.app.")
            || path_low.contains("/vivaldi apps.localized/")
        {
            return Some(WebAppKind::Vivaldi);
        }
        if bid.starts_with("company.thebrowser.browser.app.")
            || path_low.contains("/arc apps.localized/")
        {
            return Some(WebAppKind::Arc);
        }
        if bid.starts_with("com.operasoftware.opera.app.")
            || path_low.contains("/opera apps.localized/")
        {
            return Some(WebAppKind::Opera);
        }
        if (bid.contains("doubao") && bid.contains(".app."))
            || path_low.contains("/doubao apps.localized/")
        {
            return Some(WebAppKind::Doubao);
        }
        if bid.starts_with("org.chromium.chromium.app.")
            || self.web_app_url.is_some()
            || (path_low.contains(" apps.localized/") && bid.contains(".app."))
        {
            return Some(WebAppKind::Chromium);
        }
        None
    }

    /// 是否为任意浏览器生成的网页应用（Safari / Chrome / Edge / Brave / Chromium 系列）。
    pub fn is_web_app(&self) -> bool {
        self.web_app_kind().is_some()
    }

    /// 是否为 macOS Sonoma+ Safari「添加到程序坞」生成的网页应用。
    pub fn is_safari_web_app(&self) -> bool {
        self.web_app_kind() == Some(WebAppKind::Safari)
    }

    pub fn source_label(&self) -> &'static str {
        if let Some(kind) = self.web_app_kind() {
            kind.source_label()
        } else {
            self.source.label()
        }
    }

    pub fn arch_short_label(&self) -> &'static str {
        if self.is_web_app() {
            "Web 容器"
        } else {
            self.arch.short()
        }
    }

    pub fn arch_label(&self) -> &'static str {
        if let Some(kind) = self.web_app_kind() {
            kind.arch_label()
        } else {
            self.arch.label()
        }
    }
    pub fn data_size_bytes(&self) -> u64 {
        self.residuals.iter().map(|r| r.size_bytes).sum()
    }

    pub fn cache_size_bytes(&self) -> u64 {
        self.residuals
            .iter()
            .filter(|r| r.is_cache)
            .map(|r| r.size_bytes)
            .sum()
    }

    pub fn total_size_bytes(&self) -> u64 {
        self.binary_size_bytes + self.data_size_bytes()
    }

    pub fn selected_residual_bytes(&self) -> u64 {
        self.residuals
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.size_bytes)
            .sum()
    }

    /// 提取用于「按套件/开发商分组」的稳定键。
    /// 去掉常见反向域名顶级前缀后取厂商段，如 `com.1password.safari` -> `1password`。
    /// Safari / Chrome / Edge 等浏览器网页应用按浏览器独立归组，避免混入主软件套件。
    pub fn suite_key(&self) -> String {
        if let Some(kind) = self.web_app_kind() {
            return kind.suite_key().to_string();
        }
        let parts: Vec<&str> = self
            .bundle_id
            .split('.')
            .filter(|p| !p.is_empty())
            .collect();
        let tlds = [
            "com", "org", "net", "io", "dev", "co", "app", "cn", "me", "ai", "tv", "cc", "uk",
            "de", "jp", "edu", "gov",
        ];
        if parts.len() >= 2 && tlds.contains(&parts[0].to_lowercase().as_str()) {
            return parts[1].to_lowercase();
        }
        if let Some(first) = parts.first() {
            return first.to_lowercase();
        }
        self.name.to_lowercase()
    }

    /// 自动识别同系列中的伴生组件角色（如 Safari 扩展、辅助进程、更新器等）。
    pub fn companion_role(&self) -> Option<&'static str> {
        let lower = self.name.to_lowercase();
        if lower.contains("for safari") || lower.contains("safari extension") {
            Some("Safari 扩展")
        } else if lower.contains("for chrome") {
            Some("Chrome 扩展")
        } else if lower.contains("autoupdate") || lower.contains("updater") {
            Some("更新器")
        } else if lower.contains("uninstaller") {
            Some("卸载器")
        } else if lower.contains("helper") || lower.contains("daemon") || lower.contains("agent") {
            Some("辅助组件")
        } else if lower.contains("toolbox") {
            Some("工具箱")
        } else {
            None
        }
    }
}

/// 跨应用标记共享残留目录：被 ≥ 2 款已安装应用命中的路径，记录共同使用方并默认取消勾选以防误删。
pub fn mark_shared_residuals(apps: &mut [AppEntry]) {
    let mut path_owners: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    for app in apps.iter() {
        let mut seen_in_app = HashSet::new();
        for r in &app.residuals {
            if seen_in_app.insert(r.path.as_str()) {
                path_owners
                    .entry(r.path.clone())
                    .or_default()
                    .push((app.id, app.name.clone()));
            }
        }
    }

    for app in apps.iter_mut() {
        for r in &mut app.residuals {
            if let Some(owners) = path_owners.get(&r.path)
                && owners.len() >= 2
            {
                let mut others: Vec<String> = owners
                    .iter()
                    .filter(|(id, _)| *id != app.id)
                    .map(|(_, name)| name.clone())
                    .collect();
                others.sort();
                others.dedup();
                if !others.is_empty() {
                    r.shared_with = others;
                    r.selected = false;
                } else {
                    r.shared_with.clear();
                }
            } else {
                r.shared_with.clear();
            }
        }
    }
}

/// 计算一组应用（整机或单个套件）的去重后真实磁盘占用：
/// 应用本体体积累加 + 关联数据路径去重累加。
pub fn deduped_total_bytes(apps: &[&AppEntry]) -> u64 {
    let bin: u64 = apps.iter().map(|a| a.binary_size_bytes).sum();
    let mut seen_paths = HashSet::new();
    let mut data = 0u64;
    for app in apps {
        for r in &app.residuals {
            if seen_paths.insert(r.path.as_str()) {
                data += r.size_bytes;
            }
        }
    }
    bin + data
}

/// 为应用套件生成友好显示名称（如 `1password` -> `1Password`、`microsoft` -> `Microsoft`）。
pub fn suite_display_name(apps: &[&AppEntry], key: &str) -> String {
    let known = match key {
        "1password" => Some("1Password"),
        "microsoft" => Some("Microsoft"),
        "jetbrains" => Some("JetBrains"),
        "adobe" => Some("Adobe"),
        "google" => Some("Google"),
        "apple" => Some("Apple"),
        "safari-webapp" => Some("Safari 网页应用"),
        "chrome-webapp" => Some("Chrome 网页应用"),
        "edge-webapp" => Some("Edge 网页应用"),
        "brave-webapp" => Some("Brave 网页应用"),
        "vivaldi-webapp" => Some("Vivaldi 网页应用"),
        "arc-webapp" => Some("Arc 网页应用"),
        "opera-webapp" => Some("Opera 网页应用"),
        "doubao-webapp" => Some("豆包网页应用"),
        "chromium-webapp" => Some("Chromium 网页应用"),
        "netease" => Some("网易 NetEase"),
        "tencent" => Some("腾讯 Tencent"),
        "bytedance" => Some("字节跳动"),
        "alibaba" | "alipay" => Some("阿里巴巴"),
        "github" => Some("GitHub"),
        "openai" => Some("OpenAI"),
        "anthropic" => Some("Anthropic"),
        "docker" => Some("Docker"),
        "spotify" => Some("Spotify"),
        "raycast" => Some("Raycast"),
        "setapp" => Some("Setapp"),
        _ => None,
    };
    if let Some(name) = known {
        return name.to_string();
    }
    if let Some(shortest) = apps.iter().min_by_key(|a| a.name.len()) {
        let base = shortest.name.trim();
        let lower_base = base.to_lowercase();
        let prefix_match_count = apps
            .iter()
            .filter(|a| a.name.to_lowercase().starts_with(&lower_base))
            .count();
        if prefix_match_count >= 2 && !base.is_empty() {
            return base.to_string();
        }
    }
    let mut chars = key.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => "其他应用".to_string(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateSource {
    All,
    Homebrew,
    AppStore,
    Sparkle,
    Toolchain,
}

impl UpdateSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Homebrew => "Homebrew",
            Self::AppStore => "App Store",
            Self::Sparkle => "Sparkle",
            Self::Toolchain => "开发工具链",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateItem {
    pub id: usize,
    pub app_id: Option<usize>,
    pub name: String,
    #[serde(default)]
    pub package_name: Option<String>,
    pub icon_text: String,
    pub icon_color: u32,
    pub from_version: String,
    pub to_version: String,
    pub source: UpdateSource,
    pub is_cask: bool,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub expected_sha512: Option<String>,
    #[serde(default)]
    pub expected_sha256: Option<String>,
    #[serde(default)]
    pub expected_ed_signature: Option<String>,
    #[serde(default)]
    pub require_integrity_check: bool,
    pub notes: String,
}

impl UpdateItem {
    /// 组装自动更新完整性校验规格。
    pub fn verify_spec(&self) -> crate::update_verify::UpdateVerifySpec {
        crate::update_verify::UpdateVerifySpec {
            expected_sha512: self.expected_sha512.clone(),
            expected_sha256: self.expected_sha256.clone(),
            expected_ed_signature: self.expected_ed_signature.clone(),
            require_sha512: self.require_integrity_check,
        }
    }

    /// 跨扫描周期保持不变的稳定唯一标识，防止后台重扫重置 id 导致正在升级的进度条丢失或错位。
    pub fn stable_key(&self) -> String {
        let pkg = self
            .package_name
            .as_deref()
            .unwrap_or(&self.name)
            .trim()
            .to_lowercase();
        format!("{:?}:{}", self.source, pkg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanupKind {
    Cache,
    Orphan,
    Installer,
    AiModel,
    Xcode,
    Container,
}

impl CleanupKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cache => "应用缓存",
            Self::Orphan => "孤儿残留",
            Self::Installer => "下载安装包",
            Self::AiModel => "AI 本地模型",
            Self::Xcode => "Xcode / 模拟器",
            Self::Container => "Docker / 容器",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupItem {
    pub id: usize,
    pub name: String,
    pub path: String,
    pub kind: CleanupKind,
    pub size_bytes: u64,
    pub age_label: String,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupScope {
    UserAgent,
    SystemDaemon,
    LoginItem,
}

impl StartupScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserAgent => "用户 Agent",
            Self::SystemDaemon => "系统 Daemon",
            Self::LoginItem => "登录项",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: usize,
    pub name: String,
    pub publisher: String,
    pub path: String,
    pub scope: StartupScope,
    pub enabled: bool,
    pub protected: bool,
    pub description: String,
    #[serde(default)]
    pub program_path: Option<String>,
    #[serde(default)]
    pub missing_binary: bool,
    #[serde(default)]
    pub running_pid: Option<u32>,
}

impl StartupItem {
    /// 提取人类可读标题，如 `homebrew.mxcl.aria2` -> `aria2`、`sh.brew.redis` -> `redis`。
    pub fn display_name(&self) -> String {
        let lower = self.name.to_lowercase();
        if let Some(rest) = lower.strip_prefix("homebrew.mxcl.")
            && !rest.is_empty()
        {
            return self.name[self.name.len() - rest.len()..].to_string();
        }
        if let Some(rest) = lower.strip_prefix("sh.brew.")
            && !rest.is_empty()
        {
            return self.name[self.name.len() - rest.len()..].to_string();
        }
        if let Some(rest) = lower.strip_prefix("jetbrains.")
            && !rest.is_empty()
        {
            let tail = &self.name[self.name.len() - rest.len()..];
            return format!("JetBrains {}", tail);
        }
        self.name.clone()
    }

    /// 识别常见后台服务来源标签。
    pub fn source_badge(&self) -> Option<&'static str> {
        let lower = self.name.to_lowercase();
        if lower.starts_with("homebrew.") || lower.starts_with("sh.brew.") {
            Some("Homebrew")
        } else if lower.starts_with("jetbrains.") {
            Some("JetBrains")
        } else if lower.starts_with("com.apple.") {
            Some("Apple")
        } else {
            None
        }
    }

    /// 返回无应用图标时的兜底色块徽标（2 字符缩写 + 十六进制色值）。
    pub fn icon_style(&self) -> (String, u32) {
        let lower = self.name.to_lowercase();
        if lower.starts_with("homebrew.") || lower.starts_with("sh.brew.") {
            ("HB".to_string(), 0xd97706)
        } else if lower.starts_with("jetbrains.") {
            ("JB".to_string(), 0x7c3aed)
        } else if lower.starts_with("com.apple.") {
            ("SY".to_string(), 0x64748b)
        } else {
            let disp = self.display_name();
            (icon_fallback_text(&disp), icon_color_for_name(&disp))
        }
    }

    /// 若启动程序位于某个 `.app` 包内，提取该 `.app` 的绝对路径（便于复用应用真实图标与跳转）。
    pub fn linked_app_bundle_path(&self) -> Option<String> {
        let prog = self.program_path.as_deref()?;
        let idx = prog.find(".app/")?;
        Some(prog[..idx + 4].to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryKind {
    Install,
    Update,
    Uninstall,
    Clean,
    Config,
}

impl HistoryKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "安装",
            Self::Update => "更新",
            Self::Uninstall => "卸载",
            Self::Clean => "清理",
            Self::Config => "配置",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub kind: HistoryKind,
    pub title: String,
    pub detail: String,
    pub timestamp: String,
    pub delta_label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub apps: Vec<AppEntry>,
    pub updates: Vec<UpdateItem>,
    pub cleanup_items: Vec<CleanupItem>,
    pub startup_items: Vec<StartupItem>,
    pub fda_granted: bool,
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn icon_fallback_text(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        let mut s = String::new();
        if let Some(c1) = words[0].chars().next() {
            s.push(c1);
        }
        if let Some(c2) = words[1].chars().next() {
            s.push(c2);
        }
        s.to_uppercase()
    } else {
        name.chars().take(2).collect::<String>().to_uppercase()
    }
}

pub fn icon_color_for_name(name: &str) -> u32 {
    const PALETTE: &[u32] = &[
        0x2563eb, 0x0ea5e9, 0x0284c7, 0x8b5cf6, 0x10b981, 0xf59e0b, 0xf97316, 0xef4444, 0x06b6d4,
        0x6366f1,
    ];
    let hash = name.bytes().fold(5381usize, |acc, b| {
        acc.wrapping_mul(33).wrapping_add(b as usize)
    });
    PALETTE[hash % PALETTE.len()]
}
