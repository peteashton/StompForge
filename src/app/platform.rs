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

/// Make `.stomp` files open with this program for the current user. Returns a
/// line to show. (On macOS the app bundle declares the file type instead.)
#[cfg(target_os = "linux")]
pub fn register_file_type() -> Result<String, String> {
    use std::{fs, process::Command};
    let exe = std::env::var("APPIMAGE").map(std::path::PathBuf::from).or_else(|_| std::env::current_exe()).map_err(|e| e.to_string())?;
    let data = dirs::data_dir().ok_or("no data folder")?;
    let write = |rel: &str, bytes: &[u8]| -> Result<(), String> {
        let path = data.join(rel);
        fs::create_dir_all(path.parent().ok_or("bad path")?).map_err(|e| e.to_string())?;
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    write(
        "mime/packages/stompforge.xml",
        br#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-stompforge">
    <comment>StompForge project</comment>
    <glob pattern="*.stomp"/>
    <icon name="stompforge"/>
  </mime-type>
</mime-info>
"#,
    )?;
    write("icons/hicolor/256x256/apps/stompforge.png", include_bytes!("../../assets/icon/stompforge-256.png"))?;
    write(
        "applications/stompforge.desktop",
        format!(
            "[Desktop Entry]\nType=Application\nName=StompForge\nComment=Guitar pedal enclosure layout\nExec=\"{}\" %f\nIcon=stompforge\nMimeType=application/x-stompforge;\nCategories=Graphics;Electronics;\n",
            exe.display()
        )
        .as_bytes(),
    )?;
    // Tell the desktop; each of these is a nicety that may not be installed.
    let run = |program: &str, args: &[&str]| {
        let _ = Command::new(program).args(args).output();
    };
    run("update-mime-database", &[&data.join("mime").to_string_lossy()]);
    run("update-desktop-database", &[&data.join("applications").to_string_lossy()]);
    run("xdg-mime", &["default", "stompforge.desktop", "application/x-stompforge"]);
    run("gtk-update-icon-cache", &["-f", "-t", &data.join("icons/hicolor").to_string_lossy()]);
    Ok(format!("Done: .stomp files now open with {}", exe.display()))
}

#[cfg(target_os = "windows")]
pub fn register_file_type() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.display().to_string();
    let set = |key: &str, value: &str| -> Result<(), String> {
        let status = std::process::Command::new("reg")
            .args(["add", &format!("HKCU\\Software\\Classes\\{key}"), "/ve", "/d", value, "/f"])
            .creation_flags(0x0800_0000) // no console window
            .output()
            .map_err(|e| e.to_string())?;
        if status.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&status.stderr).trim().to_string()) }
    };
    set(".stomp", "StompForge.Project")?;
    set("StompForge.Project", "StompForge project")?;
    set("StompForge.Project\\DefaultIcon", &format!("\"{exe}\",0"))?;
    set("StompForge.Project\\shell\\open\\command", &format!("\"{exe}\" \"%1\""))?;
    Ok("Done: .stomp files now open with StompForge. Explorer may need a moment, or a restart, to show the icon.".into())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[allow(dead_code)]
pub fn register_file_type() -> Result<String, String> {
    Err("Not needed on this system".into())
}

/// Files that Finder asked the app to open (macOS only).
#[cfg(target_os = "macos")]
pub mod opened {
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{ClassType, class, define_class, msg_send, rc::Retained, sel};
    use objc2_foundation::NSString;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    static FILES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    static WAKE: OnceLock<eframe::egui::Context> = OnceLock::new();

    /// "file:///Users/me/My%20Box.stomp" to a path.
    fn from_url(url: &str) -> Option<PathBuf> {
        let rest = url.strip_prefix("file://")?;
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let bytes = rest.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            let hex = (bytes[i] == b'%' && i + 2 < bytes.len()).then(|| std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
            if let Some(b) = hex {
                out.push(b);
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).ok().map(PathBuf::from)
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "StompForgeOpenHandler"]
        struct OpenHandler;

        impl OpenHandler {
            // The "open documents" Apple event: the files are a list in the direct object.
            #[unsafe(method(reinstall:))]
            fn reinstall(&self, _note: &AnyObject) {
                install();
            }

            #[unsafe(method(handleOpen:withReplyEvent:))]
            fn handle_open(&self, event: &AnyObject, _reply: &AnyObject) {
                // SAFETY: standard NSAppleEventDescriptor methods.
                unsafe {
                    let list: Option<Retained<AnyObject>> = msg_send![event, paramDescriptorForKeyword: 0x2D2D_2D2Du32];
                    let Some(list) = list else { return };
                    let count: isize = msg_send![&*list, numberOfItems];
                    let mut found = vec![];
                    for i in 1..=count {
                        let item: Option<Retained<AnyObject>> = msg_send![&*list, descriptorAtIndex: i];
                        let text: Option<Retained<NSString>> = item.and_then(|item| msg_send![&*item, stringValue]);
                        if let Some(path) = text.and_then(|t| from_url(&t.to_string())) {
                            found.push(path);
                        }
                    }
                    if let Ok(mut files) = FILES.lock() {
                        files.extend(found);
                    }
                }
                if let Some(ctx) = WAKE.get() {
                    ctx.request_repaint();
                }
            }
        }
    );

    /// The one handler object, as an address (the event manager does not keep it alive).
    static HANDLER: OnceLock<usize> = OnceLock::new();

    fn handler() -> *mut AnyObject {
        *HANDLER.get_or_init(|| {
            let handler: Retained<OpenHandler> = unsafe { msg_send![OpenHandler::class(), new] };
            Retained::into_raw(handler) as usize
        }) as *mut AnyObject
    }

    /// Point the system's "open documents" event at our handler. AppKit installs
    /// its own handler as the app starts, so this is done again at each stage of
    /// launching, before Finder's open request is delivered.
    fn install() {
        let manager: Retained<AnyObject> = unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] };
        // 'aevt' and 'odoc'
        unsafe {
            let _: () = msg_send![&*manager, setEventHandler: handler(), andSelector: sel!(handleOpen:withReplyEvent:), forEventClass: 0x6165_7674u32, andEventID: 0x6F64_6F63u32];
        }
    }

    /// Start listening for the "open documents" event. Safe to call more than once.
    pub fn listen() {
        install();
        static OBSERVING: std::sync::Once = std::sync::Once::new();
        OBSERVING.call_once(|| unsafe {
            let centre: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
            for name in ["NSApplicationWillFinishLaunchingNotification", "NSApplicationDidFinishLaunchingNotification", "NSApplicationDidBecomeActiveNotification"] {
                let name = NSString::from_str(name);
                let _: () = msg_send![&*centre, addObserver: handler(), selector: sel!(reinstall:), name: &*name, object: std::ptr::null::<AnyObject>()];
            }
        });
    }

    pub fn wake_with(ctx: &eframe::egui::Context) {
        let _ = WAKE.set(ctx.clone());
    }

    pub fn take() -> Vec<PathBuf> {
        FILES.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default()
    }
}
