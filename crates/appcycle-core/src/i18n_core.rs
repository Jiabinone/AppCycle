//! 核心领域模型、清理项、安全画像、默认应用、启动项与扩展文案（Ticket 06A）。

use std::fmt::Display;

use crate::extensions::{ExtensionKind, ExtensionStateTone};
use crate::i18n::{Locale, pick_for};
use crate::models::{
    AppSource, Arch, CleanupItem, CleanupKind, HistoryKind, StartupScope, UpdateSource, WebAppKind,
};
use crate::security_profile::TccService;

/// 通用带参数单值格式化（中文/英文前缀各自独立，避免零散样板函数膨胀）。
pub(crate) fn fmt1(loc: Locale, zh_prefix: &str, en_prefix: &str, arg: impl Display) -> String {
    match loc {
        Locale::ZhHans => format!("{}{}", zh_prefix, arg),
        Locale::En => format!("{}{}", en_prefix, arg),
    }
}

/// 通用带两个参数格式化：`{prefix}{a}{sep}{b}`。
pub(crate) fn fmt2(
    loc: Locale,
    zh_prefix: &str,
    en_prefix: &str,
    a: impl Display,
    zh_sep: &str,
    en_sep: &str,
    b: impl Display,
) -> String {
    match loc {
        Locale::ZhHans => format!("{}{}{}{}", zh_prefix, a, zh_sep, b),
        Locale::En => format!("{}{}{}{}", en_prefix, a, en_sep, b),
    }
}

// ── Models ───────────────────────────────────────────────────────────────────

pub(crate) fn app_source_label(source: AppSource, loc: Locale) -> &'static str {
    match source {
        AppSource::Homebrew => "Homebrew",
        AppSource::AppStore => "App Store",
        AppSource::Manual => pick_for(loc, "手动安装", "Manual"),
        AppSource::System => pick_for(loc, "系统内置", "System"),
    }
}

pub(crate) fn arch_label(arch: Arch, loc: Locale) -> &'static str {
    match arch {
        Arch::Arm64 => "Apple Silicon",
        Arch::Universal => "Universal",
        Arch::Intel => "Intel (Rosetta)",
        Arch::Unknown => pick_for(loc, "未知架构", "Unknown"),
    }
}

pub(crate) fn arch_short(arch: Arch, loc: Locale) -> &'static str {
    match arch {
        Arch::Arm64 => "ARM64",
        Arch::Universal => "Universal",
        Arch::Intel => "Intel",
        Arch::Unknown => pick_for(loc, "未知", "Unknown"),
    }
}

pub(crate) fn residual_safety_label(
    shared: bool,
    system_path: bool,
    is_cache: bool,
    is_config: bool,
    loc: Locale,
) -> &'static str {
    if shared {
        pick_for(loc, "共享数据 · 谨慎", "Shared Data · Caution")
    } else if system_path {
        pick_for(loc, "系统级 · 谨慎", "System · Caution")
    } else if is_cache {
        pick_for(loc, "安全清理", "Safe to Clean")
    } else if is_config {
        pick_for(loc, "配置项", "Config")
    } else {
        pick_for(loc, "用户数据 · 谨慎", "User Data · Caution")
    }
}

pub(crate) fn web_app_source_label(kind: WebAppKind, loc: Locale) -> &'static str {
    match kind {
        WebAppKind::Safari => pick_for(loc, "Safari 网页应用", "Safari Web App"),
        WebAppKind::Chrome => pick_for(loc, "Chrome 网页应用", "Chrome Web App"),
        WebAppKind::Edge => pick_for(loc, "Edge 网页应用", "Edge Web App"),
        WebAppKind::Brave => pick_for(loc, "Brave 网页应用", "Brave Web App"),
        WebAppKind::Vivaldi => pick_for(loc, "Vivaldi 网页应用", "Vivaldi Web App"),
        WebAppKind::Arc => pick_for(loc, "Arc 网页应用", "Arc Web App"),
        WebAppKind::Opera => pick_for(loc, "Opera 网页应用", "Opera Web App"),
        WebAppKind::Doubao => pick_for(loc, "豆包网页应用", "Doubao Web App"),
        WebAppKind::Chromium => pick_for(loc, "Chromium 网页应用", "Chromium Web App"),
    }
}

pub(crate) fn web_app_arch_label(kind: WebAppKind, loc: Locale) -> &'static str {
    match kind {
        WebAppKind::Safari => pick_for(loc, "WebKit 网页应用容器", "WebKit Web App Container"),
        WebAppKind::Chrome => pick_for(loc, "Chrome 网页应用容器", "Chrome Web App Container"),
        WebAppKind::Edge => pick_for(loc, "Edge 网页应用容器", "Edge Web App Container"),
        WebAppKind::Brave => pick_for(loc, "Brave 网页应用容器", "Brave Web App Container"),
        WebAppKind::Vivaldi => pick_for(loc, "Vivaldi 网页应用容器", "Vivaldi Web App Container"),
        WebAppKind::Arc => pick_for(loc, "Arc 网页应用容器", "Arc Web App Container"),
        WebAppKind::Opera => pick_for(loc, "Opera 网页应用容器", "Opera Web App Container"),
        WebAppKind::Doubao => pick_for(loc, "豆包网页应用容器", "Doubao Web App Container"),
        WebAppKind::Chromium => {
            pick_for(loc, "Chromium 网页应用容器", "Chromium Web App Container")
        }
    }
}

pub(crate) fn web_app_short_arch(loc: Locale) -> &'static str {
    pick_for(loc, "Web 容器", "Web App")
}

pub(crate) fn companion_role_label(lower_name: &str, loc: Locale) -> Option<&'static str> {
    if lower_name.contains("for safari") || lower_name.contains("safari extension") {
        Some(pick_for(loc, "Safari 扩展", "Safari Extension"))
    } else if lower_name.contains("for chrome") {
        Some(pick_for(loc, "Chrome 扩展", "Chrome Extension"))
    } else if lower_name.contains("autoupdate") || lower_name.contains("updater") {
        Some(pick_for(loc, "更新器", "Updater"))
    } else if lower_name.contains("uninstaller") {
        Some(pick_for(loc, "卸载器", "Uninstaller"))
    } else if lower_name.contains("helper")
        || lower_name.contains("daemon")
        || lower_name.contains("agent")
    {
        Some(pick_for(loc, "辅助组件", "Helper"))
    } else if lower_name.contains("toolbox") {
        Some(pick_for(loc, "工具箱", "Toolbox"))
    } else {
        None
    }
}

pub(crate) fn known_suite_display_name(key: &str, loc: Locale) -> Option<&'static str> {
    match key {
        "1password" => Some("1Password"),
        "microsoft" => Some("Microsoft"),
        "jetbrains" => Some("JetBrains"),
        "adobe" => Some("Adobe"),
        "google" => Some("Google"),
        "apple" => Some("Apple"),
        "safari-webapp" => Some(web_app_source_label(WebAppKind::Safari, loc)),
        "chrome-webapp" => Some(web_app_source_label(WebAppKind::Chrome, loc)),
        "edge-webapp" => Some(web_app_source_label(WebAppKind::Edge, loc)),
        "brave-webapp" => Some(web_app_source_label(WebAppKind::Brave, loc)),
        "vivaldi-webapp" => Some(web_app_source_label(WebAppKind::Vivaldi, loc)),
        "arc-webapp" => Some(web_app_source_label(WebAppKind::Arc, loc)),
        "opera-webapp" => Some(web_app_source_label(WebAppKind::Opera, loc)),
        "doubao-webapp" => Some(web_app_source_label(WebAppKind::Doubao, loc)),
        "chromium-webapp" => Some(web_app_source_label(WebAppKind::Chromium, loc)),
        "netease" => Some(pick_for(loc, "网易 NetEase", "NetEase")),
        "tencent" => Some(pick_for(loc, "腾讯 Tencent", "Tencent")),
        "bytedance" => Some(pick_for(loc, "字节跳动", "ByteDance")),
        "alibaba" | "alipay" => Some(pick_for(loc, "阿里巴巴", "Alibaba")),
        "github" => Some("GitHub"),
        "openai" => Some("OpenAI"),
        "anthropic" => Some("Anthropic"),
        "docker" => Some("Docker"),
        "spotify" => Some("Spotify"),
        "raycast" => Some("Raycast"),
        "setapp" => Some("Setapp"),
        _ => None,
    }
}

pub(crate) fn suite_other_apps(loc: Locale) -> &'static str {
    pick_for(loc, "其他应用", "Other Apps")
}

pub(crate) fn update_source_label(source: UpdateSource, loc: Locale) -> &'static str {
    match source {
        UpdateSource::All => pick_for(loc, "全部", "All"),
        UpdateSource::Homebrew => "Homebrew",
        UpdateSource::AppStore => "App Store",
        UpdateSource::Sparkle => "Sparkle",
        UpdateSource::Toolchain => pick_for(loc, "开发工具链", "Toolchain"),
    }
}

pub(crate) fn cleanup_kind_label(kind: CleanupKind, loc: Locale) -> &'static str {
    match kind {
        CleanupKind::Cache => pick_for(loc, "应用缓存", "App Cache"),
        CleanupKind::Orphan => pick_for(loc, "孤儿残留", "Orphan Residuals"),
        CleanupKind::Installer => pick_for(loc, "下载安装包", "Installers"),
        CleanupKind::AiModel => pick_for(loc, "AI 本地模型", "Local AI Models"),
        CleanupKind::Xcode => pick_for(loc, "Xcode / 模拟器", "Xcode / Simulators"),
        CleanupKind::Container => pick_for(loc, "Docker / 容器", "Docker / Containers"),
    }
}

pub(crate) fn startup_scope_label(scope: StartupScope, loc: Locale) -> &'static str {
    match scope {
        StartupScope::UserAgent => pick_for(loc, "用户 Agent", "User Agent"),
        StartupScope::SystemDaemon => pick_for(loc, "系统 Daemon", "System Daemon"),
        StartupScope::LoginItem => pick_for(loc, "登录项", "Login Item"),
    }
}

pub(crate) fn history_kind_label(kind: HistoryKind, loc: Locale) -> &'static str {
    match kind {
        HistoryKind::Install => pick_for(loc, "安装", "Install"),
        HistoryKind::Update => pick_for(loc, "更新", "Update"),
        HistoryKind::Uninstall => pick_for(loc, "卸载", "Uninstall"),
        HistoryKind::Clean => pick_for(loc, "清理", "Clean"),
        HistoryKind::Config => pick_for(loc, "配置", "Config"),
    }
}

// ── Cleanup ──────────────────────────────────────────────────────────────────

pub(crate) const BASE_KNOWN_CACHES: &[(&str, &str, &str)] = &[
    (
        "Library/Developer/Xcode/DerivedData",
        "Xcode DerivedData 编译缓存",
        "Xcode DerivedData Build Cache",
    ),
    (
        "Library/Developer/CoreSimulator/Caches",
        "Xcode CoreSimulator 缓存",
        "Xcode CoreSimulator Cache",
    ),
    (
        "Library/Caches/Homebrew",
        "Homebrew 下载缓存",
        "Homebrew Download Cache",
    ),
    ("Library/Logs", "系统应用日志 (Logs)", "System App Logs"),
];

pub(crate) const DEV_KNOWN_CACHES: &[(&str, &str, &str)] = &[
    (
        "Library/Caches/CocoaPods",
        "CocoaPods 缓存",
        "CocoaPods Cache",
    ),
    (
        "Library/Caches/go-build",
        "Go 编译缓存 (go-build)",
        "Go Build Cache (go-build)",
    ),
    (
        "go/pkg/mod",
        "Go 模块缓存 (go/pkg/mod)",
        "Go Module Cache (go/pkg/mod)",
    ),
    (
        "Library/Caches/gopls",
        "gopls 语言服务缓存",
        "gopls Language Server Cache",
    ),
    (
        "Library/Caches/staticcheck",
        "staticcheck 分析缓存",
        "staticcheck Analysis Cache",
    ),
    (
        "Library/Caches/golangci-lint",
        "golangci-lint 缓存",
        "golangci-lint Cache",
    ),
    (
        ".cargo/registry/cache",
        "Rust Cargo 下载缓存",
        "Rust Cargo Download Cache",
    ),
    (
        ".cargo/registry/src",
        "Rust Cargo 源码缓存",
        "Rust Cargo Source Cache",
    ),
    (
        ".cargo/git/checkouts",
        "Rust Cargo Git 缓存",
        "Rust Cargo Git Cache",
    ),
    (
        ".rustup/downloads",
        "Rustup 下载缓存",
        "Rustup Download Cache",
    ),
    (".npm/_cacache", "npm 全局缓存", "npm Global Cache"),
    ("Library/pnpm/store", "pnpm Store 缓存", "pnpm Store Cache"),
    (".pnpm-store", "pnpm 隐藏缓存", "pnpm Hidden Cache"),
    (".yarn/cache", "Yarn 缓存", "Yarn Cache"),
    (".bun/install/cache", "Bun 缓存", "Bun Cache"),
    (".cache/uv", "Python uv 缓存", "Python uv Cache"),
    ("Library/Caches/pip", "Python pip 缓存", "Python pip Cache"),
    (
        ".cache/pip",
        "Python pip 缓存 (~/.cache)",
        "Python pip Cache (~/.cache)",
    ),
    (".conda/pkgs", "Conda 包缓存", "Conda Package Cache"),
    (".gradle/caches", "Gradle 缓存", "Gradle Cache"),
    (
        ".m2/repository",
        "Maven 本地仓库缓存",
        "Maven Local Repository Cache",
    ),
    (
        ".pub-cache",
        "Flutter / Dart Pub 缓存",
        "Flutter / Dart Pub Cache",
    ),
];

pub(crate) fn dynamic_cache_name(raw_name: &str, is_app_cache: bool, loc: Locale) -> String {
    match (loc, is_app_cache) {
        (Locale::ZhHans, true) => format!("{}（应用缓存）", raw_name),
        (Locale::ZhHans, false) => format!("{}（通用缓存）", raw_name),
        (Locale::En, true) => format!("{} (App Cache)", raw_name),
        (Locale::En, false) => format!("{} (General Cache)", raw_name),
    }
}

pub(crate) fn cleanup_group_label_for(item: &CleanupItem, loc: Locale) -> &'static str {
    match item.kind {
        CleanupKind::Orphan => pick_for(loc, "孤儿残留", "Orphan Residuals"),
        CleanupKind::Installer => pick_for(loc, "安装包", "Installers"),
        CleanupKind::AiModel => pick_for(
            loc,
            "AI 本地模型（高危 · 手动勾选）",
            "Local AI Models (High Risk · Manual)",
        ),
        CleanupKind::Xcode => pick_for(
            loc,
            "Xcode / 模拟器（谨慎）",
            "Xcode / Simulators (Caution)",
        ),
        CleanupKind::Container => pick_for(
            loc,
            "Docker / 容器数据（谨慎）",
            "Docker / Containers (Caution)",
        ),
        CleanupKind::Cache => {
            let p = item.path.to_lowercase();
            let n = item.name.to_lowercase();
            if p.contains("go-build")
                || p.contains("go/pkg")
                || n.contains("gopls")
                || n.contains("staticcheck")
                || n.contains("golangci")
            {
                pick_for(loc, "Go 工具链缓存", "Go Toolchain Cache")
            } else if p.contains(".cargo") || p.contains(".rustup") {
                pick_for(loc, "Rust 工具链缓存", "Rust Toolchain Cache")
            } else if p.contains(".npm")
                || p.contains("pnpm")
                || p.contains(".yarn")
                || p.contains(".bun")
            {
                pick_for(loc, "Node 前端缓存", "Node / Frontend Cache")
            } else if p.contains("/uv") || p.contains("pip") || p.contains("conda") {
                pick_for(loc, "Python / 数据科学", "Python / Data Science")
            } else if p.contains(".gradle")
                || p.contains(".m2")
                || p.contains(".pub-cache")
                || p.contains("cocoapods")
            {
                pick_for(loc, "Java / 移动端缓存", "Java / Mobile Cache")
            } else if p.contains("xcode")
                || p.contains("coresimulator")
                || p.contains("homebrew")
                || p.contains("library/logs")
            {
                pick_for(loc, "Xcode / 系统 / Homebrew", "Xcode / System / Homebrew")
            } else {
                pick_for(loc, "浏览器与应用缓存", "Browser & App Caches")
            }
        }
    }
}

pub(crate) const SPECIAL_XCODE_TARGETS: &[(&str, &str, &str)] = &[
    (
        "Library/Developer/Xcode/Archives",
        "Xcode Archives 归档包",
        "Xcode Archives",
    ),
    (
        "Library/Developer/Xcode/iOS DeviceSupport",
        "Xcode iOS DeviceSupport 调试符号",
        "Xcode iOS DeviceSupport Symbols",
    ),
    (
        "Library/Developer/CoreSimulator/Devices",
        "Xcode CoreSimulator 模拟器设备镜像",
        "Xcode CoreSimulator Device Images",
    ),
];

pub(crate) const SPECIAL_CONTAINER_TARGETS: &[(&str, &str, &str)] = &[
    (
        ".docker/buildx",
        "Docker Buildx 构建缓存",
        "Docker Buildx Cache",
    ),
    (
        "Library/Containers/com.docker.docker/Data/vms",
        "Docker Desktop 虚拟磁盘数据（谨慎：建议先用 docker system prune）",
        "Docker Desktop VM Data (Caution: run docker system prune first)",
    ),
    (
        ".orbstack/data",
        "OrbStack 容器与虚拟机数据（谨慎：建议先用 orb delete / docker prune）",
        "OrbStack Container & VM Data (Caution: run orb delete / docker prune first)",
    ),
];

pub(crate) fn ollama_weights_label(model_count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans if model_count > 0 => {
            format!("Ollama 本地大模型权重（{} 个模型）", model_count)
        }
        Locale::ZhHans => "Ollama 本地大模型权重".into(),
        Locale::En if model_count == 1 => "Ollama Local Model Weights (1 model)".into(),
        Locale::En if model_count > 1 => {
            format!("Ollama Local Model Weights ({} models)", model_count)
        }
        Locale::En => "Ollama Local Model Weights".into(),
    }
}

pub(crate) fn huggingface_item_name(is_dataset: bool, pretty: &str, loc: Locale) -> String {
    let prefix = if is_dataset {
        pick_for(loc, "HuggingFace 数据集", "HuggingFace Dataset")
    } else {
        pick_for(loc, "HuggingFace 模型", "HuggingFace Model")
    };
    format!("{} · {}", prefix, pretty)
}

pub(crate) fn lmstudio_models_label(loc: Locale) -> &'static str {
    pick_for(loc, "LM Studio 本地大模型目录", "LM Studio Local Models")
}

// ── Extensions ───────────────────────────────────────────────────────────────

pub(crate) fn extension_kind_label(kind: ExtensionKind, loc: Locale) -> &'static str {
    match kind {
        ExtensionKind::SystemExtension => pick_for(loc, "系统扩展", "System Extension"),
        ExtensionKind::AppPlugin => pick_for(loc, "App 插件", "App Plugin"),
        ExtensionKind::QuickLookOrSpotlight => {
            pick_for(loc, "QuickLook / 聚焦", "QuickLook / Spotlight")
        }
        ExtensionKind::InputMethod => pick_for(loc, "输入法", "Input Method"),
        ExtensionKind::BrowserExtension => pick_for(loc, "浏览器扩展", "Browser Extension"),
    }
}

pub(crate) fn extension_state_display(
    kind: ExtensionKind,
    state: &str,
    loc: Locale,
) -> (String, ExtensionStateTone) {
    if kind == ExtensionKind::BrowserExtension {
        return (
            pick_for(loc, "浏览器扩展", "Browser Extension").into(),
            ExtensionStateTone::Enabled,
        );
    }
    let low = state.trim().to_lowercase();
    if low.contains("activated enabled") {
        (
            pick_for(loc, "已激活运行", "Activated & Enabled").into(),
            ExtensionStateTone::Active,
        )
    } else if low.contains("activated") {
        (
            pick_for(loc, "已激活", "Activated").into(),
            ExtensionStateTone::Active,
        )
    } else if state == "已启用" || low == "enabled" {
        (
            pick_for(loc, "已启用", "Enabled").into(),
            ExtensionStateTone::Enabled,
        )
    } else if state == "已禁用" || low == "disabled" {
        (
            pick_for(loc, "已禁用", "Disabled").into(),
            ExtensionStateTone::Disabled,
        )
    } else if state == "默认" || low == "default" {
        (
            pick_for(loc, "系统默认", "System Default").into(),
            ExtensionStateTone::Neutral,
        )
    } else {
        (state.to_string(), ExtensionStateTone::Neutral)
    }
}

pub(crate) fn pluginkit_state_label(prefix: char, loc: Locale) -> &'static str {
    match prefix {
        '+' => pick_for(loc, "已启用", "Enabled"),
        '-' => pick_for(loc, "已禁用", "Disabled"),
        _ => pick_for(loc, "默认", "Default"),
    }
}

pub(crate) fn fallback_plugin_name(loc: Locale) -> &'static str {
    pick_for(loc, "插件", "Plugin")
}

pub(crate) fn bundle_scope_state(scope_key: &str, loc: Locale) -> &'static str {
    match scope_key {
        "sys_spotlight" => pick_for(loc, "系统级 Spotlight", "System Spotlight"),
        "sys_quicklook" => pick_for(loc, "系统级 QuickLook", "System QuickLook"),
        "sys_im" => pick_for(loc, "系统级输入法", "System Input Method"),
        "user_spotlight" => pick_for(loc, "用户级 Spotlight", "User Spotlight"),
        "user_quicklook" => pick_for(loc, "用户级 QuickLook", "User QuickLook"),
        "user_im" => pick_for(loc, "用户级输入法", "User Input Method"),
        _ => "",
    }
}

// ── Security Profile & BTM ───────────────────────────────────────────────────

pub(crate) fn btm_item_type_label(item_type: &str, loc: Locale) -> &'static str {
    let low = item_type.to_lowercase();
    if low.contains("background tasks") {
        pick_for(loc, "系统后台活动总许可", "Background Activity Permission")
    } else if low.contains("login item") || low.contains("curated") {
        pick_for(loc, "登录启动项", "Login Item")
    } else if low.contains("daemon") {
        pick_for(
            loc,
            "系统级后台服务 (LaunchDaemon)",
            "System Service (LaunchDaemon)",
        )
    } else if low.contains("agent") {
        pick_for(
            loc,
            "用户级后台代理 (LaunchAgent)",
            "User Agent (LaunchAgent)",
        )
    } else if low.contains("app") {
        pick_for(loc, "主应用程序", "Application")
    } else {
        pick_for(loc, "后台驻留项", "Background Item")
    }
}

pub(crate) fn tcc_service_label(service: TccService, loc: Locale) -> &'static str {
    match service {
        TccService::All => pick_for(loc, "重置全部隐私权限", "Reset All Privacy Permissions"),
        TccService::Accessibility => {
            pick_for(loc, "重置辅助功能权限", "Reset Accessibility Permission")
        }
        TccService::ScreenCapture => {
            pick_for(loc, "重置录屏权限", "Reset Screen Recording Permission")
        }
        TccService::Camera => pick_for(loc, "重置摄像头权限", "Reset Camera Permission"),
        TccService::Microphone => pick_for(loc, "重置麦克风权限", "Reset Microphone Permission"),
        TccService::SystemPolicyAllFiles => {
            pick_for(loc, "重置完全磁盘访问权限", "Reset Full Disk Access")
        }
    }
}

pub(crate) const ENTITLEMENT_MARKERS: &[(&str, &str, &str)] = &[
    (
        "com.apple.developer.networking.networkextension",
        "网络扩展",
        "Network Extension",
    ),
    (
        "com.apple.developer.endpoint-security.client",
        "端点安全",
        "Endpoint Security",
    ),
    (
        "com.apple.developer.system-extension.install",
        "系统扩展安装",
        "System Extension Install",
    ),
    ("com.apple.security.device.camera", "摄像头", "Camera"),
    (
        "com.apple.security.device.audio-input",
        "麦克风",
        "Microphone",
    ),
    (
        "com.apple.security.automation.apple-events",
        "自动化控制",
        "Automation",
    ),
    (
        "com.apple.security.files.user-selected.read-write",
        "用户文件读写",
        "User-Selected File Access",
    ),
    (
        "com.apple.security.cs.disable-library-validation",
        "关闭库校验",
        "Disable Library Validation",
    ),
    (
        "com.apple.security.cs.allow-dyld-environment-variables",
        "允许 DYLD 注入",
        "Allow DYLD Env Vars",
    ),
];

pub(crate) fn spctl_status_label(ok: bool, low: &str, loc: Locale) -> &'static str {
    if ok {
        if low.contains("notarized developer id") {
            pick_for(loc, "Apple 已公证 (Notarized)", "Apple Notarized")
        } else if low.contains("mac app store") {
            pick_for(loc, "Mac App Store 官方签名", "Mac App Store Signed")
        } else if low.contains("apple system") {
            pick_for(loc, "Apple 系统内置签名", "Apple System Signed")
        } else {
            pick_for(loc, "Gatekeeper 已放行", "Allowed by Gatekeeper")
        }
    } else if low.contains("rejected") {
        pick_for(
            loc,
            "未公证 / 未通过 Gatekeeper",
            "Not Notarized / Rejected",
        )
    } else if low.contains("no usable signature") {
        pick_for(loc, "无有效代码签名", "No Valid Code Signature")
    } else {
        pick_for(loc, "未公证或本地自签", "Unnotarized or Self-Signed")
    }
}

pub(crate) fn ok_tcc_reset(service: TccService, bundle_id: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("已{}（{}）", tcc_service_label(service, loc), bundle_id),
        Locale::En => format!(
            "Completed: {} ({})",
            tcc_service_label(service, loc),
            bundle_id
        ),
    }
}

// ── Default Apps ─────────────────────────────────────────────────────────────

pub(crate) fn default_slot_category(id: &str, loc: Locale) -> &'static str {
    match id {
        "https" | "mailto" => pick_for(loc, "网络与通讯", "Web & Mail"),
        "markdown" | "json" | "plaintext" | "source" => pick_for(loc, "代码与文档", "Code & Docs"),
        _ => pick_for(loc, "媒体与归档", "Media & Archives"),
    }
}

pub(crate) fn default_slot_label(id: &str, loc: Locale) -> &'static str {
    match id {
        "https" => pick_for(loc, "默认浏览器 (HTTPS)", "Default Browser (HTTPS)"),
        "mailto" => pick_for(
            loc,
            "默认邮件客户端 (mailto)",
            "Default Mail Client (mailto)",
        ),
        "markdown" => pick_for(loc, "Markdown 文档 (.md)", "Markdown Document (.md)"),
        "json" => pick_for(loc, "JSON 配置文件 (.json)", "JSON File (.json)"),
        "plaintext" => pick_for(loc, "纯文本文件 (.txt)", "Plain Text (.txt)"),
        "source" => pick_for(loc, "通用源码文件", "Source Code"),
        "pdf" => pick_for(loc, "PDF 文档 (.pdf)", "PDF Document (.pdf)"),
        "png" => pick_for(loc, "PNG 图片 (.png)", "PNG Image (.png)"),
        "mp4" => pick_for(loc, "MP4 视频 (.mp4)", "MP4 Video (.mp4)"),
        "zip" => pick_for(loc, "ZIP 压缩包 (.zip)", "ZIP Archive (.zip)"),
        _ => "",
    }
}

pub(crate) fn friendly_apple_bundle_name(bundle_id_low: &str, loc: Locale) -> Option<&'static str> {
    match bundle_id_low {
        "com.apple.safari" => Some("Safari"),
        "com.apple.mail" => Some(pick_for(loc, "邮件 (Mail)", "Mail")),
        "com.apple.preview" => Some(pick_for(loc, "预览 (Preview)", "Preview")),
        "com.apple.textedit" => Some(pick_for(loc, "文本编辑 (TextEdit)", "TextEdit")),
        "com.apple.quicktimeplayerx" => Some("QuickTime Player"),
        "com.apple.archiveutility" => Some(pick_for(loc, "归档实用工具", "Archive Utility")),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn err_handler_not_registered(bundle_id: &str, spec: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "目标应用 {} 不在系统已注册的 {} 处理程序列表中",
            bundle_id, spec
        ),
        Locale::En => format!(
            "Target app {} is not in the registered handlers for {}",
            bundle_id, spec
        ),
    }
}

// ── Shared / Startup / Lib ───────────────────────────────────────────────────

pub(crate) fn err_no_home_dir(loc: Locale) -> String {
    pick_for(loc, "无法定位用户主目录", "Unable to locate home directory").into()
}

pub(crate) fn err_invalid_bundle_id(bundle_id: &str, loc: Locale) -> String {
    fmt1(loc, "无效的 Bundle ID：", "Invalid Bundle ID: ", bundle_id)
}

pub(crate) fn batch_skip_line(
    target: &str,
    zh_reason: &str,
    en_reason: &str,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!("{}：{}", target, zh_reason),
        Locale::En => format!("{}: {}", target, en_reason),
    }
}

pub(crate) fn progress_vendor_feed(cur: usize, total: usize, name: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("官方源 {}/{} · {}", cur, total, name),
        Locale::En => format!("Vendor {}/{} · {}", cur, total, name),
    }
}
