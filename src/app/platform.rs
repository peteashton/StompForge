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
