//! Small fixes that only one system needs.

/// The standard macOS Quit item ends the program outright, without giving the
/// window a chance to ask about unsaved changes. Make it close the window.
#[cfg(target_os = "macos")]
pub fn quit_through_window() {
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;

    let Some(main_thread) = MainThreadMarker::new() else { return };
    let Some(menu) = NSApplication::sharedApplication(main_thread).mainMenu() else { return };
    for top in menu.itemArray().to_vec() {
        let Some(sub) = top.submenu() else { continue };
        for item in sub.itemArray().to_vec() {
            if item.action() == Some(sel!(terminate:)) {
                // SAFETY: performClose: is a standard action that takes the sender.
                unsafe {
                    item.setAction(Some(sel!(performClose:)));
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn quit_through_window() {}

/// Whether a Linux desktop is set to dark, if it can be told. GNOME and most
/// others record it in the `color-scheme` setting; KDE and older GTK setups
/// are read from the theme name.
#[cfg(target_os = "linux")]
pub fn desktop_theme() -> Option<bool> {
    let ask = |program: &str, args: &[&str]| {
        let out = std::process::Command::new(program).args(args).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).to_lowercase())
    };
    if let Some(s) = ask("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]) {
        if s.contains("prefer-dark") {
            return Some(true);
        }
        if s.contains("prefer-light") {
            return Some(false);
        }
    }
    let theme = ask("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"]).or_else(|| std::env::var("GTK_THEME").ok())?;
    Some(theme.contains("dark"))
}

#[cfg(not(target_os = "linux"))]
pub fn desktop_theme() -> Option<bool> {
    None
}
