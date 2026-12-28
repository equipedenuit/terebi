//! Anime added to the library without any episodes, to be downloaded later.
//! Kept as a setting, as AniList described them, so the library opens at once
//! and needs no answer from AniList. One that joins the library with its first
//! episode leaves the list.

use crate::backend::Backend;
use crate::recommend::Pick;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;
use std::sync::Mutex;

/// Setting: the anime on the list, the one added last first.
const LIST: &str = "library.planned";
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Planned {
    #[serde(flatten)]
    pub pick: Pick,
    /// Unix ms.
    pub added_at: i64,
}

/// One change at a time: each reads the list, then writes it.
static CHANGING: Mutex<()> = Mutex::new(());

fn read(backend: &Backend) -> Vec<Planned> {
    backend.db.setting(LIST).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

/// The list as it is after `edit`, saved if that changed it.
fn change(backend: &Backend, edit: impl FnOnce(&mut Vec<Planned>)) -> Result<Vec<Planned>> {
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = read(backend);
    let before: Vec<i64> = all.iter().map(|p| p.pick.anime.id).collect();
    edit(&mut all);
    let have: HashSet<i64> = backend.db.shows()?.iter().filter_map(|s| s.anilist_id).collect();
    all.retain(|p| !have.contains(&p.pick.anime.id));
    if all.iter().map(|p| p.pick.anime.id).ne(before) {
        backend.db.set_setting(LIST, &json!(all))?;
    }
    Ok(all)
}

pub fn list(backend: &Backend) -> Result<Vec<Planned>> {
    change(backend, |_| {})
}

pub fn add(backend: &Backend, mut pick: Pick) -> Result<Vec<Planned>> {
    // Why it was suggested, and where it stood that week, say nothing later.
    pick.from.clear();
    pick.more_of.clear();
    pick.standing.clear();
    pick.show = None;
    change(backend, |all| {
        all.retain(|p| p.pick.anime.id != pick.anime.id);
        all.insert(0, Planned { pick, added_at: crate::util::now_ms() });
    })
}

pub fn remove(backend: &Backend, id: i64) -> Result<Vec<Planned>> {
    change(backend, |all| all.retain(|p| p.pick.anime.id != id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(id: i64) -> Pick {
        serde_json::from_value(json!({
            "id": id, "romaji": "Mushishi", "english": "", "native": "蟲師", "synonyms": [], "format": "TV", "episodes": 26, "year": 2005,
            "cover": "", "color": "", "score": 0.0, "title": "Mushishi", "genres": ["Mystery"], "description": "", "from": [{ "title": "Mononoke", "votes": 3 }],
            "moreOf": "", "show": null, "unreleased": false, "banner": "", "standing": "No. 3",
        }))
        .unwrap()
    }

    #[test]
    fn the_one_added_last_is_first_and_listed_once() {
        let dir = std::env::temp_dir().join(format!("telly-planned-{}", std::process::id()));
        let backend = Backend::open(crate::backend::Dirs { local: dir.clone(), roaming: dir.clone() }).unwrap();
        add(&backend, pick(1)).unwrap();
        add(&backend, pick(2)).unwrap();
        add(&backend, pick(1)).unwrap();
        let all = list(&backend).unwrap();
        assert_eq!(all.iter().map(|p| p.pick.anime.id).collect::<Vec<_>>(), [1, 2]);
        assert!(all[0].pick.from.is_empty() && all[0].pick.standing.is_empty());
        assert_eq!(remove(&backend, 1).unwrap().len(), 1);
        drop(backend);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
