use appcycle_core::AppSettings;
use appcycle_core::i18n::AppLanguage;
use gpui::Global;

use crate::app_view::NavSection;

/// 纯内存态 GUI 启动覆盖项，供 Zero-Hijack 后台视觉验收与定向调试使用。
/// 绝不写回用户 `settings.json`，也不篡改常驻实例的偏好或系统焦点。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiLaunchOptions {
    pub initial_nav: Option<NavSection>,
    pub language: Option<AppLanguage>,
    pub dark_mode: Option<bool>,
    pub no_activate: bool,
    pub no_tray: bool,
    pub no_scan: bool,
}

impl Global for GuiLaunchOptions {}

impl GuiLaunchOptions {
    /// 将启动覆盖参数以纯内存方式应用到本次会话设置（不触发落盘）。
    pub fn apply_to_settings(&self, settings: &mut AppSettings) {
        if let Some(lang) = self.language {
            settings.language = lang;
        }
        if let Some(dark) = self.dark_mode {
            settings.dark_mode = dark;
        }
        if self.no_tray {
            settings.menu_bar_resident = false;
        }
        if self.no_scan {
            settings.auto_scan_on_launch = false;
            settings.offline_mode = true;
        }
    }

    pub fn effective_language(&self, saved: AppLanguage) -> AppLanguage {
        self.language.unwrap_or(saved)
    }
}

/// 判断参数是否属于 GUI 级启动标志（避免被 CLI 子命令分发拦截）。
pub fn is_gui_launch_flag(arg: &str) -> bool {
    matches!(
        arg,
        "--nav"
            | "--view"
            | "--lang"
            | "--appearance"
            | "--theme"
            | "--no-activate"
            | "--no-tray"
            | "--no-scan"
    ) || arg.starts_with("--nav=")
        || arg.starts_with("--view=")
        || arg.starts_with("--lang=")
        || arg.starts_with("--appearance=")
        || arg.starts_with("--theme=")
}

fn parse_nav_section(raw: &str) -> Result<NavSection, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "apps" => Ok(NavSection::Apps),
        "discover" => Ok(NavSection::Discover),
        "updates" => Ok(NavSection::Updates),
        "cleanup" => Ok(NavSection::Cleanup),
        "startup" => Ok(NavSection::Startup),
        "runtime" => Ok(NavSection::Runtime),
        "history" => Ok(NavSection::History),
        "settings" => Ok(NavSection::Settings),
        other => Err(format!(
            "invalid --nav/--view value '{other}': expected one of apps|discover|updates|cleanup|startup|runtime|history|settings"
        )),
    }
}

fn parse_language(raw: &str) -> Result<AppLanguage, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "zh" | "zh-hans" | "zh_cn" | "zh-cn" => Ok(AppLanguage::ZhHans),
        "en" | "en-us" | "en_us" => Ok(AppLanguage::En),
        "system" | "auto" => Ok(AppLanguage::System),
        other => Err(format!(
            "invalid --lang value '{other}': expected one of zh-Hans|en|system"
        )),
    }
}

fn parse_appearance(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "dark" => Ok(true),
        "light" => Ok(false),
        other => Err(format!(
            "invalid --appearance/--theme value '{other}': expected dark|light"
        )),
    }
}

fn next_value<'a>(args: &'a [String], i: &mut usize, flag: &str) -> Result<&'a str, String> {
    let val = args
        .get(*i + 1)
        .map(String::as_str)
        .ok_or_else(|| format!("missing value for {flag}"))?;
    *i += 2;
    Ok(val)
}

/// 解析 GUI 启动参数列表（自动忽略 macOS `-psn_*` 进程序号参数）。
pub fn parse_gui_launch_options(args: &[String]) -> Result<GuiLaunchOptions, String> {
    let mut opts = GuiLaunchOptions::default();
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur.starts_with("-psn_") {
            i += 1;
            continue;
        }
        if let Some(val) = cur
            .strip_prefix("--nav=")
            .or_else(|| cur.strip_prefix("--view="))
        {
            opts.initial_nav = Some(parse_nav_section(val)?);
            i += 1;
            continue;
        }
        if let Some(val) = cur.strip_prefix("--lang=") {
            opts.language = Some(parse_language(val)?);
            i += 1;
            continue;
        }
        if let Some(val) = cur
            .strip_prefix("--appearance=")
            .or_else(|| cur.strip_prefix("--theme="))
        {
            opts.dark_mode = Some(parse_appearance(val)?);
            i += 1;
            continue;
        }
        match cur {
            "--nav" | "--view" => {
                let val = next_value(args, &mut i, cur)?;
                opts.initial_nav = Some(parse_nav_section(val)?);
            }
            "--lang" => {
                let val = next_value(args, &mut i, cur)?;
                opts.language = Some(parse_language(val)?);
            }
            "--appearance" | "--theme" => {
                let val = next_value(args, &mut i, cur)?;
                opts.dark_mode = Some(parse_appearance(val)?);
            }
            "--no-activate" => {
                opts.no_activate = true;
                i += 1;
            }
            "--no-tray" => {
                opts.no_tray = true;
                i += 1;
            }
            "--no-scan" => {
                opts.no_scan = true;
                i += 1;
            }
            other => {
                return Err(format!("unknown GUI launch option '{other}'"));
            }
        }
    }
    Ok(opts)
}

pub fn parse_current_args() -> Result<GuiLaunchOptions, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse_gui_launch_options(&args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_zero_hijack_flags_and_equals_syntax() {
        let opts = parse_gui_launch_options(&vec_s(&[
            "--nav",
            "runtime",
            "--lang=en",
            "--appearance=light",
            "--no-activate",
            "--no-tray",
            "--no-scan",
        ]))
        .unwrap_or_else(|e| panic!("unexpected parse error: {e}"));

        assert_eq!(opts.initial_nav, Some(NavSection::Runtime));
        assert_eq!(opts.language, Some(AppLanguage::En));
        assert_eq!(opts.dark_mode, Some(false));
        assert!(opts.no_activate);
        assert!(opts.no_tray);
        assert!(opts.no_scan);
    }

    #[test]
    fn ignores_macos_psn_and_rejects_invalid_values() {
        let opts = parse_gui_launch_options(&vec_s(&["-psn_0_98765", "--view=settings"]))
            .unwrap_or_else(|e| panic!("unexpected parse error: {e}"));
        assert_eq!(opts.initial_nav, Some(NavSection::Settings));

        assert!(parse_gui_launch_options(&vec_s(&["--nav", "nonexistent"])).is_err());
        assert!(parse_gui_launch_options(&vec_s(&["--lang", "fr"])).is_err());
        assert!(parse_gui_launch_options(&vec_s(&["--appearance", "sepia"])).is_err());
        assert!(parse_gui_launch_options(&vec_s(&["--nav"])).is_err());
        assert!(parse_gui_launch_options(&vec_s(&["--unknown-flag"])).is_err());
    }

    #[test]
    fn apply_to_settings_overrides_only_in_memory() {
        let mut settings = AppSettings::default();
        let opts = GuiLaunchOptions {
            initial_nav: Some(NavSection::Cleanup),
            language: Some(AppLanguage::En),
            dark_mode: Some(false),
            no_activate: true,
            no_tray: true,
            no_scan: true,
        };
        opts.apply_to_settings(&mut settings);
        assert_eq!(settings.language, AppLanguage::En);
        assert!(!settings.dark_mode);
        assert!(!settings.menu_bar_resident);
        assert!(!settings.auto_scan_on_launch);
        assert!(settings.offline_mode);
    }

    #[test]
    fn recognizes_gui_launch_flags_for_cli_bypass() {
        assert!(is_gui_launch_flag("--nav"));
        assert!(is_gui_launch_flag("--view=apps"));
        assert!(is_gui_launch_flag("--lang=zh-Hans"));
        assert!(is_gui_launch_flag("--appearance"));
        assert!(is_gui_launch_flag("--no-activate"));
        assert!(is_gui_launch_flag("--no-tray"));
        assert!(is_gui_launch_flag("--no-scan"));
        assert!(!is_gui_launch_flag("scan"));
        assert!(!is_gui_launch_flag("--help"));
    }
}
