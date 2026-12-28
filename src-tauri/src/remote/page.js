// The page remote.rs serves: finds an anime on AniList, its releases on the
// search site, and has Telly on the PC download one, or one for each episode.
"use strict";
const $ = (id) => document.getElementById(id);

/** An element with its text, class and children. Text is never read as HTML. */
function el(tag, { text, onclick, ...props } = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  if (text !== undefined) e.textContent = text;
  if (onclick) e.addEventListener("click", onclick);
  e.append(...children);
  return e;
}

async function call(cmd, args = {}) {
  let r;
  try {
    r = await fetch("/call", { method: "POST", headers: { "Content-Type": "application/json", "X-Telly": "1" }, body: JSON.stringify({ cmd, args }) });
  } catch {
    throw new Error("Your PC can’t be reached. Check that Telly is open on it and that Tailscale is connected.");
  }
  const said = await r.json().catch(() => ({ error: "Telly gave no answer." }));
  if (!r.ok) throw new Error(said.error);
  return said;
}

function note(id, text, error = false) {
  $(id).textContent = text;
  $(id).classList.toggle("error", error);
}

const count = (n, one, many = one + "s") => `${n} ${n === 1 ? one : many}`;
function bytes(n) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) [n, i] = [n / 1024, i + 1];
  return `${n.toFixed(n < 10 && i > 1 ? 1 : 0)} ${units[i]}`;
}
function left(s) {
  if (s < 60) return "less than a minute left";
  const m = Math.round(s / 60);
  return m < 60 ? `${m} min left` : `${Math.floor(m / 60)} h ${m % 60} min left`;
}

// ---- going between Search, an anime's releases and Downloads. The phone's Back works too.

let showing = "find";
function show(name, push = true) {
  showing = name;
  for (const s of ["find", "releases", "downloads"]) $(s).hidden = s !== name;
  $("tab-downloads").toggleAttribute("aria-current", false);
  $("tab-find").toggleAttribute("aria-current", false);
  $(name === "downloads" ? "tab-downloads" : "tab-find").setAttribute("aria-current", "page");
  if (push) history.pushState(name, "");
  scrollTo(0, 0);
  if (name === "downloads") refresh();
}
history.replaceState("find", "");
addEventListener("popstate", (e) => show(e.state === "releases" && !anime ? "find" : (e.state ?? "find"), false));
$("tab-find").addEventListener("click", () => show(showing === "downloads" && anime ? "releases" : "find"));
$("tab-downloads").addEventListener("click", () => showing !== "downloads" && show("downloads"));
$("back").addEventListener("click", () => show("find"));

// ---- finding an anime

let anime = null;
/** Goes up with each search, so an older one's late answer is let go. */
let findRun = 0;
let releaseRun = 0;

const FORMATS = { TV: "TV", TV_SHORT: "TV short", MOVIE: "Movie", SPECIAL: "Special" };
const about = (a) => [FORMATS[a.format] ?? a.format, a.year, a.episodes && a.format !== "MOVIE" ? count(a.episodes, "episode") : ""].filter(Boolean).join(" · ");
const nameOf = (a) => a.english || a.romaji || a.native;

$("search").addEventListener("submit", async (e) => {
  e.preventDefault();
  const query = $("query").value.trim();
  if (!query) return;
  $("query").blur();
  const run = ++findRun;
  $("anime").replaceChildren();
  note("find-note", "Searching…");
  try {
    const found = await call("searchAnilist", { query, count: 0 });
    if (run !== findRun) return;
    note("find-note", found.length ? "" : `No anime found for “${query}”.`);
    $("anime").replaceChildren(
      ...found.map((a) =>
        el("li", {}, el("button", { type: "button", className: "anime", onclick: () => open(a) },
          el("img", { className: "cover", src: a.cover, alt: "", loading: "lazy" }),
          el("span", { className: "names" }, el("b", { text: nameOf(a) }), el("br"), el("span", { text: a.native, lang: "ja" }), el("br"), el("span", { className: "meta", text: about(a) })))),
      ),
    );
  } catch (err) {
    if (run === findRun) note("find-note", err.message, true);
  }
});

// ---- its releases

let page = 1;
/** The releases started from this page, by their magnet. */
const started = new Set();

function open(a) {
  anime = a;
  $("title").textContent = nameOf(a);
  $("about").textContent = about(a);
  $("cover").src = a.cover;
  $("release-query").value = a.romaji || a.english;
  show("releases");
  findReleases();
}

$("refine").addEventListener("submit", (e) => {
  e.preventDefault();
  $("release-query").blur();
  findReleases();
});
$("more").addEventListener("click", () => findReleases(page + 1));

async function findReleases(at = 1) {
  const q = $("release-query").value.trim();
  if (!q) return;
  const run = at === 1 ? ++releaseRun : releaseRun;
  if (at === 1) {
    $("release-list").replaceChildren();
    $("more").hidden = true;
    findSet(q, run);
  }
  $("more").disabled = true;
  note("release-note", "Searching…");
  try {
    const found = await call("searchNyaa", { q, category: "all", trusted: false, sort: "seeders", page: at });
    if (run !== releaseRun) return;
    page = at;
    const entry = anime;
    $("release-list").append(...found.releases.map((r) => releaseRow(r, entry)));
    $("more").hidden = !found.more;
    note("release-note", $("release-list").children.length ? "" : `No releases found for “${q}”.`);
  } catch (err) {
    if (run === releaseRun) note("release-note", err.message, true);
  } finally {
    $("more").disabled = false;
  }
}

/** Looks for one release of each episode, for when no one release has them all. */
async function findSet(q, run) {
  const [box, entry] = [$("set"), anime];
  box.hidden = true;
  if (entry.format === "MOVIE") return;
  let set;
  try {
    set = await call("everyEpisode", { q, category: "all", trusted: false, anilistId: entry.id });
  } catch {
    return; // The releases listed are still there to pick from.
  }
  if (run !== releaseRun || !set) return;
  const said = el("div", { className: "meta", text: `${bytes(set.bytes)} · ${set.releases.length > 1 ? `${count(set.releases.length, "torrent")} like ` : ""}${set.releases[0].title}${set.missing.length ? ` · not found: ${set.missing.join(", ")}` : ""}` });
  const button = el("button", { type: "button", className: "main", text: "Download All" });
  button.addEventListener("click", async () => {
    button.disabled = true;
    let failed = "";
    let done = 0;
    const todo = set.releases.filter((r) => !started.has(r.magnet));
    for (const r of todo) {
      button.textContent = `Starting ${done + 1} of ${todo.length}…`;
      try {
        await download(r, entry);
        done++;
      } catch (err) {
        failed ||= err.message;
      }
    }
    button.textContent = failed ? "Try Again" : "Started";
    button.disabled = !failed;
    if (failed) {
      said.textContent = `${count(todo.length - done, "episode")} couldn’t start: ${failed}`;
      said.classList.add("error");
    }
  });
  box.replaceChildren(el("b", { text: set.missing.length ? count(set.episodes, "episode") : `All ${count(set.episodes, "episode")}` }), said, el("div", { className: "row" }, button));
  box.hidden = false;
}

/** Starts `r` into the place `entry` has in the library. True when its episodes join the library by themselves. */
async function download(r, entry) {
  const plan = await call("placeDownload", { title: r.title, torrent: r.torrent, show: null, anilistId: entry.id, library: null });
  await call("download", { magnet: r.magnet, torrent: r.torrent, title: r.title, show: null, anilistId: entry.id, library: plan.to.library });
  started.add(r.magnet);
  return plan.to.joins;
}

function releaseRow(r, entry) {
  const said = el("div", { className: "meta", text: [r.size, r.seeders ? `${count(r.seeders, "seeder")}` : "No seeders", new Date(r.date * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" }), r.trusted ? "Trusted" : ""].filter(Boolean).join(" · ") });
  const button = el("button", { type: "button", text: started.has(r.magnet) ? "Started" : "Download", disabled: started.has(r.magnet) });
  button.addEventListener("click", async () => {
    button.disabled = true;
    button.textContent = "Starting…";
    said.classList.remove("error");
    try {
      const joins = await download(r, entry);
      button.textContent = "Started";
      if (!joins) said.textContent = "This release has several seasons or movies. Add them in Telly on your PC, under Processing, when it finishes.";
    } catch (err) {
      button.disabled = false;
      button.textContent = "Download";
      said.textContent = err.message;
      said.classList.add("error");
    }
  });
  return el("li", {}, el("div", { className: "name", text: r.title }), el("div", { className: "row" }, said, button));
}

// ---- what's downloading

const STATES = { finding: "Finding its files…", checking: "Checking its files…", waiting: "Waiting for seeders", paused: "Paused", done: "Finished", error: "Stopped" };
let timer = 0;

function stateOf(t) {
  if (t.state === "error") return t.error || STATES.error;
  if (t.state !== "downloading") return STATES[t.state] ?? t.state;
  return [`${Math.floor(t.progress * 100)}% of ${bytes(t.size)}`, `${bytes(t.speed)}/s`, t.eta != null ? left(t.eta) : ""].filter(Boolean).join(" · ");
}

function downloadRow(t) {
  const act = (cmd, args) => async (e) => {
    e.target.disabled = true;
    try {
      list(await call(cmd, args));
    } catch (err) {
      note("download-note", err.message, true);
      e.target.disabled = false;
    }
  };
  const buttons = el("div", { className: "buttons" });
  if (t.id !== null) {
    if (t.state !== "done") buttons.append(el("button", { type: "button", text: t.state === "paused" ? "Resume" : "Pause", onclick: act("pauseDownload", { id: t.id, paused: t.state !== "paused" }) }));
    buttons.append(el("button", { type: "button", text: "Remove", title: "Takes it off this list. Its files stay on your PC.", onclick: act("removeDownload", { id: t.id }) }));
  }
  const row = el("li", {}, el("div", { className: "name", text: t.name }));
  if (t.state !== "done") row.append(el("progress", { max: 1, value: t.progress, ariaLabel: "Progress" }));
  row.append(el("div", { className: "row" }, el("span", { className: `meta${t.state === "error" ? " error" : t.state === "done" ? " done" : ""}`, text: stateOf(t) }), buttons));
  return row;
}

function list(view) {
  const order = (t) => (t.state === "done" ? 1 : 0);
  const all = [...view.torrents].sort((a, b) => order(a) - order(b));
  $("download-list").replaceChildren(...all.map(downloadRow));
  note("download-note", view.error ?? (all.length ? "Removing a download keeps its files on your PC." : "No downloads yet."), !!view.error);
}

async function refresh() {
  clearTimeout(timer);
  if (showing !== "downloads" || document.hidden) return;
  try {
    const view = await call("downloads");
    // Not while a button is held or focused by a key: the list is made again.
    if (!$("download-list").querySelector("button:active, button:focus-visible, button:disabled")) list(view);
  } catch (err) {
    note("download-note", err.message, true);
  }
  clearTimeout(timer);
  timer = setTimeout(refresh, 2000);
}
document.addEventListener("visibilitychange", refresh);
