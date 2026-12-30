//! How the images are sent ([`Way`]), the files made for them
//! ([`cache_dir`], [`cached_png`]), and the sending of those sent once
//! ([`Queue`], [`send`]).

use crate::Info;
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

/// What the terminal is given of an image: its data, or the path of
/// its file
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Data,
    File,
}

/// How the images are sent
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Way {
    pub form: Form,
    /// Not in the text, but kept to be sent once (see [`crate::Image`])
    pub once: bool,
    /// Those sent once go through tmux (see [`crate::tmux::pass`])
    pub tmux: bool,
    /// Where the PNG of another type is made, to be sent by its path
    pub cache: Option<PathBuf>,
    /// The PNGs made of the images, to be sent again
    pub pngs: Pngs,
}

/// The file of an image, its time, and the most pixels wide
type PngKey = (PathBuf, Option<SystemTime>, u32);

/// The PNGs by their keys: none for an image which is not read
type PngMap = HashMap<PngKey, Option<Arc<Vec<u8>>>>;

/// The PNG made of each image, by the file, its time and the most
/// pixels wide, kept to be sent again: an image is read and reduced
/// once.  The copies are of the same.
#[derive(Clone, Default)]
pub struct Pngs(Arc<Mutex<PngMap>>);

impl std::fmt::Debug for Pngs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pngs({})", self.lock().len())
    }
}

impl PartialEq for Pngs {
    fn eq(&self, other: &Pngs) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || {
            let (a, b) = (self.lock(), other.lock());
            a.len() == b.len() && a.keys().all(|k| b.contains_key(k))
        }
    }
}

impl Eq for Pngs {}

impl Pngs {
    fn lock(&self) -> std::sync::MutexGuard<'_, PngMap> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The PNG of the file not wider than `max`: the one kept, or the one
    /// `make` makes, kept then
    pub fn get(
        &self,
        path: &Path,
        max: u32,
        make: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<Arc<Vec<u8>>> {
        let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let key = (path.to_path_buf(), time, max);
        if let Some(png) = self.lock().get(&key) {
            return png.clone();
        }
        let png = make().map(Arc::new);
        self.lock().insert(key, png.clone());
        png
    }
}

/// The images to be sent once, kept by those who make the rows: the
/// copies are of the same
#[derive(Clone, Debug, Default)]
pub struct Queue(Arc<Mutex<Vec<String>>>);

impl PartialEq for Queue {
    fn eq(&self, other: &Queue) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.lock() == *other.lock()
    }
}

impl Eq for Queue {}

impl Queue {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn push(&self, s: String) {
        self.lock().push(s);
    }

    /// Those kept, which are kept no more
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.lock())
    }
}

/// The directory NAME-UID in `base`, made for the user alone: none when
/// it is not a directory of the user
pub fn cache_dir(base: &Path, name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    // SAFETY: geteuid has no failure
    let uid = unsafe { libc::geteuid() };
    let dir = base.join(format!("{name}-{uid}"));
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    let m = std::fs::symlink_metadata(&dir).ok()?;
    if !m.is_dir() || m.uid() != uid {
        return None;
    }
    if m.mode() & 0o077 != 0 {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m.mode() & 0o700)).ok()?;
    }
    Some(dir)
}

/// A PNG of the image of `path`, not wider than `max_width`, in `cache`:
/// made only when it is not there
pub fn cached_png(cache: &Path, path: &Path, info: &Info, max_width: u32) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let path = std::fs::canonicalize(path).ok()?;
    let m = std::fs::metadata(&path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&path, m.len(), m.modified().ok(), max_width).hash(&mut h);
    let name = cache.join(format!("{:016x}.png", h.finish()));
    if name.is_file() {
        return Some(name);
    }
    let data = crate::png(&path, info, max_width)?;
    // whole, or not there: the terminal may read it at any time
    let tmp = cache.join(format!(".{:016x}.{}", h.finish(), std::process::id()));
    std::fs::write(&tmp, data).ok()?;
    std::fs::rename(&tmp, &name).ok().or_else(|| {
        let _ = std::fs::remove_file(&tmp);
        None
    })?;
    Some(name)
}

/// Sends what is kept, all at once, through tmux when `tmux` is true
pub fn send(out: &mut impl Write, sends: &[String], tmux: bool) -> io::Result<()> {
    let all = sends.concat();
    let all = if tmux { crate::tmux::pass(&all) } else { all };
    out.write_all(all.as_bytes())?;
    out.flush()
}
