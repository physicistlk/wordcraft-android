# Changelog

## 2026-12-27 — Upstream 0.22.0

| | |
|---|---|
| APK | `wordcraft-0.22.0-arm64-v8a-20261227.apk` — sha256 `c938be83e23b3a2d5855523d05ba679bca40acd28e20c795c94e96f75d6ca0fe` (76.3 MiB, built 2026-12-27, locally signed) |
| Upstream pin | `e059dd7ec2d5477a367195d7789ad085a39a8368` — tag `v0.22.0` |
| Package | `ai.storyteller.wordcraft` — versionName `0.22.0`, versionCode `16782848`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| ELF page alignment | `0x4000` (16 KB) — Android 16 compatible |

### Changed
- Re-ported to upstream `0.22.0` (source-only); the port crate `apps/wordcraft-android/` and
  `vendor/` are carried over verbatim because the craft runtime, `Host::builder`, `Files`,
  `ClipboardBackend`, `embed::install`/`before_input`/`logic`/`before_ui` and `WordApp` APIs they
  call are unchanged. No cargo commands were run in this step.
- The regenerated 4-file patch updates `Cargo.toml` and `Cargo.lock` (`winit` from `vendor/winit`,
  `wordcraft-android` 0.22.0) and keeps the 0.20.0 Android `rfd` fix in `crates/ui-egui/Cargo.toml`
  and `src/file_dialogs.rs`: `craft`'s `dialogs` feature still depends on `rfd` 0.17 unconditionally,
  which has no Android backend.

### Verified
- `git apply --check` of the regenerated patch against a pristine `git archive e059dd7...` tree
  plus this repository's `apps/wordcraft-android/` and `vendor/` exits 0.
- Build, APK signing and device verification are pending.

## 2026-12-04 — Upstream 0.20.0 (craft framework)

| | |
|---|---|
| APK | `wordcraft-0.20.0-arm64-v8a-20261204.apk` — sha256 `5080cc5b4015826ff6c29bd80db2d24e3959cb42e7d57ff06843e8ae3cb0f303` (built 2026-12-04, locally signed) |
| Upstream pin | `72798d3d` — tag `v0.20.0` |
| Package | `ai.storyteller.wordcraft` — versionName `0.20.0`, versionCode `16782336`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| ELF page alignment | `0x4000` (16 KB) — Android 16 compatible |

### Changed
- Re-ported to upstream `0.20.0` (major bump). WordCraft replaced its own window plumbing with the
  craft framework, so the shell was rewired rather than adjusted:
  - `WordApp` is no longer an `eframe::App`. The shell now drives it the way the desktop shell does:
    `embed::before_input` / `app.logic` + `embed::logic(close_decision)` / `embed::before_ui` +
    `app.ui`.
  - The craft-ui runtime is installed once in `app_creator` with `craft::ui::shell::embed::install`,
    the app's own `app_id`, and a text `ClipboardBackend`. Without it the window paints from default
    state and every tap fires a command nothing handles.
  - File dialogs moved from `Services::file_dialog` to `craft::host::Files`. The new
    `src/files.rs` implements the trait over the existing in-app picker; Save answers are
    `Picked::Saved`, so Save As records the file.
- Two lines added to the upstream tree to keep `rfd` off Android: `craft`'s `dialogs` feature is now
  desktop-only in `crates/ui-egui/Cargo.toml`, and the one use of `craft::dialogs::ui` in
  `file_dialogs.rs` has an Android arm. `rfd` 0.17 has no Android backend, and the build failed in it
  with twelve `FolderPickerDialogImpl`/`FileSaveDialogImpl`/`MessageDialogImpl` errors.
- Vendored winit moved from `storytold/winit@a517b384` to `@3fd7ae64`; its Android backend is
  byte-identical between the two revs, so the touch/mouse patch is unchanged.

### Verified
- `cargo check -p wordcraft-android --target aarch64-linux-android` — clean.
- The regenerated patch applies to a pristine `v0.20.0` tree plus this repository's `apps/` and
  `vendor/`.
- APK: `aapt2` reports `ai.storyteller.wordcraft` 0.20.0 / 16782336 and `native-code: 'arm64-v8a'`;
  `apksigner` verifies v2 + v3; every LOAD segment is 16 KB aligned; `android_main` and
  `ANativeActivity_onCreate` are exported; the manifest's `lib_name` is `wordcraft`.

## 2026-11-28 — Rebuilt and republished (physical-mouse right-click round)

| | |
|---|---|
| APK | `wordcraft-0.19.1-arm64-v8a-20261128.apk` — sha256 `5846e6deaae1c3e619ef6d28ac4dbf9bb75846d5642b0dcfbe29723f932774e9` (built 2026-11-28, locally signed) |
| Upstream pin | unchanged |
| Package | `ai.storyteller.wordcraft` — versionName `0.19.1`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| ELF page alignment | `0x4000` (16 KB) — Android 16 compatible |

### Changed
- Rebuilt and republished so the current binary is easy to identify by date. No upstream
  version change and no port source change: this APK is byte-identical to the previous build
  and carries the same code, including the physical-mouse fix (an external mouse's right
  button is a real secondary click; long-press-to-menu no longer applies to a mouse).

## v0.19.1 — 2026-11-27 (re-port to upstream v0.19.1)

| | |
|---|---|
| APK | `wordcraft-0.19.1-arm64-v8a-20261127.apk` — sha256 `5846e6deaae1c3e619ef6d28ac4dbf9bb75846d5642b0dcfbe29723f932774e9` |
| Built from | upstream `storytold/wordcraft` @ `5d658dc0` (v0.19.1) |
| Package | `ai.storyteller.wordcraft` — versionName `0.19.1`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |

### Changed
- Re-port to upstream v0.19.1 (major bump). Carried forward physical-mouse fix in vendor/winit. Patch regenerated with --binary.

## v0.18.1 — 2026-11-18 (physical mouse)

| | |
|---|---|
| APK | `wordcraft-0.18.1-arm64-v8a-20261118.apk` — sha256 `af01b68ec947f050f9c388b154a34364ec8083f80367def69a87f18e30f9a986` |
| Built from | upstream `storytold/wordcraft` @ `079f478b` (v0.18.1, unchanged) |
| Package | `ai.storyteller.wordcraft` — versionName `0.18.1`, versionCode `16781825`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |

### Changed
- **Physical mouse: right button is a real secondary click.** `vendor/winit`'s Android backend
  now recognises a real pointer (`Source::Mouse`/`MouseRelative` or `ToolType::Mouse`), tracks its
  button state and emits `CursorMoved` + `MouseInput` instead of flattening the event into a
  `Touch`. The right button therefore reads as a true secondary click, and long-press-to-context-menu
  no longer applies to a mouse (it is egui's touch heuristic and no touch is reported). Devices
  that report no button state, and every finger event, keep the old touch path unchanged.
  No app-layer changes were needed.

## v0.18.1 — 2026-11-12

| | |
|---|---|
| APK | `wordcraft-0.18.1-arm64-v8a-20261112.apk` — sha256 `1efc7d261d49b344e973849ca06a88ba55f9ed56fa6c8fd38b89109659509d19` |
| Built from | upstream `storytold/wordcraft` @ `079f478b` (v0.18.1) |
| Package | `ai.storyteller.wordcraft` — versionName `0.18.1`, versionCode `16781825`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |


## v0.15.1 — 2026-11-04

| | |
|---|---|
| APK | `wordcraft-0.15.1-arm64-v8a-20261104.apk` — sha256 `dc3a5c6afa2bf9fb08382f695168c59f4a7ffafdb78248da9acd5dc541e4eec0` |
| Built from | upstream `storytold/wordcraft` @ `08afab50b6a1ed19f9af55bb9f74d18f5e17bfa0` (v0.15.1) |
| Package | `ai.storyteller.wordcraft` — versionName `0.15.1`, versionCode `16781057`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |

## v0.2.1 — 2026-10-30 (system clipboard)

| | |
|---|---|
| APK | `wordcraft-0.12.0-arm64-v8a-20261030.apk` — sha256 in `SHA256SUMS.txt` beside the build |
| Built from | upstream `storytold/wordcraft` @ `3de6ff95af86c19d67030cd96dba15cd6a45a25e` (v0.12.0) + this repository at the commit that released it |
| Package | `ai.storyteller.wordcraft` — versionName `0.12.0`, versionCode `16780288`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |

### Changed
- **The system clipboard works for text (`src/clipboard.rs`).** Copy and paste crossed the app
  boundary for the first time: Ctrl+C/X/V now produce `Event::Copy`/`Cut`/`Paste` (the Android
  backend never reports modifiers, so `egui-winit` never did), Paste reads
  `ClipboardManager` through JNI, and `OutputCommand::CopyText` is written back with
  `ClipData.newPlainText`. The ribbon and context-menu Paste read the same clipboard through
  `Services::clipboard_text` (#584). Plain text only: pictures and HTML are not negotiated yet.

### Unchanged
- Everything in v0.2.0: the 0.12.0 rebase, the in-app picker, two-finger scrolling, modifier
  tracking, preferences written while the app runs, the *Fonts* folder and the theme fixes.

### Notes
Built and verified on Linux with NDK r27.2.12479018, build-tools 36.0.0, JDK 21 and cargo-apk 0.10.0.
The clipboard's JNI path was not exercised on a device as part of this build (no device was
connected); its key handling and publishing are covered by unit tests.

## v0.2.0 — 2026-10-28 (rebased on WordCraft 0.12.0)

| | |
|---|---|
| APK | `wordcraft-0.12.0-arm64-v8a-20261028.apk` — sha256 in `SHA256SUMS.txt` beside the build |
| Built from | upstream `storytold/wordcraft` @ `3de6ff95af86c19d67030cd96dba15cd6a45a25e` (v0.12.0) + this repository at the commit that released it |
| Package | `ai.storyteller.wordcraft` — versionName `0.12.0`, versionCode `16780288`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | local test key (Mode A); not an official WordCraft key |

### Changed
- **Upstream moved from 0.5.0 to 0.12.0**, seven minor releases of document, layout, format and UI
  work. The port follows the current `Services`, `FileDialogRequest`/`FileDialogAnswer` and
  `egui 0.37` APIs instead of the 0.5.0 shapes.
- **The second-Activity `new_window` seam was removed.** Upstream 0.12 opens multiple documents in
  one window and implements *View ▸ Window ▸ New Window* with egui viewports; winit's Android
  backend still has one native window per Activity. Use View ▸ Switch Windows for several documents.
  The port no longer patches `crates/ui-egui/src/lib.rs`.
- **The file picker answers every path the app asks for** (`OpenMany` for Add Font) and honours a
  suggested start folder; the filter list now comes from upstream `open_filters`, so new formats and
  the `font`/`sources` purposes are offered without a second list to maintain.
- **The vendored winit is the fork revision upstream 0.12 pins**, with the same Android wheel and
  hover patches re-applied. This is the one tracked upstream file the patch changes now
  (`Cargo.toml`'s `[patch.crates-io] winit`).

### Unchanged
- Two-finger scrolling, modifier tracking (including Ctrl from the physical key), preferences written
  atomically while the app runs, the `Android/media/<package>/Fonts` folder, the in-app picker and
  the `config_changes` / fullscreen theme fixes.

### Notes
Built and verified on Linux with NDK r27.2.12479018, build-tools 35.0.0, JDK 21 and cargo-apk 0.10.0.
Runtime behaviour was not re-tested on a device as part of this build.

## v0.1.2 — 2026-10-13 (Ctrl shortcuts)

| | |
|---|---|
| APK | `wordcraft-0.5.0-arm64-v8a-20261013b.apk` (19.9 MB) — supersedes the v0.1.1 asset, same signing key |
| sha256 | `05065f17c115a5fed20f9ed6f04dcd1cd6b31bd8128e8177031e8d6f9a522ca5` |
| Built from | upstream `storytold/wordcraft` @ `2ffba93b5189410a415970be179dcf481092d756` + this repository at the commit that released it |
| Package | `ai.storyteller.wordcraft` — versionName `0.5.0`, versionCode `16778496`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |

### Fixed
- **Ctrl+anything did nothing, while Shift+click and Shift+arrow worked.** winit's Android
  logical-key table names `Shift` and `Alt` but **not** `Control` — so a Ctrl press arrives with an
  unidentified *logical* key (egui-winit falls back to the physical one) while its physical key is
  correctly `ControlLeft`/`ControlRight`. `src/modifiers.rs` matched the logical key alone, so it
  never saw Ctrl go down: Ctrl+A, Ctrl+C, Ctrl+V, Ctrl+S, Ctrl+B and every other modifier shortcut
  was dead, and only the modifiers winit happens to name worked. The tracker now reads the physical
  key as well as the logical one, on both left and right, and keeps everything else: the per-event
  modifier copies (so a press and a click in one frame stay ordered) and `ModifiersChanged` as the
  authority (so a modifier held while the app goes to the background does not stick).
  Verified on an Android 15 emulator: with text typed in the document, `Ctrl+A` selects it
  (the mini format bar appears) and `Ctrl+B` emboldens it, ribbon state included.

## v0.1.1 — 2026-10-13 (scrolling, modifiers, fonts, picker wording)

| | |
|---|---|
| APK | `wordcraft-0.5.0-arm64-v8a-20261013.apk` (19.9 MB) — supersedes the v0.1.0 asset, same signing key |
| sha256 | `9c21e2ab11f91c89bc00188d685d55b800688eabf2d531a335ea08a9caf619f8` |
| Built from | upstream `storytold/wordcraft` @ `2ffba93b5189410a415970be179dcf481092d756` + this repository at the commit that released it |
| Package | `ai.storyteller.wordcraft` — versionName `0.5.0`, versionCode `16778496`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |

### Changed
- **Two-finger scrolling.** A two-finger drag now scrolls the document (synthesised `MouseWheel`
  events from the touch centroid, with the lift event that starts the kinetic coast); one finger still
  selects, a pinch still zooms, and Ctrl+wheel zooms.
- **A mouse or trackpad wheel works.** winit's Android backend drops motion actions, so the wheel and
  hover events never reached the app; this repository now carries a **vendored, patched winit**
  (`vendor/winit/`) that forwards them, referenced by a `[patch.crates-io]` entry in the workspace
  manifest. The build recipe copies it in.
- **A *Fonts* folder** at `Android/media/<package>/Fonts`, with `.fonts` and `.local/share/fonts`
  symlinked to it, so a `.ttf` copied in over a USB cable is picked up — previously there was no way
  to install a font on the tablet at all.
- **Picker wording corrected** (see the notes): no grant advice to a user who already granted, and a
  USB tip that matches the folder.
- **`android:windowSoftInputMode=adjustResize`** asked for through both theme variants, so the system
  shrinks the window for the keyboard and the taskbar. On Android 15 the flag is honoured but nothing
  consumes the insets yet — see the notes for exactly what it does and does not achieve.

### Notes
The build was made from exactly the source in this repository (upstream pin + the patch + the port
crate) and signed with the same local test key as v0.1.0, so it installs over it.


## v0.1.0 — first published port (WordCraft 0.5.0)

| | |
|---|---|
| APK | `wordcraft-0.5.0-arm64-v8a-v4.apk` (19.9 MB) |
| sha256 | `726b570c652a9630cdc0cdc499e9157890ced6838ffdcae68937f2417e1fccfa` |
| Built from | upstream `storytold/wordcraft` @ `2ffba93b5189410a415970be179dcf481092d756` + `patches/0001-wordcraft-android-port.patch` + `apps/wordcraft-android/` |
| Package | `ai.storyteller.wordcraft` — versionName `0.5.0`, minSdk 26, targetSdk 35 |
| ABI | `arm64-v8a` only |
| Signature | throwaway local test key, not an official key |

### In this release
- Android shell crate: NativeActivity entry point, `Services` implementation, file logger, preferences
  under the app's own data directory.
- **Window ▸ New Window opens a real second window** (a second Activity over JNI), so two documents can
  be reviewed side by side — with a quit path that ends one window instead of the process.
- **Preferences written while the app runs** (change-detected, atomic), so the recent-documents list
  and every other preference survive an Android kill rather than only a clean exit.
- **Ctrl / Shift / Alt work** — the platform reports no modifiers, so they are tracked from key events
  and re-injected.
- **Activity not recreated** on rotation, docking, split-screen resize, density or font-scale change
  (`config_changes`).
- In-app file picker for Open and Save As, returning the chosen **path**, with cached listings, "Show
  all files", hidden-file count and self-explaining locked roots.
- Launcher icon, storage permissions, edge-to-edge theme variant.


### Known issues
- **Backspace is intermittent with the onscreen (soft) keyboard** (reported 2026-11-07 on an arm64
  tablet with the Google keyboard). External keyboards are not affected. Root cause: the soft
  keyboard delivers Backspace via `InputConnection.deleteSurroundingText` rather than a hardware key
  event, and the vendored winit Android backend does not translate that into an
  `Ime::DeleteSurrounding` / `Key::Backspace` event, so egui only sees it when the IME happens to
  emit a key event. Milestone tracked for a follow-up patch in `vendor/winit` (Android
  `InputConnection` → `Ime::DeleteSurrounding`).
See *Known gaps* in the [README](README.md) and [`docs/PORT-NOTES.md`](docs/PORT-NOTES.md).
