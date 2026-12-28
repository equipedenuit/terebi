//! Translations of the Japanese subtitles, shown below them in the player:
//! of one line at a time, or of the whole episode. The same AI answers as for
//! Explain (ask.rs), except that OpenRouter's is Haiku, not gpt-oss.
//!
//! Each line's translation is kept by itself (db answers, kind `tr.fr`) with
//! the line as it read, so it's asked for once, and isn't shown any more once
//! another subtitle file has another line there. The whole episode is asked
//! for in parts, from where you are in it, and only for the lines not
//! translated yet: one stopped carries on where it was.

use crate::ask::{self, one_line, Who};
use crate::backend::Backend;
use crate::jobs;
use crate::openrouter;
use crate::subs::Line;
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Setting: the language translated into, "fr" unless it says "en".
const LANGUAGE: &str = "translate.language";
/// The prompts' version, kept with each translation.
const VERSION: &str = "1";
/// How many lines are asked for at once…
const PART: usize = 50;
/// …with how many of those before them, to go by…
const BEFORE: usize = 10;
/// …and how many such questions are asked at the same time.
const AT_ONCE: usize = 3;

/// The language's code, and its name in a prompt.
fn language(backend: &Backend) -> (&'static str, &'static str) {
    if backend.db.setting_str(LANGUAGE) == "en" { ("en", "English") } else { ("fr", "French") }
}

/// An episode being translated.
struct Job {
    language: &'static str,
    /// The lines as they read when it began.
    texts: Vec<String>,
    stop: Arc<AtomicBool>,
    running: AtomicBool,
    error: Mutex<String>,
}

#[derive(Default)]
pub struct Translating(Mutex<HashMap<i64, Arc<Job>>>);

impl Translating {
    fn job(&self, id: i64) -> Option<Arc<Job>> {
        self.0.lock().ok()?.get(&id).cloned()
    }

    pub fn stop(&self, id: i64) {
        if let Some(job) = self.job(id) {
            job.stop.store(true, Ordering::SeqCst);
            job.running.store(false, Ordering::SeqCst);
        }
    }
}

/// Whether there's something to translate: a line with a kana or a kanji in it, that isn't a sign.
fn to_translate(line: &Line) -> bool {
    !line.sign && line.text.chars().any(|c| matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | '々' | '\u{3400}'..='\u{9fff}'))
}

fn texts(lines: &[Line]) -> Vec<String> {
    lines.iter().map(|l| one_line(&l.text)).collect()
}

/// The translations kept of the lines as they read now, by their place.
fn kept(backend: &Backend, id: i64, code: &str, texts: &[String]) -> Result<BTreeMap<usize, String>> {
    let answers = backend.db.answers_of(id, &format!("tr.{code}"))?;
    Ok(answers
        .into_iter()
        .filter_map(|(line, a)| {
            let line = usize::try_from(line).ok()?;
            (a.extra == VERSION && texts.get(line) == Some(&a.about)).then_some((line, a.text))
        })
        .collect())
}

/// What the player shows: the translations there are, how many lines there
/// are to translate, and whether the episode is being translated.
pub fn state(backend: &Backend, id: i64) -> Result<Value> {
    let (code, _) = language(backend);
    let lines = jobs::read_lines(backend, id);
    let texts = texts(&lines);
    // Asked before the translations are read, so the last ones aren't missed.
    let job = backend.translating.job(id).filter(|j| j.language == code && j.texts == texts);
    let running = job.as_ref().is_some_and(|j| j.running.load(Ordering::SeqCst));
    let error = job.and_then(|j| j.error.lock().ok().map(|e| e.clone())).unwrap_or_default();
    Ok(json!({
        "language": code,
        "lines": kept(backend, id, code, &texts)?,
        "total": lines.iter().filter(|l| to_translate(l)).count(),
        "running": running,
        "error": error,
    }))
}

/// A translation as it's shown: on one line, without the quotation marks a model may put around it.
fn tidy(answer: &str) -> String {
    let text = one_line(answer);
    for (open, close) in [('"', '"'), ('“', '”'), ('«', '»'), ('「', '」')] {
        if let Some(inside) = text.strip_prefix(open).and_then(|t| t.strip_suffix(close)) {
            if !inside.contains([open, close]) {
                return inside.trim().to_string();
            }
        }
    }
    text
}

/// One line's translation: the kept one, or an ask to follow (ask.rs).
pub fn line(backend: &Arc<Backend>, id: i64, index: usize) -> Result<Value> {
    let (code, name) = language(backend);
    let (episode, show) = of(backend, id)?;
    let lines = jobs::read_lines(backend, id);
    let line = lines.get(index).ok_or_else(|| anyhow!("The line is no longer in the subtitles"))?;
    let about = one_line(&line.text);
    let kind = format!("tr.{code}");
    if let Some(a) = backend.db.answer(id, &kind, index as i64)?.filter(|a| a.about == about && a.extra == VERSION) {
        return Ok(json!({ "text": a.text, "done": true }));
    }
    let near: String = lines[index.saturating_sub(12)..=index].iter().map(|l| l.text.as_str()).collect();
    let prompt = format!(
        "{}Translate the line into natural {name}, as a subtitle would put it. Answer with the translation alone, on one line.",
        ask::line_in_context(&ask::show_title(&show), episode, &lines, index, &ask::names_line(backend, &show, &near)),
    );
    let keeper = backend.clone();
    let ask = backend.asks.start_with(openrouter::TRANSLATION_MODEL, prompt, ask::who(backend), ask::EFFORT, true, move |answer| {
        let _ = keeper.db.save_answer(id, &kind, index as i64, &about, &tidy(answer), VERSION);
    });
    Ok(json!({ "ask": ask }))
}

/// The episode's number and its show.
fn of(backend: &Backend, id: i64) -> Result<(i64, crate::db::Show)> {
    let episode = backend.db.episode(id)?.ok_or_else(|| anyhow!("The episode is no longer in the library"))?;
    let show = backend.db.show(episode.show_id)?.ok_or_else(|| anyhow!("The show is no longer in the library"))?;
    Ok((episode.number, show))
}

/// The lines `wanted` in parts, the one with what's said at `at` first, those before it last.
fn parts(lines: &[Line], wanted: &[usize], at: f64) -> VecDeque<Vec<usize>> {
    let here = wanted.partition_point(|&i| lines[i].end < at);
    wanted[here..].chunks(PART).chain(wanted[..here].chunks(PART)).map(<[usize]>::to_vec).collect()
}

/// The prompt for the lines `part`, each numbered by its place.
fn prompt(show_title: &str, number: i64, names: &str, texts: &[String], part: &[usize], language: &str) -> String {
    let first = part.first().copied().unwrap_or(0);
    let before: Vec<&str> = texts[first.saturating_sub(BEFORE)..first].iter().map(String::as_str).filter(|t| !t.is_empty()).collect();
    let numbered: Vec<String> = part.iter().map(|&i| format!("{i}| {}", texts[i])).collect();
    format!(
        "These are Japanese subtitles of {show_title}, Episode {number}, an anime.{names}\n\n\
         The lines just before, for context only:\n<before>\n{}\n</before>\n\n\
         The lines to translate, each with its number:\n<lines>\n{}\n</lines>\n\n\
         Translate each line into natural {language}, as subtitles would put it, keeping the same characters’ way of speaking throughout. \
         Answer with one line for each, in the same order, as \"number| translation\", and nothing else. \
         A sentence that runs over several lines stays split over the same lines, each with its own part of it. Never merge, skip or move lines.",
        before.join("\n"),
        numbered.join("\n"),
    )
}

/// The translations in an answer, by the lines' numbers; only of the lines asked for.
fn read(answer: &str, part: &[usize]) -> Vec<(usize, String)> {
    answer
        .lines()
        .filter_map(|l| {
            let (number, text) = l.trim().split_once('|')?;
            let number: usize = number.trim().parse().ok()?;
            let text = tidy(text);
            (part.contains(&number) && !text.is_empty()).then_some((number, text))
        })
        .collect()
}

/// Translates the lines of an episode that aren't yet, starting with those
/// after `at` (seconds). Goes on in the background; `state` says how far it is.
pub fn episode(backend: &Arc<Backend>, id: i64, at: f64) -> Result<Value> {
    let (code, name) = language(backend);
    let (number, show) = of(backend, id)?;
    let lines = jobs::read_lines(backend, id);
    if !lines.iter().any(to_translate) {
        return Err(anyhow!("The episode has no Japanese subtitles"));
    }
    let texts = texts(&lines);
    let job = {
        let mut jobs = backend.translating.0.lock().map_err(|_| anyhow!("Terebi has to be restarted"))?;
        if let Some(job) = jobs.get(&id) {
            if job.running.load(Ordering::SeqCst) && job.language == code && job.texts == texts {
                drop(jobs);
                return state(backend, id);
            }
            job.stop.store(true, Ordering::SeqCst);
        }
        let job = Arc::new(Job {
            language: code,
            texts,
            stop: Arc::default(),
            running: AtomicBool::new(true),
            error: Mutex::default(),
        });
        jobs.retain(|_, j| j.running.load(Ordering::SeqCst));
        jobs.insert(id, job.clone());
        job
    };
    let going = backend.clone();
    std::thread::spawn(move || {
        // The PC may have translated it already.
        if cfg!(target_os = "android") {
            let _ = crate::phone::take_translations(&going, id);
        }
        let title = ask::show_title(&show);
        let names = |part: &[usize]| ask::names_line(&going, &show, &part.iter().map(|&i| job.texts[i].as_str()).collect::<String>());
        let who = ask::who(&going);
        let result = kept(&going, id, code, &job.texts).and_then(|have| {
            let wanted: Vec<usize> = (0..lines.len()).filter(|i| to_translate(&lines[*i]) && !have.contains_key(i)).collect();
            all(&job, parts(&lines, &wanted, at), |part| {
                let asked = prompt(&title, number, &names(part), &job.texts, part, name);
                let answer = ask_once(&who, &asked, &job.stop)?;
                let read = read(&answer, part);
                for (i, text) in &read {
                    going.db.save_answer(id, &format!("tr.{code}"), *i as i64, &job.texts[*i], text, VERSION)?;
                }
                Ok(read.into_iter().map(|(i, _)| i).collect())
            })
        });
        if let (Err(e), false, Ok(mut error)) = (result, job.stop.load(Ordering::SeqCst), job.error.lock()) {
            *error = format!("{e:#}");
        }
        job.running.store(false, Ordering::SeqCst);
    });
    state(backend, id)
}

fn ask_once(who: &Who, prompt: &str, stop: &Arc<AtomicBool>) -> Result<String> {
    ask::answered(who, openrouter::TRANSLATION_MODEL, prompt, ask::EFFORT, false, |_| {}, || {}, stop)
}

/// Has every part translated, `AT_ONCE` at a time. `translate` gives back the
/// lines it got; those a model left out are asked for once more. The first
/// part that fails ends it all.
fn all(job: &Job, parts: VecDeque<Vec<usize>>, translate: impl Fn(&[usize]) -> Result<Vec<usize>> + Sync) -> Result<()> {
    let (parts, failed) = (Mutex::new(parts), Mutex::new(None));
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            s.spawn(|| {
                while !job.stop.load(Ordering::SeqCst) && failed.lock().is_ok_and(|f| f.is_none()) {
                    let Some(mut part) = parts.lock().ok().and_then(|mut p| p.pop_front()) else { break };
                    for _ in 0..2 {
                        match translate(&part) {
                            Ok(got) => part.retain(|i| !got.contains(i)),
                            Err(e) => {
                                if let Ok(mut f) = failed.lock() {
                                    f.get_or_insert(e);
                                }
                                return;
                            }
                        }
                        if part.is_empty() || job.stop.load(Ordering::SeqCst) {
                            break;
                        }
                    }
                }
            });
        }
    });
    failed.into_inner().ok().flatten().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn said(start: f64, text: &str) -> Line {
        Line { start, end: start + 1.0, text: text.into(), ruby: vec![], speaker: String::new(), sign: false }
    }

    #[test]
    fn an_answer_is_read_by_its_numbers() {
        let answer = "Voici :\n3| « Bonjour. »\n 4 | Tu viens ?\n9| Pas demandée\n5|\nfin";
        assert_eq!(read(answer, &[3, 4, 5]), [(3, "Bonjour.".to_string()), (4, "Tu viens ?".to_string())]);
        // Two quotations aren't one.
        assert_eq!(tidy("\"Oui\", dit-il, \"non\""), "\"Oui\", dit-il, \"non\"");
    }

    #[test]
    fn signs_and_lines_without_japanese_are_left_alone() {
        assert!(to_translate(&said(0.0, "行くぞ")));
        assert!(!to_translate(&said(0.0, "♪～")));
        assert!(!to_translate(&said(0.0, "OK!")));
        assert!(!to_translate(&Line { sign: true, ..said(0.0, "魔王") }));
    }

    #[test]
    fn what_plays_next_is_translated_first() {
        let lines: Vec<Line> = (0..120).map(|i| said(i as f64 * 2.0, "はい")).collect();
        let wanted: Vec<usize> = (0..120).collect();
        let parts = parts(&lines, &wanted, 140.0);
        assert_eq!(parts[0], (70..120).collect::<Vec<_>>());
        assert_eq!(parts[1], (0..50).collect::<Vec<_>>());
        assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), 120);
    }

    fn job() -> Job {
        Job { language: "fr", texts: vec![], stop: Arc::default(), running: AtomicBool::new(true), error: Mutex::default() }
    }

    #[test]
    fn a_line_left_out_is_asked_for_once_more() {
        let asked = Mutex::new(vec![]);
        let part: VecDeque<Vec<usize>> = [vec![1, 2, 3]].into();
        all(&job(), part, |p| {
            asked.lock().unwrap().push(p.to_vec());
            Ok(p.iter().copied().filter(|i| *i != 2).collect())
        })
        .unwrap();
        assert_eq!(*asked.lock().unwrap(), [vec![1, 2, 3], vec![2]]);
    }

    #[test]
    fn a_part_that_fails_ends_it() {
        let parts: VecDeque<Vec<usize>> = (0..40).map(|i| vec![i]).collect();
        let asked = AtomicUsize::new(0);
        let error = all(&job(), parts, |_| {
            asked.fetch_add(1, Ordering::SeqCst);
            Err(anyhow!("no credit"))
        });
        assert_eq!(error.unwrap_err().to_string(), "no credit");
        assert!(asked.load(Ordering::SeqCst) <= AT_ONCE);
    }
}
