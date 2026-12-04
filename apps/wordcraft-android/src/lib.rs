//! WordCraft on Android (arm64-v8a): the real engine and egui shell, running on winit's
//! NativeActivity backend.
//!
//! # What this crate is
//!
//! A shell around the *unmodified* WordCraft crates — `wordcraft-engine` (the document model,
//! the command registry, file formats) and `wordcraft-ui-egui` (the ribbon, rulers, panes,
//! Backstage and every dialog). Nothing in those crates is patched. This crate supplies only
//! what `apps/wordcraft` would normally supply: the host's file service ([`files`]), the craft-ui
//! runtime install, the clipboard backend ([`clipboard`]), the preferences file, the window
//! options and the entry point. The same shape the PhotoCraft and VectorCraft ports used.
//!
//! # Why a separate crate, and not a feature on `apps/wordcraft`
//!
//! That crate cannot build for Android as written: it carries native dialogs (`rfd`), the OS
//! clipboard (`arboard`), a control server and a system print flow, none of which exist there.
//! Verified with `cargo check -p wordcraft --target aarch64-linux-android`: `arboard` stops
//! first, with `cannot find Set in module platform` — it has no Android backend at all, and
//! `rfd` fails the same way with `the trait bound FileDialog: FilePickerDialogImpl is not
//! satisfied`.
//!
//! WordCraft 0.20 reaches the platform through craft-libs rather than through `Services`: file
//! dialogs are `craft::host::Files` (this crate supplies [`files::AndroidFiles`], the in-app
//! picker), the clipboard is `craft::platform::clipboard::ClipboardBackend` (this crate supplies
//! [`clipboard::AndroidClipboard`], JNI over `ClipboardManager`), and the interface runs on the
//! craft-ui runtime, which the `app_creator` installs exactly as the desktop shell does.
//! `Services` is `Default` here: what is left in it (printing, the web hooks) has no Android
//! implementation. `WordApp` no longer implements `eframe::App` either, so [`Shell`] drives it
//! through its inherent methods and the runtime's `embed` hooks, the desktop's sequence.
//!
//! Its `ui-egui` is Android-clean: `cargo check -p wordcraft-ui-egui --target
//! aarch64-linux-android` passes with no changes.
//!
//! # Feature notes
//!
//! - `android-native-activity` **must** be on. Without a backend feature, `android-activity` is
//!   pulled with no backend and the build fails with `file not found for module activity_impl`
//!   plus `Either "game-activity" or "native-activity" must be enabled as features`.
//! - `accesskit` **must** be off, and here it is unreachable: `ui-egui` has no eframe dependency
//!   at all, so this crate is the only eframe user in the graph and never asks for it.
//! - `NativeOptions::android_app` must be `Some(..)`: eframe hands it to
//!   `EventLoopBuilderExtAndroid::with_android_app` and returns an error without it.
//!
//! # What Android cannot do yet
//!
//! Honest gaps, not oversights:
//!
//! - **File dialogs are drawn by this crate** ([`file_picker`]). WordCraft asks its host for a
//!   pick (`craft::host::Files`, a ticket whose answer arrives later — the desktop shell backs it
//!   with the system panels), and [`files::AndroidFiles`] answers it with the in-app picker, so
//!   Open, Save As, Export, Insert Picture and the mail-merge recipient list all work: the
//!   picker browses the app's own folder with no permission at all, and offers a shared-storage
//!   root only when it can actually read it. Android's *own* picker is still future work: the
//!   Storage Access Framework needs `startActivityForResult`, which `android-activity` 0.6 does
//!   not expose.
//! - **The system clipboard is text only.** [`clipboard::AndroidClipboard`] is the runtime's
//!   backend: Copy, Cut and Paste work with other apps for plain text, and a picture copied in
//!   another app is not offered (paste a picture is not implemented), nor is HTML/RTF.
//! - **No system print.** `Services::print` stays `None`, so File ▸ Print has nowhere to hand the
//!   PDF.
//! - **No stylus pressure or tilt.** A pen degrades to ordinary touch; Android does expose both
//!   on `MotionEvent`, so a backend is writable, but it does not exist yet.
//! - **No system title bar.** The app keeps its own title bar with the Quick Access Toolbar and
//!   ribbon — which is what the tablet shows, fullscreen.
//! - **No second native window.** Upstream 0.12 turned View › Window › New Window into an egui
//!   viewport, and winit's Android backend has one native window per Activity. The in-app
//!   multi-document window list (View › Switch Windows) still works inside this Activity.
//!
//! Editing itself is unaffected: the document model, layout, the CPU rasteriser and the file
//! formats are platform-neutral, and the fonts are `include_bytes!`d, so text works with no
//! system font folder at all.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use wordcraft_engine::Session;
use wordcraft_ui_egui::prefs::Prefs;
use wordcraft_ui_egui::{Services, WordApp};

mod clipboard;
mod file_picker;
mod files;
mod intents;
mod modifiers;
mod prefs_watch;
mod touch_scroll;

/// The app's private data directory, captured in `android_main` before any service closure
/// runs: `<internal storage>/Android/data/ai.storyteller.wordcraft/files`.
///
/// `internal_data_path()` needs no runtime permission — it is the app's own sandbox — which is
/// why the preferences and the log land here rather than in shared storage.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// WordCraft's preferences: a `ui.json` in the app's own folder, the same file the desktop
/// keeps in `%APPDATA%\WordCraft` (or its XDG/macOS equivalent) through
/// `wordcraft_control_key::settings_dir()`.
fn prefs_file() -> Option<PathBuf> {
    DATA_DIR.get().map(|d| d.join("ui.json"))
}

/// Mirrors the desktop `load_prefs`.
///
/// The desktop's settings store also restores window geometry (`WindowGeometry::track`); there is
/// no OS window to move on Android and no restore store here, so only the `Prefs` are applied.
fn load_prefs(app: &mut WordApp) {
    if let Some(p) = prefs_file()
        && let Ok(bytes) = std::fs::read(&p)
        && let Ok(ui) = serde_json::from_slice::<Prefs>(&bytes)
    {
        app.apply_prefs(ui);
    }
}

/// The interface language the saved preferences ask for, else the default (`Lang::from_pref`
/// falls back to the system's language). Read before the app exists, because the runtime's fonts
/// are installed with it.
fn saved_language() -> String {
    prefs_file()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice::<Prefs>(&bytes).ok())
        .map(|ui| ui.language)
        .unwrap_or_default()
}

/// How often the preferences are looked at; a change is written at the next look. Short enough
/// that nothing a user would miss is stale, long enough to cost nothing while the app is idle.
const PREFS_EVERY: Duration = Duration::from_secs(2);

/// What goes to disk: the same `ui.json` the desktop writes on its way out, which is also where
/// the recent-documents list lives.
fn prefs_bytes(app: &WordApp) -> Vec<u8> {
    serde_json::to_vec_pretty(&app.prefs()).unwrap_or_default()
}

/// A minimal file logger, so a sideloaded APK leaves a readable trace.
///
/// `logcat` is only reachable over adb; a file in the app's own data directory can be pulled
/// with any file manager, which is what a sideloaded build needs.
struct FileLogger {
    sink: Mutex<Option<std::fs::File>>,
}

impl log::Log for FileLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if let Ok(mut guard) = self.sink.lock() {
            if let Some(f) = guard.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "[{}] {} {}", record.level(), record.target(), record.args());
            }
        }
    }
    fn flush(&self) {}
}

static LOGGER: OnceLock<FileLogger> = OnceLock::new();

fn init_logging(dir: &Path) {
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("wordcraft.log")) else {
        return;
    };
    let logger = LOGGER.get_or_init(|| FileLogger { sink: Mutex::new(None) });
    if let Ok(mut guard) = logger.sink.lock() {
        *guard = Some(file);
    }
    if log::set_logger(logger).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// The Android entry point.
///
/// `android-activity` spawns a dedicated thread for this and calls it with the activity handle.
/// `#[unsafe(no_mangle)]` with the Rust ABI is the required shape (edition 2024 requires the
/// `unsafe(..)` wrapper around `no_mangle`), and it is the symbol the injected NativeActivity
/// looks for.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    // Count this window while its loop runs; the guard drops when `android_main` returns.
    let _window = prefs_watch::counted_window();
    let data_dir = app.internal_data_path().unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = DATA_DIR.set(data_dir.clone());
    init_logging(&data_dir);
    log::info!("WordCraft {} starting on Android; data dir {}", env!("CARGO_PKG_VERSION"), data_dir.display());
    // The app's external files directory: always readable and writable with no permission, so
    // the picker offers it as a root and Save falls back to it (see `file_picker`).
    if let Some(ext) = app.external_data_path() {
        let _ = std::fs::create_dir_all(&ext);
        let _ = file_picker::EXT_DIR.set(ext);
    }
    // Fonts: a folder the user can drop a font file into over USB, pointed at where this app's font
    // scan looks (see `file_picker::register_fonts`).
    file_picker::register_fonts();
    // The system clipboard goes through the same Activity handle as the rest of the platform.
    clipboard::install(&app);
    // The launching intent (open-with / share) is read here too; the shell consumes it on its
    // first frame (see `intents`).
    intents::install(&app);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("WordCraft").with_app_id("ai.storyteller.wordcraft"),
        // Required on Android: eframe hands this to
        // `EventLoopBuilderExtAndroid::with_android_app` and errors without it.
        android_app: Some(app),
        ..Default::default()
    };

    let result = eframe::run_native(
        "WordCraft",
        options,
        Box::new(|cc| {
            // Install the craft-ui runtime, exactly as the desktop shell's `app_creator` does.
            // The runtime holds the command registry, the window system and the per-frame
            // `FrameInput`/`FrameOutput`; without it the UI still paints (its widgets read default
            // state) but every click and tap fires a command nothing handles, which reads on a
            // tablet as "the UI does not respond to touch". `ShellInfo::default()` and
            // `SystemWindows` are the pair the sibling ports install off the desktop.
            let lang = wordcraft_ui_egui::i18n::Lang::from_pref(&saved_language());
            let spec = craft::ui::InstallSpec::new(
                craft::host::target::ShellInfo::default(),
                Arc::new(craft::window::system::SystemWindows),
            )
            .app_id(wordcraft_ui_egui::os_window::app_id())
            // The runtime's clipboard: the JNI bridge in `clipboard` (text only).
            .clipboard(craft::platform::clipboard::Clipboard::new(clipboard::AndroidClipboard::new()));
            craft::ui::shell::embed::install(&cc.egui_ctx, spec, &wordcraft_ui_egui::ui_fonts(lang))
                .map_err(|e| format!("the craft-ui runtime could not be installed: {e}"))?;
            // The file service is ours (the picker this crate draws); the clipboard is the
            // platform's; `Services` is the default because what is left in it (printing, the web
            // hooks) has no Android implementation.
            let host = Arc::new(
                craft::host::Host::builder(wordcraft_ui_egui::APP)
                    .i18n(wordcraft_ui_egui::i18n::catalogs())
                    .files(Arc::new(files::AndroidFiles::new()))
                    .build(),
            );
            let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default()).with_host(host);
            load_prefs(&mut app);
            if let Some(rs) = &cc.wgpu_render_state {
                let info = rs.adapter.get_info();
                log::info!("wgpu adapter: {info:?}");
            } else {
                log::warn!("no wgpu render state");
            }
            Ok(Box::new(Shell {
                inner: app,
                modifiers: modifiers::Tracked::default(),
                touch: touch_scroll::TouchScroll::default(),
                prefs: prefs_watch::Writer::new(prefs_file(), PREFS_EVERY),
                pending_launch: intents::launch(),
            }))
        }),
    );

    match result {
        // eframe::Result is Result<(), eframe::Error>; a normal exit happens when the process
        // ends or the window closes, which is why the app writes the line itself in that case.
        Ok(()) => log::info!("WordCraft exited normally"),
        Err(e) => log::error!("WordCraft stopped: {e}"),
    }
}

/// Wraps the real app so the platform can act on the frame around it — here, ending the process
/// when File ▸ Exit was chosen.
///
/// The same shape as the desktop shell (`apps/wordcraft/src/main.rs`): `WordApp` stays untouched
/// and the platform-specific layer hangs off the outside. `WordApp` is not an `eframe::App` any
/// more — it has inherent `frame_input`, `logic`, `ui` and `close_decision` — so each method here
/// runs the desktop's sequence: the platform's own input work, then the app, then the runtime's
/// `embed` hook, in the order `App::before_input`/`logic_pass`/`ui_pass` use.
struct Shell {
    inner: WordApp,
    /// Modifier keys, tracked here because the platform never reports them: winit's Android
    /// backend sends no `ModifiersChanged` at all, which is why Shift+click and every Ctrl
    /// shortcut are dead without this (see `modifiers`).
    modifiers: modifiers::Tracked,
    /// Two-finger scrolling, translated from touches into wheel events (see [`touch_scroll`]).
    touch: touch_scroll::TouchScroll,
    /// The preferences, written as the app runs rather than only on the way out: Android never
    /// gives that ending, so a swipe from Recents would otherwise take every preference with it
    /// (see [`prefs_watch`]).
    prefs: prefs_watch::Writer,
    /// A file or text handed to us by the launching intent (open-with / share), consumed on the
    /// first frame (see [`intents`]).
    pending_launch: Option<intents::LaunchIntent>,
}

impl Shell {
    /// File ▸ Exit, and any other path that sets `quit_requested`.
    ///
    /// The app does not close its own window: it sets the flag and expects the *host* to do it.
    /// The desktop shell answers with `ViewportCommand::Close`, and on macOS it ends the process
    /// itself. That answer is not available here: an Android app is closed by finishing its
    /// activity, which needs Java, and winit's Android backend stubs out the window API a close
    /// would go through — `set_visible`, `focus_window` and `pre_drag_notify` are no-ops,
    /// `drag_window` returns an error, `set_fullscreen` only warns — and winit 0.30 has no
    /// `request_close` at all, on any backend. So the process ends, exactly as the desktop shell
    /// ends it on macOS.
    ///
    /// Nothing can be unsaved by this point: `quit_requested` is only set once the "save
    /// changes?" prompt has been answered, so what is left is what `on_exit` would have done —
    /// save the preferences — and it is done here because a process exit runs no `on_exit`.
    fn quit_if_asked(&mut self, ctx: &egui::Context) {
        if !self.inner.quit_requested {
            return;
        }
        let bytes = prefs_bytes(&self.inner);
        self.prefs.store_now(&bytes);
        log::info!("quitting");
        log::logger().flush();
        // One Activity and one event loop: ending the process is the whole quit. (Upstream 0.12
        // opens further documents in this same window and, for View › New Window, asks for an
        // egui viewport; winit's Android backend still has one native window per Activity.)
        let _ = ctx;
        std::process::exit(0);
    }
}

impl eframe::App for Shell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(launch) = self.pending_launch.take() {
            match launch {
                intents::LaunchIntent::OpenFile(path) => {
                    let _ = self.inner.open_file(path.to_string_lossy().as_ref(), None);
                }
                intents::LaunchIntent::ImportText(text) => {
                    // A shared snippet: write it to a temp text file and open that, reusing the
                    // normal open path instead of guessing at document-creation commands.
                    let path = std::env::temp_dir().join("shared.txt");
                    if std::fs::write(&path, text).is_ok() {
                        let _ = self.inner.open_file(path.to_string_lossy().as_ref(), None);
                    }
                }
            }
        }
        self.inner.logic(ctx);
        if self.prefs.due() {
            let bytes = prefs_bytes(&self.inner);
            self.prefs.store(&bytes);
        }
        // The runtime's close path, after the app's logic and before the quit below: the app's
        // `close_decision` holds the close while a "save changes?" prompt is open.
        craft::ui::shell::embed::logic(ctx, || self.inner.close_decision());
        self.quit_if_asked(ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Back (gesture or button) closes an open dialog/picker instead of finishing the Activity:
        // rewrite it to Escape, which every dialog in these apps already answers to.
        for event in &mut raw.events {
            if let egui::Event::Key { key, .. } = event
                && *key == egui::Key::BrowserBack
            {
                *key = egui::Key::Escape;
            }
        }
        // Before the app, so the frame it sees already has the modifiers a desktop backend would
        // have reported (see `modifiers`).
        let modifiers = self.modifiers.apply(raw);
        // Then the touches: winit's Android backend has no mouse and so sends no wheel events at
        // all, which is why nothing scrolled. A two-finger drag becomes one here (see
        // `touch_scroll`).
        self.touch.apply(raw, modifiers);
        // Flush preferences when the window loses focus (suspend): Android may never call on_exit.
        let lost_focus = raw.viewports.values().any(|v| v.focused == Some(false));
        if lost_focus {
            let bytes = prefs_bytes(&self.inner);
            self.prefs.store_now(&bytes);
        }
        // Then the clipboard keys: egui-winit could not turn them into Copy/Cut/Paste because
        // the backend never reports Modifiers, so they are still ordinary key presses here (see
        // `clipboard::shortcuts`).
        clipboard::shortcuts(raw);
        // And last, the runtime: it hands the app what it accumulated since the last frame (fired
        // commands, announcements) and keeps the input the app gives back, exactly as the desktop
        // shell does.
        craft::ui::shell::embed::before_input(ctx, |out| self.inner.frame_input(out));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // First, so the runtime has the root's native window and its monitor before any pass.
        craft::ui::shell::embed::before_ui(ui.ctx(), frame);
        self.inner.ui(ui);
        // After the app, so the picker floats above the ribbon and the page.
        file_picker::draw(ui.ctx());
        // And after the app: this is the one place that sees egui's CopyText before egui-winit
        // consumes it, and puts it on the system clipboard (see `clipboard::publish`).
        clipboard::publish(ui.ctx());
        // File ▸ Exit is a menu click, so it is set during this call: check here, in the same
        // frame, rather than leaving it to the next `logic` — no repaint is guaranteed after a
        // click, and waiting for one is how Exit ends up doing nothing.
        self.quit_if_asked(ui.ctx());
    }

    fn on_exit(&mut self) {
        let bytes = prefs_bytes(&self.inner);
        self.prefs.store_now(&bytes);
    }
}

#[cfg(test)]
mod tests {
    /// The vendored winit is what lets a mouse or a trackpad scroll an Android build at all.
    /// Upstream's Android backend drops `MotionAction::Scroll` and `HoverMove` (they fall into
    /// `_ => None // TODO mouse events`), so a dependency bump that resolves winit from crates.io
    /// again would silently take the wheel away: re-apply the patch, or drop the copy once a winit
    /// 0.30 release has it (vendor/README.md).
    #[test]
    fn winit_carries_the_android_scroll_and_hover_patch() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lock = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
        let winit = lock.split("[[package]]").find(|p| p.contains("\nname = \"winit\"\n")).expect("winit is in Cargo.lock");
        assert!(!winit.contains("\nsource = "), "winit must resolve to vendor/winit, not:{winit}");

        let android = std::fs::read_to_string(root.join("vendor/winit/src/platform_impl/android/mod.rs")).unwrap();
        let scroll = "MotionAction::Scroll => {";
        let hover = "MotionAction::HoverMove => {";
        assert!(android.contains(scroll), "vendor/winit lost its {scroll} patch");
        assert!(android.contains(hover), "vendor/winit lost its {hover} patch");
        assert!(android.contains("event::WindowEvent::MouseWheel"), "the scroll patch must emit a wheel event");
        assert!(android.contains("event::WindowEvent::CursorMoved { device_id, position }"), "and must set the pointer position, or an app that only scrolls when hovered ignores it");
        assert!(android.contains("event::WindowEvent::CursorMoved"), "the hover patch must move the pointer");
    }
}
