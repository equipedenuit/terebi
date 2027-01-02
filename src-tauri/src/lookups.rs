//! Looking words up on the phone, where Hachidori can't run (Android's WebView
//! loads no extensions): Hoshidicts, the engine inside Hachidori, built into
//! Telly for Android (build.rs), with your dictionaries as the PC has them
//! (phone.rs gets them).
//!
//! Each dictionary is installed once, into a folder of its own on the phone,
//! and its file from the PC is deleted. Lookups read those folders from the
//! disk, so a dictionary of any size costs the phone no memory to keep. One
//! that closes Telly twice while it's being installed, or that isn't a
//! dictionary, is left out until the PC has a newer one.

use crate::backend::Backend;
use anyhow::Result;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Setting (phone): each dictionary installed, {revision, folder}, by its file's name on the PC.
const INSTALLED: &str = "phone.lookups";
/// Setting (phone): the dictionary being installed, {name, revision, times}.
const TRYING: &str = "phone.lookups.trying";
/// Setting (phone): each dictionary left out, by the revision that couldn't be installed.
const FAILED: &str = "phone.lookups.failed";
/// How often a dictionary may close Telly while it's being installed before it's left out.
const TRIES: i64 = 2;
/// Setting: the dictionaries' order the engine was opened in.
const ORDER: &str = "phone.lookups.order";

/// What the phone's lookups keep while Telly is open.
#[derive(Default)]
pub struct Lookups {
    /// Your dictionaries, open; None until they're first wanted.
    engine: Mutex<Option<engine::Engine>>,
    /// How many dictionaries are open, the one being installed, and what went wrong last.
    progress: Mutex<Progress>,
    /// Held by the one install running, and by a sync while it changes the files to install.
    installing: Mutex<()>,
}

#[derive(Default)]
struct Progress {
    count: usize,
    installing: String,
    failed: String,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the phone keeps your dictionaries installed, each in a numbered folder.
fn dir(backend: &Backend) -> PathBuf {
    backend.dirs.local.join("lookups")
}

fn map(backend: &Backend, key: &str) -> Map<String, Value> {
    backend.db.setting(key).ok().flatten().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// The dictionaries to install, by name, with their revisions. On the phone,
/// those it got from the PC; on a PC (Linux, where Hachidori can't run), the
/// .zip files in the dictionaries folder chosen in Settings.
fn wanted(backend: &Backend) -> Vec<(String, String)> {
    #[cfg(target_os = "android")]
    {
        crate::phone::dictionaries(backend)
    }
    #[cfg(not(target_os = "android"))]
    {
        on_pc(backend).into_iter().map(|(name, _, revision)| (name, revision)).collect()
    }
}

/// The dictionaries in the folder chosen in Settings, in the order lookups show them: name, size and revision.
pub fn on_pc(backend: &Backend) -> Vec<(String, u64, String)> {
    let Some(dir) = crate::own_hachidori::folder(backend) else { return Vec::new() };
    let mut list = crate::own_hachidori::archives(&dir);
    list.extend(built(&dir));
    list.sort_by_key(|(name, size, _)| crate::own_hachidori::install_order(name, *size));
    // order.txt in the folder, one dictionary per line, puts them in your order; the rest follow.
    let text = std::fs::read_to_string(dir.join("order.txt")).unwrap_or_default();
    let order: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let place = |name: &str| order.iter().position(|o| *o == name || *o == name.trim_end_matches(".zip")).unwrap_or(order.len());
    list.sort_by_key(|(name, _, _)| place(name));
    list
}

/// How a dictionary is doing here: "installed", "installing", "failed", or "waiting" to be installed.
pub fn state_of(backend: &Backend, name: &str, revision: &str) -> &'static str {
    if map(backend, INSTALLED).get(name).is_some_and(|d| d["revision"] == revision) {
        "installed"
    } else if map(backend, FAILED).get(name).and_then(Value::as_str) == Some(revision) {
        "failed"
    } else if lock(&backend.lookups.progress).installing == name {
        "installing"
    } else {
        "waiting"
    }
}

/// Each dictionary in `dir` that Hoshidicts already built (a folder with a
/// `.hoshidicts_*` stamp, such as one copied out of Hachidori): its name, size
/// and revision. These are opened where they are, not imported.
fn built(dir: &Path) -> Vec<(String, u64, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let stamped = std::fs::read_dir(&path).into_iter().flatten().flatten().any(|f| f.file_name().to_string_lossy().starts_with(".hoshidicts_"));
        if !path.is_dir() || !stamped {
            continue;
        }
        let meta = std::fs::metadata(path.join("index.json")).ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        out.push((entry.file_name().to_string_lossy().into_owned(), size, format!("built:{size}:{modified}")));
    }
    out
}

/// Where a dictionary's .zip is.
fn source(backend: &Backend, name: &str) -> PathBuf {
    #[cfg(target_os = "android")]
    {
        crate::phone::dictionaries_dir(backend).join(name)
    }
    #[cfg(not(target_os = "android"))]
    {
        crate::own_hachidori::folder(backend).unwrap_or_default().join(name)
    }
}

/// Lets go of a dictionary's .zip once it's installed. The phone's copy is
/// deleted; a PC's own file is left alone.
fn done_with(file: &Path) {
    if cfg!(target_os = "android") {
        let _ = std::fs::remove_file(file);
    }
}

/// Forgets a dictionary, so it's installed again: on the phone, at the next sync.
fn forget(backend: &Backend, name: &str) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        crate::phone::forget_dictionary(backend, name)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (backend, name);
        Ok(())
    }
}

/// Holds off installing while a sync changes the files the PC sent, and waits for an install that's running.
pub fn hold(backend: &Backend) -> std::sync::MutexGuard<'_, ()> {
    lock(&backend.lookups.installing)
}

/// Installs the dictionaries the phone got that it hasn't installed, in the
/// background: as Telly opens, and after each sync.
pub fn start(backend: Arc<Backend>) {
    std::thread::spawn(move || {
        let _one = hold(&backend);
        if let Err(e) = install(&backend) {
            lock(&backend.lookups.progress).failed = format!("{e:#}");
        }
        lock(&backend.lookups.progress).installing.clear();
    });
}

/// The numbered folder a dictionary's `folder` ("3/JMdict") is in.
fn slot(folder: &str) -> &str {
    folder.split('/').next().unwrap_or_default()
}

fn install(backend: &Backend) -> Result<()> {
    let dir = dir(backend);
    std::fs::create_dir_all(&dir)?;
    let wanted = wanted(backend);
    let mut installed = map(backend, INSTALLED);
    // A new order (order.txt) opens the dictionaries again, in it.
    let names = Value::from(wanted.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
    let reordered = backend.db.setting(ORDER)?.as_ref() != Some(&names);
    backend.db.set_setting(ORDER, &names)?;
    let mut failed = map(backend, FAILED);
    let mut said = String::new();

    // One that was being installed when Telly closed is tried again, then left out.
    let trying = backend.db.setting(TRYING)?.unwrap_or(Value::Null);
    let tried = |name: &str, revision: &str| if trying["name"] == name && trying["revision"] == revision { trying["times"].as_i64().unwrap_or(0) } else { 0 };
    if let (Some(name), Some(revision)) = (trying["name"].as_str(), trying["revision"].as_str()) {
        if tried(name, revision) >= TRIES {
            failed.insert(name.to_string(), json!(revision));
            said = format!("{name} closed Terebi each time it was being installed, so it’s left out.");
        }
    }

    // Those the PC no longer has are let go, with any folder a stopped install left.
    let had = installed.len();
    installed.retain(|name, _| wanted.iter().any(|(n, _)| n == name));
    failed.retain(|name, revision| wanted.iter().any(|(n, r)| n == name && revision == r.as_str()));
    let mut changed = installed.len() != had || reordered;
    sweep(&dir, &installed);

    for (name, revision) in &wanted {
        let file = source(backend, name);
        if installed.get(name).is_some_and(|d| d["revision"] == revision.as_str()) || failed.get(name).and_then(Value::as_str) == Some(revision) {
            done_with(&file);
            continue;
        }
        // One Hoshidicts already built is opened where it is (its folder, as a full path).
        if file.is_dir() {
            if engine::Engine::open(std::slice::from_ref(&file)).1 == [true] {
                installed.insert(name.clone(), json!({ "revision": revision, "folder": file.to_string_lossy() }));
                changed = true;
            } else {
                failed.insert(name.clone(), json!(revision));
                said = format!("{name} couldn’t be opened: this Terebi reads another version of Hoshidicts’ dictionaries.");
            }
            continue;
        }
        if !file.is_file() {
            // Its file went before it was installed: the next sync gets it again.
            forget(backend, name)?;
            continue;
        }
        lock(&backend.lookups.progress).installing = name.clone();
        backend.db.set_setting(TRYING, &json!({ "name": name, "revision": revision, "times": tried(name, revision) + 1 }))?;
        let number = (1..).map(|n: u32| n.to_string()).find(|n| !dir.join(n).exists()).expect("a free folder");
        let made = engine::import(&file, &dir.join(&number)).and_then(|title| {
            let folder = format!("{number}/{title}");
            if engine::Engine::open(&[dir.join(&folder)]).1 == [true] {
                Ok(folder)
            } else {
                Err(anyhow::anyhow!("it has nothing a lookup can read"))
            }
        });
        match made {
            Ok(folder) => {
                installed.insert(name.clone(), json!({ "revision": revision, "folder": folder }));
                changed = true;
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(dir.join(&number));
                failed.insert(name.clone(), json!(revision));
                said = format!("{name} couldn’t be installed: {e:#}");
            }
        }
        backend.db.set_setting(INSTALLED, &Value::Object(installed.clone()))?;
        backend.db.set_setting(FAILED, &Value::Object(failed.clone()))?;
        backend.db.set_setting(TRYING, &Value::Null)?;
        done_with(&file);
    }
    backend.db.set_setting(INSTALLED, &Value::Object(installed))?;
    backend.db.set_setting(FAILED, &Value::Object(failed))?;
    backend.db.set_setting(TRYING, &Value::Null)?;
    lock(&backend.lookups.progress).failed = said;

    let mut engine = lock(&backend.lookups.engine);
    if changed || engine.is_none() {
        // The old ones are closed first: an older copy's folder may be about to go.
        *engine = None;
        *engine = Some(open(backend)?);
        sweep(&dir, &map(backend, INSTALLED));
    }
    Ok(())
}

/// Deletes every folder in `dir` that isn't an installed dictionary's: an older copy's, or a stopped install's.
fn sweep(dir: &Path, installed: &Map<String, Value>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !installed.values().any(|d| slot(d["folder"].as_str().unwrap_or_default()) == name) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Opens every dictionary installed, in the order lookups show them.
fn open(backend: &Backend) -> Result<engine::Engine> {
    let dir = dir(backend);
    let mut installed = map(backend, INSTALLED);
    let names: Vec<String> = wanted(backend).into_iter().map(|(name, _)| name).filter(|name| installed.contains_key(name)).collect();
    let folders: Vec<PathBuf> = names.iter().map(|name| dir.join(installed[name]["folder"].as_str().unwrap_or_default())).collect();
    let (engine, opened) = engine::Engine::open(&folders);
    // One this Telly can't read (an older Telly installed it) is got from the PC again at the next sync.
    for (name, _) in names.iter().zip(&opened).filter(|(_, opened)| !**opened) {
        installed.remove(name);
        forget(backend, name)?;
    }
    backend.db.set_setting(INSTALLED, &Value::Object(installed))?;
    lock(&backend.lookups.progress).count = opened.iter().filter(|o| **o).count();
    Ok(engine)
}

/// How Terebi's own dictionaries are: how many there are, how many are
/// installed, the one being installed, and those left out.
pub fn report(backend: &Backend) -> (usize, usize, String, Vec<String>) {
    let (wanted, installed, failed) = (wanted(backend), map(backend, INSTALLED), map(backend, FAILED));
    let done = wanted.iter().filter(|(name, revision)| installed.get(name).is_some_and(|d| d["revision"] == revision.as_str())).count();
    let left_out = wanted.iter().filter(|(name, revision)| failed.get(name).and_then(Value::as_str) == Some(revision)).map(|(name, _)| name.clone()).collect();
    (wanted.len(), done, lock(&backend.lookups.progress).installing.clone(), left_out)
}

/// The words `text` starts with, the longest first, each with what your
/// dictionaries say of it, how common it is, its pitch and the inflections
/// undone to find it; your dictionaries' own styles; and how their installing
/// is going: {found, styles, count, installing, failed}.
pub fn look_up(backend: &Backend, text: &str, max: usize) -> Result<Value> {
    let (found, styles) = if text.trim().is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let mut engine = lock(&backend.lookups.engine);
        if engine.is_none() {
            *engine = Some(open(backend)?);
        }
        let engine = engine.as_ref().expect("opened above");
        (engine.look_up(text, max)?, engine.styles())
    };
    let progress = lock(&backend.lookups.progress);
    Ok(json!({ "found": found, "styles": styles, "count": progress.count, "installing": progress.installing, "failed": progress.failed }))
}

/// Hoshidicts itself, through its C interface (vendor/hoshidicts/include/hoshidicts_c.h).
#[cfg(telly_lookups)]
mod engine {
    use anyhow::{anyhow, Result};
    use serde_json::{json, Value};
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::path::{Path, PathBuf};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Str {
        ptr: *const c_char,
        len: usize,
    }

    #[repr(C)]
    struct Glossary {
        dict_name: Str,
        glossary: Str,
        definition_tags: Str,
        term_tags: Str,
    }

    #[repr(C)]
    struct Frequency {
        value: i32,
        display_value: Str,
    }

    #[repr(C)]
    struct FrequencyEntry {
        dict_name: Str,
        frequencies: *const Frequency,
        frequencies_count: usize,
    }

    #[repr(C)]
    struct Pitch {
        position: i32,
        pattern: Str,
        nasal: *const i32,
        nasal_count: usize,
        devoice: *const i32,
        devoice_count: usize,
    }

    #[repr(C)]
    struct PitchEntry {
        dict_name: Str,
        pitches: *const Pitch,
        pitches_count: usize,
        transcriptions: *const Str,
        transcriptions_count: usize,
    }

    #[repr(C)]
    struct Term {
        expression: Str,
        reading: Str,
        rules: Str,
        score: f64,
        glossaries: *const Glossary,
        glossaries_count: usize,
        frequencies: *const FrequencyEntry,
        frequencies_count: usize,
        pitches: *const PitchEntry,
        pitches_count: usize,
    }

    /// One inflection undone on the way from the text to the word.
    #[repr(C)]
    struct Step {
        name: Str,
        description: Str,
    }

    #[repr(C)]
    struct Found {
        matched: Str,
        deinflected: Str,
        trace: *const Step,
        trace_count: usize,
        term: Term,
        preprocessor_steps: i32,
    }

    #[repr(C)]
    struct Style {
        dict_name: Str,
        styles: Str,
    }

    unsafe extern "C" {
        fn hd_import(source_path: *const c_char, output_dir: *const c_char, low_ram: c_int) -> *mut c_void;
        fn hd_import_result_free(r: *mut c_void);
        fn hd_import_result_success(r: *const c_void) -> c_int;
        fn hd_import_result_title(r: *const c_void) -> *const c_char;
        fn hd_import_result_error(r: *const c_void) -> *const c_char;
        fn hd_query_new() -> *mut c_void;
        fn hd_query_free(q: *mut c_void);
        fn hd_query_add_term_dict(q: *mut c_void, path: *const c_char) -> c_int;
        fn hd_query_add_freq_dict(q: *mut c_void, path: *const c_char) -> c_int;
        fn hd_query_add_pitch_dict(q: *mut c_void, path: *const c_char) -> c_int;
        fn hd_query_add_kanji_dict(q: *mut c_void, path: *const c_char) -> c_int;
        fn hd_query_max_long_key_length(q: *const c_void) -> usize;
        fn hd_query_get_styles(q: *const c_void, out: *mut *const Style, count: *mut usize) -> *mut c_void;
        fn hd_styles_free(s: *mut c_void);
        fn hd_languages_new() -> *mut c_void;
        fn hd_languages_free(languages: *mut c_void);
        fn hd_lookup_new_with_languages(q: *mut c_void, languages: *const c_void) -> *mut c_void;
        fn hd_lookup_free(l: *mut c_void);
        fn hd_lookup_run(l: *const c_void, text: *const c_char, max_results: c_int, scan_length: usize, out: *mut *const Found, count: *mut usize) -> *mut c_void;
        fn hd_lookup_results_free(r: *mut c_void);
    }

    fn c_path(path: &Path) -> Result<CString> {
        CString::new(path.to_string_lossy().as_bytes()).map_err(|_| anyhow!("{} can't be a path here", path.display()))
    }

    /// What Hoshidicts gives as a start and a count, as a slice.
    ///
    /// SAFETY: `start` points at `count` values that outlive the slice's use, or `count` is 0.
    unsafe fn list<'a, T>(start: *const T, count: usize) -> &'a [T] {
        if start.is_null() || count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(start, count) }
        }
    }

    fn text(s: Str) -> String {
        if s.ptr.is_null() || s.len == 0 {
            return String::new();
        }
        // SAFETY: Hoshidicts gives a string as its start and length, alive until its results are freed.
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(s.ptr.cast::<u8>(), s.len) }).into_owned()
    }

    /// Installs the dictionary in `file` under `into`, and says the folder it made there (the dictionary's title).
    pub fn import(file: &Path, into: &Path) -> Result<String> {
        std::fs::create_dir_all(into)?;
        let (file, into) = (c_path(file)?, c_path(into)?);
        // SAFETY: both paths are NUL-terminated and outlive the call; the result is freed once, below.
        unsafe {
            let result = hd_import(file.as_ptr(), into.as_ptr(), 1);
            if result.is_null() {
                return Err(anyhow!("the dictionary engine failed"));
            }
            let said = |s: *const c_char| CStr::from_ptr(s).to_string_lossy().into_owned();
            let made = if hd_import_result_success(result) != 0 { Ok(said(hd_import_result_title(result))) } else { Err(anyhow!("{}", said(hd_import_result_error(result)))) };
            hd_import_result_free(result);
            made
        }
    }

    /// Your dictionaries, open for lookups.
    pub struct Engine {
        query: *mut c_void,
        languages: *mut c_void,
        lookup: *mut c_void,
    }

    // SAFETY: the engine has no thread of its own and is only used behind Lookups' lock.
    unsafe impl Send for Engine {}

    impl Engine {
        /// Opens the dictionaries in `folders`, in that order, and says which of them opened.
        pub fn open(folders: &[PathBuf]) -> (Self, Vec<bool>) {
            // SAFETY: the query and the languages outlive the lookup made from them (see Drop), and each path is NUL-terminated.
            unsafe {
                let query = hd_query_new();
                let opened = folders
                    .iter()
                    .map(|folder| {
                        let Ok(path) = c_path(folder) else { return false };
                        // A dictionary holds one or more of these, and each that it holds is added.
                        [hd_query_add_term_dict, hd_query_add_freq_dict, hd_query_add_pitch_dict, hd_query_add_kanji_dict].iter().fold(false, |any, add| add(query, path.as_ptr()) == 0 || any)
                    })
                    .collect();
                let languages = hd_languages_new();
                let lookup = hd_lookup_new_with_languages(query, languages);
                (Self { query, languages, lookup }, opened)
            }
        }

        /// The words `text` starts with, the longest first.
        pub fn look_up(&self, text_: &str, max: usize) -> Result<Vec<Value>> {
            let asked = CString::new(text_.replace('\0', ""))?;
            let mut found: *const Found = std::ptr::null();
            let mut count = 0usize;
            // SAFETY: `found` points at `count` results that live until hd_lookup_results_free.
            unsafe {
                if self.lookup.is_null() {
                    return Err(anyhow!("the dictionary engine didn’t start"));
                }
                // As Hachidori asks: far enough to reach the longest word your dictionaries have.
                let scan = 16.max(hd_query_max_long_key_length(self.query) + 8);
                let results = hd_lookup_run(self.lookup, asked.as_ptr(), max as c_int, scan, &mut found, &mut count);
                if results.is_null() {
                    return Err(anyhow!("the dictionary engine failed"));
                }
                let words = list(found, count)
                    .iter()
                    .map(|f| {
                        let glossaries: Vec<Value> = list(f.term.glossaries, f.term.glossaries_count)
                            .iter()
                            .map(|g| json!({ "dictionary": text(g.dict_name), "glossary": text(g.glossary), "definitionTags": text(g.definition_tags), "termTags": text(g.term_tags) }))
                            .collect();
                        let frequencies: Vec<Value> = list(f.term.frequencies, f.term.frequencies_count)
                            .iter()
                            .map(|e| {
                                let of: Vec<Value> = list(e.frequencies, e.frequencies_count).iter().map(|v| json!({ "value": v.value, "displayValue": text(v.display_value) })).collect();
                                json!({ "dictionary": text(e.dict_name), "frequencies": of })
                            })
                            .collect();
                        let pitches: Vec<Value> = list(f.term.pitches, f.term.pitches_count)
                            .iter()
                            .map(|e| {
                                let of: Vec<Value> = list(e.pitches, e.pitches_count)
                                    .iter()
                                    .map(|p| json!({ "position": p.position, "pattern": text(p.pattern), "nasal": list(p.nasal, p.nasal_count), "devoice": list(p.devoice, p.devoice_count) }))
                                    .collect();
                                json!({ "dictionary": text(e.dict_name), "pitches": of })
                            })
                            .collect();
                        let process: Vec<Value> = list(f.trace, f.trace_count).iter().map(|s| json!({ "name": text(s.name), "description": text(s.description) })).collect();
                        json!({
                            "matched": text(f.matched),
                            "deinflected": text(f.deinflected),
                            "process": process,
                            "term": {
                                "expression": text(f.term.expression),
                                "reading": text(f.term.reading),
                                "rules": text(f.term.rules),
                                "glossaries": glossaries,
                                "frequencies": frequencies,
                                "pitches": pitches,
                            },
                        })
                    })
                    .collect();
                hd_lookup_results_free(results);
                Ok(words)
            }
        }

        /// Each dictionary's own CSS for its entries, [{dictionary, styles}].
        pub fn styles(&self) -> Vec<Value> {
            let mut styles: *const Style = std::ptr::null();
            let mut count = 0usize;
            // SAFETY: `styles` points at `count` styles that live until hd_styles_free.
            unsafe {
                let held = hd_query_get_styles(self.query, &mut styles, &mut count);
                if held.is_null() {
                    return Vec::new();
                }
                let all = list(styles, count).iter().map(|s| json!({ "dictionary": text(s.dict_name), "styles": text(s.styles) })).collect();
                hd_styles_free(held);
                all
            }
        }
    }

    impl Drop for Engine {
        fn drop(&mut self) {
            // SAFETY: each was made by Hoshidicts in `open` and is freed once, the lookup before what it reads.
            unsafe {
                if !self.lookup.is_null() {
                    hd_lookup_free(self.lookup);
                }
                hd_languages_free(self.languages);
                hd_query_free(self.query);
            }
        }
    }
}

/// Telly on a PC has Hachidori, and is built without Hoshidicts.
#[cfg(not(telly_lookups))]
mod engine {
    use anyhow::{anyhow, Result};
    use serde_json::Value;
    use std::path::{Path, PathBuf};

    pub fn import(_file: &Path, _into: &Path) -> Result<String> {
        Err(anyhow!("this Terebi was built without its dictionary engine"))
    }

    pub struct Engine;

    impl Engine {
        pub fn open(folders: &[PathBuf]) -> (Self, Vec<bool>) {
            (Self, vec![false; folders.len()])
        }

        pub fn look_up(&self, _text: &str, _max: usize) -> Result<Vec<Value>> {
            Ok(Vec::new())
        }

        pub fn styles(&self) -> Vec<Value> {
            Vec::new()
        }
    }
}

#[cfg(all(test, telly_lookups))]
mod tests {
    use super::*;
    use crate::backend::Dirs;
    use std::io::Write;

    /// A small Yomitan dictionary in `file`.
    fn dictionary(file: &Path, title: &str, terms: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(file).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("index.json", options).unwrap();
        zip.write_all(format!(r#"{{"title":"{title}","format":3,"revision":"1"}}"#).as_bytes()).unwrap();
        zip.start_file("term_bank_1.json", options).unwrap();
        zip.write_all(terms.as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    /// A Telly on a PC whose dictionaries folder is the one the tests write to.
    fn pc(name: &str) -> (Backend, PathBuf) {
        let dir = std::env::temp_dir().join(format!("telly-lookups-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let backend = Backend::open(Dirs { local: dir.clone(), roaming: dir.clone() }).unwrap();
        let folder = crate::phone::dictionaries_dir(&backend);
        std::fs::create_dir_all(&folder).unwrap();
        backend.db.set_setting(crate::own_hachidori::FOLDER, &json!(folder.to_string_lossy())).unwrap();
        (backend, dir)
    }

    const EAT: &str = r#"[["食べる","たべる","","v1",0,["to eat"],1,""]]"#;

    #[test]
    fn a_dictionary_is_installed_once_and_looked_up_from_its_folder() {
        let (backend, dir) = pc("install");
        let file = crate::phone::dictionaries_dir(&backend).join("Words.zip");
        dictionary(&file, "Words", EAT);
        install(&backend).unwrap();
        // The file in your folder stays yours.
        assert!(file.exists());
        let said = look_up(&backend, "食べなかった", 6).unwrap();
        assert_eq!(said["count"], 1);
        assert_eq!(said["found"][0]["matched"], "食べなかった");
        assert_eq!(said["found"][0]["term"]["expression"], "食べる");
        assert_eq!(said["found"][0]["term"]["reading"], "たべる");
        assert_eq!(said["found"][0]["term"]["glossaries"][0]["dictionary"], "Words");
        assert!(said["found"][0]["term"]["glossaries"][0]["glossary"].as_str().unwrap().contains("to eat"));
        // What the popup shows beside the definitions: the word's kind, and the inflections undone.
        assert_eq!(said["found"][0]["term"]["rules"], "v1");
        let undone: Vec<&str> = said["found"][0]["process"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert!(undone.contains(&"negative"), "{undone:?}");
        // Nothing is installed twice, and a Telly opened again reads the same folder.
        install(&backend).unwrap();
        *lock(&backend.lookups.engine) = None;
        assert_eq!(look_up(&backend, "食べる", 6).unwrap()["found"][0]["term"]["expression"], "食べる");
        assert_eq!(std::fs::read_dir(super::dir(&backend)).unwrap().count(), 1);
        drop(backend);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_copy_takes_the_older_ones_place_and_one_you_removed_goes() {
        let (backend, dir) = pc("newer");
        let file = crate::phone::dictionaries_dir(&backend).join("Words.zip");
        dictionary(&file, "Words", EAT);
        install(&backend).unwrap();
        dictionary(&file, "Words", r#"[["飲む","のむ","","v5",0,["to drink something"],1,""]]"#);
        install(&backend).unwrap();
        assert!(look_up(&backend, "食べる", 6).unwrap()["found"].as_array().unwrap().is_empty());
        assert_eq!(look_up(&backend, "飲んだ", 6).unwrap()["found"][0]["term"]["expression"], "飲む");
        assert_eq!(std::fs::read_dir(super::dir(&backend)).unwrap().count(), 1);
        std::fs::remove_file(&file).unwrap();
        install(&backend).unwrap();
        assert_eq!(look_up(&backend, "飲んだ", 6).unwrap()["count"], 0);
        assert_eq!(std::fs::read_dir(super::dir(&backend)).unwrap().count(), 0);
        drop(backend);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_cant_be_installed_is_left_out_and_said() {
        let (backend, dir) = pc("left-out");
        let dictionaries = crate::phone::dictionaries_dir(&backend);
        std::fs::write(dictionaries.join("Not one.zip"), b"not a dictionary").unwrap();
        dictionary(&dictionaries.join("Closes.zip"), "Closes", EAT);
        dictionary(&dictionaries.join("Words.zip"), "Words", EAT);
        // Telly closed twice with this one being installed.
        let (_, revision) = wanted(&backend).into_iter().find(|(name, _)| name == "Closes.zip").unwrap();
        backend.db.set_setting(TRYING, &json!({ "name": "Closes.zip", "revision": revision, "times": 2 })).unwrap();
        install(&backend).unwrap();
        let said = look_up(&backend, "食べる", 6).unwrap();
        assert_eq!(said["count"], 1);
        assert_eq!(said["found"][0]["term"]["glossaries"].as_array().unwrap().len(), 1);
        assert!(said["failed"].as_str().unwrap().starts_with("Not one.zip couldn’t be installed"), "{said}");
        assert_eq!(map(&backend, FAILED).len(), 2);
        // Neither is tried again until there's a newer one.
        install(&backend).unwrap();
        assert_eq!(look_up(&backend, "食べる", 6).unwrap()["count"], 1);
        dictionary(&dictionaries.join("Closes.zip"), "Closes", r#"[["食べる","たべる","","v1",0,["to eat a meal"],1,""]]"#);
        install(&backend).unwrap();
        assert_eq!(look_up(&backend, "食べる", 6).unwrap()["count"], 2);
        drop(backend);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
