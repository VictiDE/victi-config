//! Watching the config directory and delivering whole validated values.
//!
//! The watcher observes the directory, not the file, so editors that save by
//! writing a temporary file and renaming it are seen. Bursts of events are
//! collapsed: the file is read once, after the directory has been quiet for
//! the debounce time.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::error::{ConfigError, ErrorKind};
use crate::load::{ConfigFile, load_dir};

/// How long the directory must be quiet before the file is read again.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(100);

/// What the watcher delivers.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigEvent<T> {
    /// A new valid value. The first event after start is always this (or
    /// `Failed`); later ones only when the value changed, or when the file
    /// became valid again after an error.
    Updated(T),
    /// The file is invalid. The last good value stays in force; the receiver
    /// should keep using it and show the error.
    Failed(ConfigError),
}

/// Keeps the watcher alive; dropping it stops watching.
pub struct WatchHandle {
    stop: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
    _watcher: RecommendedWatcher,
}

impl Drop for WatchHandle {
    fn drop(&mut self) {
        let _ = self.stop.send(Msg::Stop);
        // Not joined: the callback may be the one dropping the handle.
        drop(self.thread.take());
    }
}

enum Msg {
    Fs(notify::Result<notify::Event>),
    Stop,
}

/// Watches `<dir>/<T::FILE_NAME>` and calls `callback` on the watcher's own
/// thread. The directory is created if it does not exist.
pub fn watch<T: ConfigFile>(
    dir: &Path,
    callback: impl FnMut(ConfigEvent<T>) + Send + 'static,
) -> Result<WatchHandle, ConfigError> {
    watch_with(dir, DEFAULT_DEBOUNCE, callback)
}

/// Like [`watch`], with an explicit debounce time.
pub fn watch_with<T: ConfigFile>(
    dir: &Path,
    debounce: Duration,
    mut callback: impl FnMut(ConfigEvent<T>) + Send + 'static,
) -> Result<WatchHandle, ConfigError> {
    let io = |e: &dyn std::fmt::Display| ConfigError::new(dir, ErrorKind::Io, e.to_string());
    std::fs::create_dir_all(dir).map_err(|e| io(&e))?;
    let dir: PathBuf = dir.to_owned();

    let (tx, rx) = mpsc::channel::<Msg>();
    let fs_tx = tx.clone();
    let mut watcher = notify::recommended_watcher(move |ev| {
        let _ = fs_tx.send(Msg::Fs(ev));
    })
    .map_err(|e| io(&e))?;
    watcher.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| io(&e))?;

    let thread = thread::Builder::new()
        .name("victi-config-watch".into())
        .spawn(move || {
            let mut last_good: Option<T> = None;
            let mut in_error = false;
            let mut reload = |callback: &mut dyn FnMut(ConfigEvent<T>)| {
                match load_dir::<T>(&dir) {
                    Ok(v) => {
                        if in_error || last_good.as_ref() != Some(&v) {
                            last_good = Some(v.clone());
                            in_error = false;
                            callback(ConfigEvent::Updated(v));
                        }
                    }
                    Err(e) => {
                        in_error = true;
                        callback(ConfigEvent::Failed(e));
                    }
                }
            };
            reload(&mut callback);

            let mut deadline: Option<Instant> = None;
            loop {
                let msg = match deadline {
                    None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    Some(d) => rx.recv_timeout(d.saturating_duration_since(Instant::now())),
                };
                match msg {
                    Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Msg::Fs(Ok(ev))) => {
                        let relevant = ev.paths.is_empty()
                            || ev
                                .paths
                                .iter()
                                .any(|p| p.file_name().is_some_and(|n| n == T::FILE_NAME));
                        if relevant && !ev.kind.is_access() {
                            deadline = Some(Instant::now() + debounce);
                        }
                    }
                    Ok(Msg::Fs(Err(e))) => {
                        callback(ConfigEvent::Failed(ConfigError::new(
                            &dir,
                            ErrorKind::Io,
                            format!("file watcher: {e}"),
                        )));
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        deadline = None;
                        reload(&mut callback);
                    }
                }
            }
        })
        .map_err(|e| io(&e))?;

    Ok(WatchHandle { stop: tx, thread: Some(thread), _watcher: watcher })
}

/// Like [`watch`], delivering events through a channel.
pub fn watch_channel<T: ConfigFile>(
    dir: &Path,
) -> Result<(WatchHandle, Receiver<ConfigEvent<T>>), ConfigError> {
    let (tx, rx) = mpsc::channel();
    let handle = watch(dir, move |ev| {
        let _ = tx.send(ev);
    })?;
    Ok((handle, rx))
}
