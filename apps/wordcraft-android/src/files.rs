//! The Android file service: `craft::host::Files` over the in-app picker.
//!
//! WordCraft 0.20 reaches every file dialog through the host's [`Files`] service
//! (`craft::host::Files`), so the port supplies one instead of filling a `Services::file_dialog`
//! hook (that field is gone): the desktop implementation (craft-dialogs) sits on `rfd`, which has
//! no Android backend, and the shipped `rfd` crate compiles no dialog implementation for this
//! target at all.
//!
//! Picks are queued, never blocking the frame: [`Files::pick`] registers a dialog with
//! [`crate::file_picker`] (drawn with egui, see its module docs) and returns the ticket at once;
//! the answer is collected from the dialog's channel when the app next asks for it
//! ([`Files::take_answer`] / [`Files::pending_pick`], which `WordApp`'s dialog host calls every
//! pass). Reads and writes are ordinary file-system calls.
//!
//! What the picker can reach is what the app's process can read by path: its own folder with no
//! permission, and shared storage where "All files access" was granted (`file_picker` probes
//! each root and only offers the ones it can read). Android's own Storage Access Framework is
//! still future work — `android-activity` 0.6 exposes no `startActivityForResult`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError};

use craft::host::{FileError, PickAnswer, PickId, PickRequest, Picked, PendingPick, WriteIntent};

use crate::file_picker;

/// A pick the picker is showing, and where its answer goes.
struct Pending {
    request: PickRequest,
    /// The picker's answer: the chosen paths, empty for cancelled.
    answer: Receiver<Vec<PathBuf>>,
    /// Bytes to write at the chosen path (a `Files::save`), when the answer names one.
    bytes: Option<Vec<u8>>,
}

#[derive(Default)]
struct State {
    next: u64,
    /// Picks asked for and not answered yet, oldest first.
    pending: Vec<(PickId, Pending)>,
    /// Answers the app has not taken yet.
    answered: VecDeque<PickAnswer>,
    /// The folder each purpose was last answered in.
    folders: HashMap<String, PathBuf>,
}

/// The file service WordCraft's host uses on Android.
pub struct AndroidFiles {
    state: Mutex<State>,
}

impl AndroidFiles {
    pub fn new() -> Self {
        Self { state: Mutex::new(State::default()) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for AndroidFiles {
    fn default() -> Self {
        Self::new()
    }
}

/// The picker kind and title for a request.
fn dialog_for(request: &PickRequest) -> (file_picker::Kind, String) {
    use craft::host::PickKind;
    let (kind, fallback) = match request.kind {
        PickKind::Open => (file_picker::Kind::Open, "Open"),
        PickKind::OpenMany => (file_picker::Kind::OpenMany, "Open"),
        PickKind::Folder => (file_picker::Kind::Folder, "Choose Folder"),
        PickKind::Save => (file_picker::Kind::Save, "Save As"),
    };
    (kind, request.title.clone().unwrap_or_else(|| fallback.to_string()))
}

/// Every extension the request's filters offer, or `None` when it names none (every file listed).
fn extensions_of(request: &PickRequest) -> Option<Vec<String>> {
    let mut all: Vec<String> = request.filters.iter().flat_map(|f| f.extensions.iter().cloned()).collect();
    all.sort();
    all.dedup();
    (!all.is_empty()).then_some(all)
}

/// Write `bytes` at `path` through a temporary file in the same folder, then rename.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let tmp = path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::write(&tmp, bytes).map_err(FileError::from)?;
    std::fs::rename(&tmp, path).map_err(FileError::from)
}

impl AndroidFiles {
    /// Collect the answers that arrived since the last call.
    fn poll(state: &mut State) {
        let open = std::mem::take(&mut state.pending);
        let mut still = Vec::with_capacity(open.len());
        for (id, pending) in open {
            match pending.answer.try_recv() {
                Ok(paths) => Self::settle(state, id, pending, paths),
                Err(TryRecvError::Empty) => still.push((id, pending)),
                Err(TryRecvError::Disconnected) => Self::settle(state, id, pending, Vec::new()),
            }
        }
        state.pending = still;
    }

    /// Turn the picker's answer into the ticket's, applying the save extension and writing bytes.
    fn settle(state: &mut State, id: PickId, pending: Pending, mut paths: Vec<PathBuf>) {
        if let Some(extension) = &pending.request.suggested_extension {
            for path in &mut paths {
                if path.extension().is_none() {
                    path.set_extension(extension);
                }
            }
        }
        if let Some(first) = paths.first()
            && let Some(folder) = first.parent()
        {
            state.folders.insert(pending.request.purpose.clone(), folder.to_path_buf());
        }
        let saving = pending.request.kind == craft::host::PickKind::Save;
        let picked = match (&pending.bytes, paths.as_slice()) {
            (Some(bytes), [path, ..]) => match write_atomically(path, bytes) {
                // A Save answers `Saved`, which is what tells the app the document now lives at
                // this path (`Picked::records_file`); `Paths` would leave Save asking again.
                Ok(()) if saving => Picked::Saved { path: path.clone(), file_type: None },
                Ok(()) => Picked::Paths(paths),
                Err(e) => Picked::Failed(e.to_string()),
            },
            _ if paths.is_empty() => Picked::Cancelled,
            _ if saving => match paths.first() {
                Some(path) => Picked::Saved { path: path.clone(), file_type: None },
                None => Picked::Cancelled,
            },
            _ => Picked::Paths(paths),
        };
        state.answered.push_back(PickAnswer { id, request: pending.request, picked });
    }
}

impl craft::host::Files for AndroidFiles {
    fn pick(&self, request: PickRequest) -> PickId {
        self.queue(request, None)
    }

    fn take_answer(&self, id: PickId) -> Option<Picked> {
        let mut state = self.lock();
        Self::poll(&mut state);
        let at = state.answered.iter().position(|a| a.id == id)?;
        Some(state.answered.remove(at)?.picked)
    }

    fn forget(&self, id: PickId) {
        let mut state = self.lock();
        let before = state.pending.len();
        state.pending.retain(|(ticket, _)| *ticket != id);
        if state.pending.len() != before {
            // The service's own cancel: the picker's answer for this ticket is no longer wanted.
            file_picker::cancel();
        }
        state.answered.retain(|a| a.id != id);
    }

    fn pending_pick(&self) -> Option<PendingPick> {
        let mut state = self.lock();
        Self::poll(&mut state);
        // `sheet` is the macOS Save panel attached to its window; the egui picker is a window of
        // its own, so a close never waits for it.
        state.pending.first().map(|(_, pending)| PendingPick { request: pending.request.clone(), sheet: false })
    }

    fn read_metadata(&self, path: &Path) -> Result<(bool, u64), FileError> {
        let metadata = std::fs::metadata(path).map_err(FileError::from)?;
        Ok((metadata.is_file(), metadata.len()))
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, FileError> {
        std::fs::read(path).map_err(FileError::from)
    }

    fn write(&self, path: &Path, bytes: &[u8], _intent: WriteIntent) -> Result<bool, FileError> {
        write_atomically(path, bytes)?;
        Ok(false)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn last_folder(&self, purpose: &str) -> Option<PathBuf> {
        self.lock().folders.get(purpose).cloned()
    }

    fn save(&self, request: PickRequest, bytes: Vec<u8>) -> PickId {
        self.queue(request, Some(bytes))
    }

    fn can_pick(&self) -> bool {
        true
    }

    fn browser_saves(&self) -> bool {
        false
    }
}

impl AndroidFiles {
    fn queue(&self, request: PickRequest, bytes: Option<Vec<u8>>) -> PickId {
        let (kind, title) = dialog_for(&request);
        let mut state = self.lock();
        state.next += 1;
        let id = PickId(state.next);
        // Where the picker opens: the request's own folder, else the purpose's remembered one.
        let start = request
            .directory
            .clone()
            .or_else(|| request.default_directory.clone())
            .or_else(|| state.folders.get(&request.purpose).cloned())
            .map(|p| p.to_string_lossy().into_owned());
        let answer = file_picker::request(kind, &title, extensions_of(&request), request.file_name.clone(), start);
        state.pending.push((id, Pending { request, answer, bytes }));
        id
    }
}
