//! The list of dictionaries in Settings, where Terebi looks words up itself
//! (lookups.rs): adding a .zip, changing the order and removing one.
//!
//! The files are in the dictionaries folder of the PC, and the order is in its
//! order.txt. The phone asks the PC for the same (phone.rs `PC_COMMANDS`), then
//! gets what changed with its next sync. A file comes in parts, as base64, so
//! that a large one is never whole in memory and crosses to the PC as any
//! other question does.

use crate::backend::Backend;
use crate::{lookups, own_hachidori};
use anyhow::{anyhow, Context, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A file that stopped coming is let go of after this long.
const STALE: Duration = Duration::from_secs(24 * 3600);

/// The dictionaries in the order lookups show them: {own, folder, list: [{name, size, revision, file, state}]}.
/// `own` is whether Terebi looks words up itself, `file` whether there's a .zip (the phone gets only those).
pub fn list(backend: &Backend) -> Value {
    let list: Vec<Value> = lookups::on_pc(backend)
        .into_iter()
        .map(|(name, size, revision)| {
            let state = lookups::state_of(backend, &name, &revision);
            json!({ "file": name.to_lowercase().ends_with(".zip"), "name": name, "size": size, "revision": revision, "state": state })
        })
        .collect();
    let folder = own_hachidori::folder(backend).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    json!({ "own": cfg!(telly_lookups), "folder": folder, "list": list })
}

/// A name a file can have in any folder, ending in .zip: a phone may say "document:12" or nothing useful.
fn file_name(name: &str) -> Result<String> {
    let clean: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let clean = clean.trim_start_matches(['.', ' ']).trim_end();
    let stem = if clean.to_lowercase().ends_with(".zip") { &clean[..clean.len() - 4] } else { clean };
    let stem = stem.trim().replace("..", ".");
    // 255 bytes at most for a file's name, with ".zip.part".
    if stem.is_empty() || stem.len() > 240 {
        return Err(anyhow!("The file name cannot be used. Rename the file and try again."));
    }
    Ok(format!("{stem}.zip"))
}

/// Takes in the part of a dictionary that starts at `offset`. The last one
/// puts the file in the folder, and it's installed.
pub fn add(backend: &Arc<Backend>, name: &str, offset: u64, size: u64, data: &str) -> Result<Value> {
    let name = file_name(name)?;
    let dir = match own_hachidori::folder(backend) {
        Some(dir) => dir,
        None => {
            let dir = backend.dirs.local.join("hachidori-dictionaries");
            backend.db.set_setting(own_hachidori::FOLDER, &json!(dir.to_string_lossy()))?;
            dir
        }
    };
    std::fs::create_dir_all(&dir).context("The dictionaries folder cannot be created")?;
    if offset == 0 {
        clear_stale(&dir);
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).context("The file did not arrive whole")?;
    let part = dir.join(format!("{name}.part"));
    let mut file = std::fs::File::options().create(true).truncate(false).write(true).open(&part).context("The dictionaries folder cannot be written to")?;
    // A part sent again (its answer was lost) takes the place of the first.
    if file.metadata()?.len() < offset {
        return Err(anyhow!("The file did not arrive whole. Import it again."));
    }
    file.set_len(offset)?;
    file.seek(SeekFrom::Start(offset))?;
    if let Err(e) = file.write_all(&bytes) {
        let _ = std::fs::remove_file(&part);
        return Err(anyhow!("The dictionary cannot be saved: {e}"));
    }
    drop(file);
    let have = offset + bytes.len() as u64;
    if have < size {
        return Ok(json!({ "name": name, "done": false }));
    }
    if let Err(e) = check(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, dir.join(&name))?;
    lookups::start(backend.clone());
    Ok(json!({ "name": name, "done": true }))
}

/// Whether a file is a Yomitan dictionary: a .zip with an index.json that gives its title.
fn check(file: &Path) -> Result<()> {
    let wrong = || anyhow!("This file is not a Yomitan dictionary.");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file)?).map_err(|_| wrong())?;
    let mut text = Vec::new();
    zip.by_name("index.json").map_err(|_| wrong())?.take(16 * 1024 * 1024).read_to_end(&mut text).map_err(|_| wrong())?;
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
    let index: Value = serde_json::from_slice(text).map_err(|_| wrong())?;
    if index["title"].as_str().is_none_or(|t| t.trim().is_empty()) {
        return Err(wrong());
    }
    Ok(())
}

fn clear_stale(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age > STALE);
        if old && entry.file_name().to_string_lossy().to_lowercase().ends_with(".zip.part") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn folder(backend: &Backend) -> Result<PathBuf> {
    own_hachidori::folder(backend).ok_or_else(|| anyhow!("No dictionaries folder is selected."))
}

/// Writes the order in order.txt, below the comments it starts with.
fn write_order(dir: &Path, names: &[String]) -> Result<()> {
    let file = dir.join("order.txt");
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<&str> = before.lines().take_while(|l| l.trim().is_empty() || l.trim().starts_with('#')).collect();
    lines.extend(names.iter().map(|n| n.trim_end_matches(".zip")));
    let new = dir.join("order.txt.new");
    std::fs::write(&new, lines.join("\n") + "\n").context("The dictionaries folder cannot be written to")?;
    Ok(std::fs::rename(new, file)?)
}

/// Puts the dictionaries in the order of `names`. One it doesn't name (just added) goes last.
pub fn order(backend: &Arc<Backend>, names: &[String]) -> Result<Value> {
    let have: Vec<String> = lookups::on_pc(backend).into_iter().map(|(name, _, _)| name).collect();
    let mut wanted: Vec<String> = Vec::new();
    for name in names.iter().chain(&have) {
        if have.contains(name) && !wanted.contains(name) {
            wanted.push(name.clone());
        }
    }
    write_order(&folder(backend)?, &wanted)?;
    lookups::start(backend.clone());
    Ok(list(backend))
}

/// Deletes a dictionary's .zip from the folder; its installed copy goes with it.
pub fn remove(backend: &Arc<Backend>, name: &str) -> Result<Value> {
    if !name.to_lowercase().ends_with(".zip") {
        return Err(anyhow!("Only .zip dictionaries can be removed here."));
    }
    let file = own_hachidori::dictionary_file(backend, name)?;
    let names: Vec<String> = lookups::on_pc(backend).into_iter().map(|(n, _, _)| n).filter(|n| n != name).collect();
    std::fs::remove_file(file).context("The dictionary cannot be deleted")?;
    let dir = folder(backend)?;
    if dir.join("order.txt").is_file() {
        write_order(&dir, &names)?;
    }
    lookups::start(backend.clone());
    Ok(list(backend))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn send(backend: &Arc<Backend>, name: &str, bytes: &[u8]) -> Result<Value> {
        let mut answer = Value::Null;
        for (i, part) in bytes.chunks(50).enumerate() {
            let data = base64::engine::general_purpose::STANDARD.encode(part);
            // Each part is sent twice: the phone does when an answer is lost.
            if (i + 1) * 50 < bytes.len() {
                add(backend, name, i as u64 * 50, bytes.len() as u64, &data)?;
            }
            answer = add(backend, name, i as u64 * 50, bytes.len() as u64, &data)?;
        }
        Ok(answer)
    }

    #[test]
    fn dictionaries_are_added_ordered_and_removed() {
        let dir = std::env::temp_dir().join(format!("telly-dictionaries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let backend = Arc::new(Backend::open(crate::backend::Dirs { local: dir.clone(), roaming: dir.clone() }).unwrap());
        let folder = dir.join("dicts");
        backend.db.set_setting(own_hachidori::FOLDER, &json!(folder.to_string_lossy())).unwrap();
        let good = zip_of(&[("index.json", r#"{"title": "辞書", "format": 3}"#), ("term_bank_1.json", "[]")]);
        let names = |v: &Value| -> Vec<String> { v["list"].as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap().to_string()).collect() };

        assert_eq!(send(&backend, "辞書.zip", &good).unwrap(), json!({ "name": "辞書.zip", "done": true }));
        assert_eq!(std::fs::read(folder.join("辞書.zip")).unwrap(), good);
        // Wherever its name points, the file stays in the folder.
        assert_eq!(send(&backend, "../../document:12", &good).unwrap()["name"], "document 12.zip");
        send(&backend, "C.zip", &good).unwrap();
        // What isn't a dictionary leaves nothing.
        for bad in [b"not a zip at all".to_vec(), zip_of(&[("other.json", "{}")]), zip_of(&[("index.json", "{}")])] {
            assert!(send(&backend, "Bad.zip", &bad).unwrap_err().to_string().contains("not a Yomitan dictionary"));
        }
        assert!(add(&backend, "Gap.zip", 10, 20, "").is_err());
        assert_eq!(names(&list(&backend)).len(), 3);

        // The comments at the top of order.txt stay; one not named goes last; one that isn't there is ignored.
        std::fs::write(folder.join("order.txt"), "# Mine\nC\n辞書\n").unwrap();
        let after = order(&backend, &["辞書.zip".into(), "nothing.zip".into(), "C.zip".into()]).unwrap();
        assert_eq!(names(&after), ["辞書.zip", "C.zip", "document 12.zip"]);
        assert_eq!(std::fs::read_to_string(folder.join("order.txt")).unwrap(), "# Mine\n辞書\nC\ndocument 12\n");

        assert_eq!(names(&remove(&backend, "辞書.zip").unwrap()), ["C.zip", "document 12.zip"]);
        assert!(!folder.join("辞書.zip").exists());
        for name in ["../telly.sqlite", "order.txt", "辞書.zip"] {
            assert!(remove(&backend, name).is_err(), "{name}");
        }
        // Until the installs it started are over.
        drop(lookups::hold(&backend));
        let _ = std::fs::remove_dir_all(dir);
    }
}
