<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, untrack } from "svelte";
  import DownloadSheet from "$lib/DownloadSheet.svelte";
  import Icon from "$lib/Icon.svelte";
  import { call, callKept, errorText, kept, setWindowTitle, type DownloadPlan, type DownloadsView, type EpisodeSet, type NyaaFound, type Release, type Settings, type ShowView, downloadsOn } from "$lib/api";
  import PageTop from "$lib/PageTop.svelte";
  import { bytes, plural } from "$lib/format";
  import { onPhone } from "$lib/phone";
  import { openLink } from "$lib/search";
  import { app } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";

  /** /downloads?show=<id> downloads into that show's folder; ?anilist=<id> downloads as
   *  that AniList entry, into its place in the library; ?q=<title> searches for it at
   *  once. */
  const showId = $derived(Number(page.url.searchParams.get("show")) || null);
  const anilistId = $derived(Number(page.url.searchParams.get("anilist")) || null);
  const asked = $derived(page.url.searchParams.get("q") ?? "");
  let show = $state<{ id: number; title: string; folder: string } | null>(null);
  /** Where the AniList entry's download goes, and the libraries it could go in. */
  let plan = $state.raw<DownloadPlan | null>(null);
  /** A download pressed before Telly knows where the entry goes: started once it does. */
  let choosing = $state.raw<{ what: string; go: (library: number | null) => void } | null>(null);
  /** Telly couldn't work out where the AniList entry's download goes. */
  let placeFailed = $state(false);
  /** Telly is working out where the entry's downloads go (another library was chosen): a download pressed meanwhile waits for it. */
  let placing = $state(false);
  /** Which ask of where it goes is the latest: an older one's answer, coming after, is let go. */
  let placeRun = 0;
  /** The release whose show is being asked. */
  let asking = $state.raw<Release | null>(null);

  /** Your settings, for whether downloading is on; null until Telly has said. */
  let settings = $state.raw<Settings | null>(kept<Settings>("settings"));
  let q = $state("");
  let category = $state("all");
  let trusted = $state(false);
  let sort = $state("seeders");
  let releases = $state.raw<Release[]>([]);
  let more = $state(false);
  let pageNo = $state(1);
  let searching = $state(false);
  /** The search the results are for. */
  let searched = $state("");
  /** Which search is the latest: an older one's answer, coming back after it, is let go. */
  let searchRun = 0;
  /** The AniList entry the releases listed are: the one asked for, until something else is searched for. */
  const entry = $derived(anilistId && searched === asked.trim() ? anilistId : null);
  let searchError = $state("");
  /** A release for each episode of the AniList entry, from one group, for when no one release has them all. */
  let set = $state.raw<EpisodeSet | null>(null);
  /** The search site's pages are being read for a release of each episode. */
  let lookingForSet = $state(false);
  /** Which look for a release of each episode is the latest: Show more, a search's next page, doesn't start one. */
  let setRun = 0;
  /** How many of the set's releases Download all has started, while it's starting them. */
  let sending = $state<{ done: number; of: number } | null>(null);
  /** Releases started downloading from this page. */
  let sent = $state<Record<number, "sending" | "sent">>({});
  /** How much is downloading, and where new shows go. */
  let view = $state.raw<DownloadsView | null>(kept<DownloadsView>("downloads"));
  const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });

  async function loadDownloads() {
    try {
      view = await callKept<DownloadsView>("downloads");
    } catch {
      // The last answer stays.
    }
  }

  onMount(() => {
    app.dark = false;
    setWindowTitle("Download — Terebi");
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    const loop = async () => {
      await loadDownloads();
      if (stopped) return;
      const busy = view?.torrents.some((t) => t.progress < 1) ?? false;
      timer = setTimeout(loop, busy ? 2500 : 8000);
    };
    loop();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  // Another anime searched for from the title bar keeps this page: what was
  // found for the last one goes, and the new one is searched for.
  $effect.pre(() => {
    const [forShow, forEntry, words] = [showId, anilistId, asked];
    untrack(() => {
      show = null;
      plan = null;
      choosing = null;
      asking = null;
      releases = [];
      more = false;
      set = null;
      searched = "";
      searchError = "";
      if (forShow) {
        callKept<ShowView>("show", { id: forShow })
          .then((v) => {
            if (showId !== forShow) return;
            show = { id: v.card.id, title: v.card.title, folder: v.card.folder };
            q = v.card.titleRomaji || v.card.title;
            search();
          })
          .catch((e) => (searchError = errorText(e)));
      } else if (words) {
        q = words;
        search();
      }
      if (forEntry) placeEntry();
    });
  });

  /** Asks where the AniList entry's download goes: in its usual library, or `library`. */
  function placeEntry(library?: number) {
    const [title, forEntry, run] = [asked, anilistId, ++placeRun];
    placeFailed = false;
    placing = true;
    call<DownloadPlan>("placeDownload", { title, anilistId: forEntry, library: library ?? null })
      .then((p) => {
        if (anilistId === forEntry && run === placeRun) [plan, placing] = [p, false];
      })
      .catch(() => {
        if (anilistId === forEntry && run === placeRun) [placeFailed, placing] = [true, false];
      });
  }

  async function search(next = false) {
    const query = q.trim();
    if (!query) return;
    const run = ++searchRun;
    searching = true;
    searchError = "";
    const at = next ? pageNo + 1 : 1;
    if (!next) findSet(query);
    try {
      const found = await call<NyaaFound>("searchNyaa", { q: query, category, trusted, sort, page: at });
      if (run !== searchRun) return;
      releases = next ? [...releases, ...found.releases] : found.releases;
      more = found.more;
      pageNo = at;
      searched = query;
    } catch (e) {
      if (run === searchRun) searchError = errorText(e);
    } finally {
      if (run === searchRun) searching = false;
    }
  }

  /** Looks for a release of each episode of the AniList entry, for when the search site has no one release of them all. */
  async function findSet(query: string) {
    const run = ++setRun;
    set = null;
    const forEntry = anilistId && query === asked.trim() ? anilistId : null;
    lookingForSet = !!forEntry;
    if (!forEntry) return;
    try {
      const found = await call<EpisodeSet | null>("everyEpisode", { q: query, category, trusted, anilistId: forEntry });
      if (run === setRun) set = found;
    } catch {
      // The releases listed are still there to pick from.
    } finally {
      if (run === setRun) lookingForSet = false;
    }
  }

  /** Whether the AniList entry's downloads can go in a library you choose: it's a new show, and there's a choice. */
  const choosesLibrary = $derived(!show && !!entry && !!plan && plan.to.show === null && plan.libraries.length > 1);

  /** Starts `go` into the library chosen above the results. Pressed before Telly knows where the entry
   *  goes, it waits for that. */
  function intoLibrary(what: string, go: (library: number | null) => void) {
    if (entry && !show && (!plan || placing) && !placeFailed) choosing = { what, go };
    else go(entry ? (plan?.to.library ?? null) : null);
  }

  // Once Telly knows where the entry goes, a download that waited on it starts.
  $effect(() => {
    if (!choosing || ((!plan || placing) && !placeFailed)) return;
    const go = choosing.go;
    choosing = null;
    go(plan?.to.library ?? null);
  });

  /** Downloads each of the set's releases, one after another, into the entry's place in `library`. */
  async function downloadAll(s: EpisodeSet, library: number | null) {
    const forEntry = entry;
    const todo = s.releases.filter((r) => !sent[r.id]);
    let [started, failed, folder] = [0, "", ""];
    sending = { done: 0, of: todo.length };
    for (const r of todo) {
      sent[r.id] = "sending";
      try {
        ({ folder } = await call<{ folder: string }>("download", { magnet: r.magnet, torrent: r.torrent, title: r.title, show: null, anilistId: forEntry, library }));
        sent[r.id] = "sent";
        started++;
      } catch (e) {
        delete sent[r.id];
        failed ||= errorText(e);
      }
      sending = { done: todo.indexOf(r) + 1, of: todo.length };
    }
    sending = null;
    if (started) toast({ key: "download-all", state: "done", title: `Downloading ${plural(started, "episode")}`, text: onPhone ? "They are copied to this phone when ready." : folder });
    if (failed) toast({ key: "download", state: "failed", title: `Could not download ${plural(todo.length - started, "episode")}`, text: failed });
    loadDownloads();
  }

  /** "Episode 7", "Episodes 2, 5 and 9", "Episodes 1–60, 69 and 77". */
  function episodesText(numbers: number[]): string {
    const runs: string[] = [];
    for (let i = 0; i < numbers.length; ) {
      let j = i;
      while (j + 1 < numbers.length && numbers[j + 1] === numbers[j] + 1) j++;
      runs.push(j - i >= 2 ? `${numbers[i]}–${numbers[j]}` : numbers.slice(i, j + 1).join(", "));
      i = j + 1;
    }
    const list = runs.join(", ");
    const at = list.lastIndexOf(", ");
    if (numbers.length === 1) return `Episode ${list}`;
    return `Episodes ${at < 0 ? list : `${list.slice(0, at)} and ${list.slice(at + 2)}`}`;
  }

  /** A release is on its way into `folder`. */
  function started(r: Release, folder: string) {
    sent[r.id] = "sent";
    toast({ key: `download-${r.id}`, state: "done", title: "Downloading", text: onPhone ? "Episodes are copied to this phone when ready." : folder });
    loadDownloads();
  }

  function download(r: Release) {
    // A release for no show yet: its sheet asks which it is, and where it goes.
    if (!show && !entry) {
      asking = r;
      return;
    }
    intoLibrary(r.title, (library) => start(r, library));
  }

  async function start(r: Release, library: number | null) {
    sent[r.id] = "sending";
    try {
      const { folder } = await call<{ folder: string }>("download", { magnet: r.magnet, torrent: r.torrent, title: r.title, show: show?.id ?? null, anilistId: entry, library });
      started(r, folder);
    } catch (e) {
      delete sent[r.id];
      toast({ key: "download", state: "failed", title: "Could not start the download", text: errorText(e) });
    }
  }

  /** Back where Download was opened from. */
  function back() {
    if (history.length > 1) history.back();
    else goto(show ? `/show?id=${show.id}` : "/search");
  }
</script>

<div class="page scroll">
  <PageTop title="Download" {back} />
  <div class="narrow">
  {#if show || asked}<p class="for"><b>{show ? show.title : asked}</b>{#if !choosesLibrary && !onPhone && (show || (entry && plan))}<small>{show ? show.folder : plan?.to.folder}</small>{/if}</p>{/if}
  {#if choosesLibrary && plan}
    {@const p = plan}
    <label class="into">
      <span>Library</span>
      <select class="input" value={p.to.library ?? 0} onchange={(e) => placeEntry(Number(e.currentTarget.value))}>
        {#each p.libraries as l, i (i)}{@const kind = l.kind === "movies" ? "Movies" : "Series"}<option value={i}>{l.name === kind ? l.name : `${l.name} (${kind})`}</option>{/each}
      </select>
    </label>
  {/if}

  {#if view?.error}<p class="err">{view.error}</p>{/if}

  {#if settings && !downloadsOn(settings)}
    <p class="empty">No search site is set. <a href="/settings#downloads" class="link-btn">Open Settings</a></p>
  {:else}
  <section aria-label="Find a release">
    <form class="find" onsubmit={(e) => { e.preventDefault(); search(); }}>
      {#if searching && pageNo === 1}<span class="spin"></span>{:else}<Icon name="search" />{/if}
      <input type="search" enterkeyhint="search" bind:value={q} placeholder="Title or release name" aria-label="Search for a release" />
    </form>
    <div class="filters">
      <select class="input" bind:value={category} onchange={() => search()} aria-label="Category">
        <option value="all">All anime</option>
        <option value="translated">English subtitles</option>
        <option value="raw">Raw</option>
      </select>
      <select class="input" bind:value={sort} onchange={() => search()} aria-label="Order">
        <option value="seeders">Most seeders</option>
        <option value="newest">Newest</option>
        <option value="size">Largest</option>
      </select>
      <label class="check"><input type="checkbox" bind:checked={trusted} onchange={() => search()} /><span>Trusted only</span></label>
    </div>

    {#if searchError}<p class="err">{searchError}</p>{/if}
    {#if searched && !releases.length && !searching && !searchError}
      <p class="empty">No releases found for “{searched}”.</p>
    {/if}
    {#if set && entry}
      {@const s = set}
      {@const left = s.releases.filter((r) => sent[r.id] !== "sent").length}
      <div class="set">
        <div class="body">
          <b>{s.missing.length ? plural(s.episodes, "episode") : `All ${plural(s.episodes, "episode")}`}</b>
          <small class:warn={s.seeders === 0}>{bytes(s.bytes)}, {s.seeders === 0 ? "one without seeders" : `at least ${plural(s.seeders, "seeder")} each`}</small>
          {#if s.missing.length}<small class="warn">Not found: {episodesText(s.missing).toLowerCase()}</small>{/if}
        </div>
        <button type="button" class="btn" disabled={sending !== null || left === 0} onclick={() => intoLibrary(`All ${plural(s.episodes, "episode")}`, (library) => downloadAll(s, library))}>
          {#if sending}<span>Starting {Math.min(sending.done + 1, sending.of)} of {sending.of}</span>{:else if left === 0}<Icon name="check" /><span>Downloading</span>{:else}<Icon name="download" /><span>Download {left === s.releases.length ? "All" : left}</span>{/if}
        </button>
      </div>
    {:else if lookingForSet && entry}
      <div class="set" role="status"><span class="spin"></span><span class="body">Searching for all episodes</span></div>
    {/if}
    {#if releases.length}
      <ul>
        {#each releases as r (r.id)}
          <li>
            <div class="body">
              <button type="button" class="name" onclick={() => openLink(r.page)} title="Open the page of this release">{r.title}</button>
              <small><span class:warn={r.seeders === 0}>{r.seeders === 0 ? "No seeders" : plural(r.seeders, "seeder")}</span>, {r.size}, {date.format(r.date * 1000)}{#if r.trusted}, <span class="ok">trusted</span>{/if}{#if r.remake}, re-upload{/if}</small>
            </div>
            <button type="button" class="round" class:ok={sent[r.id] === "sent"} disabled={!!sent[r.id]} aria-label="Download {r.title}" title={sent[r.id] === "sent" ? "Downloading" : "Download"} onclick={() => download(r)}>
              {#if sent[r.id] === "sent"}<Icon name="check" />{:else if sent[r.id]}<span class="spin"></span>{:else}<Icon name="download" />{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if more}
        <button type="button" class="btn quiet more" disabled={searching} onclick={() => search(true)}>{searching ? "Searching…" : "Show More"}</button>
      {/if}
    {/if}
  </section>
  {/if}
  </div>
</div>

{#if choosing && (!plan || placing)}
  <div class="modal-bg" role="presentation" onclick={(e) => e.target === e.currentTarget && (choosing = null)} onkeydown={(e) => e.key === "Escape" && (choosing = null)}>
    <div class="sheet" role="dialog" aria-modal="true" aria-label="Preparing download">
      <p class="sheet-note"><span class="spin"></span> Preparing the download of {choosing.what}</p>
      <div class="sheet-foot"><button type="button" class="btn quiet" onclick={() => (choosing = null)}>Cancel</button></div>
    </div>
  </div>
{/if}

{#if asking}
  {@const release = asking}
  <DownloadSheet {release} onclose={() => (asking = null)} onstarted={(folder) => { asking = null; started(release, folder); }} />
{/if}

<style>
  .for { display: grid; gap: 3px; margin-bottom: 14px; }
  .for b { font: 700 17px/1.3 var(--font-ui); }
  small { font-size: 13px; color: var(--ink-3); overflow-wrap: anywhere; font-variant-numeric: tabular-nums; }
  .into { display: flex; align-items: center; gap: 12px; margin-bottom: 14px; font-weight: 600; }
  section { display: grid; gap: 12px; }
  .find { display: flex; align-items: center; gap: 10px; max-width: 620px; height: 48px; padding: 0 16px; border-radius: 24px; background: var(--surface); color: var(--ink-3); }
  .find:focus-within { outline: 2px solid var(--accent); }
  .find :global(svg) { flex: none; width: 20px; height: 20px; }
  .find .spin { width: 16px; height: 16px; margin: 2px; }
  .find input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; outline: 0; background: none; font: 16px/1 var(--font-ui); color: var(--ink); }
  .filters { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 10px; }
  .filters .check { align-items: center; min-height: 40px; }
  .filters .check input { margin: 0; }
  ul { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--rule); }
  li { display: flex; align-items: center; gap: 12px; padding: 11px 0; border-bottom: 1px solid var(--rule); }
  .body { flex: 1; min-width: 0; display: grid; gap: 4px; }
  .name { all: unset; font: 600 15px/1.35 var(--font-ui); overflow-wrap: anywhere; cursor: pointer; }
  .name:hover { color: var(--accent); }
  .name:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .set { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border-radius: var(--card); background: var(--surface); }
  .warn { color: var(--warn); }
  .ok { color: var(--ok); }
  .more { justify-self: start; }
</style>
