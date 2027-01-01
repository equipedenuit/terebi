<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import Icon from "$lib/Icon.svelte";
  import { call, callKept, errorText, kept, pickFile, pickFolder, setWindowTitle, type Anime, type EpisodeRow, type Library, type MissingRips, type Settings, type ShowMove, type ShowView, type TmdbTitle, downloadsOn } from "$lib/api";
  import PageTop from "$lib/PageTop.svelte";
  import Band from "$lib/Band.svelte";
  import ShowHead from "$lib/ShowHead.svelte";
  import PhoneConnect from "$lib/PhoneConnect.svelte";
  import { bytes, clock, minutes, plural, subsHelp } from "$lib/format";
  import { gettingText, onPhone } from "$lib/phone";
  import { animeOf, partsText } from "$lib/series";
  import { app } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";

  const id = $derived(Number(page.url.searchParams.get("id")));
  let view = $state.raw<ShowView | null>(null);
  let error = $state("");
  let settings = $state.raw<Settings>(kept<Settings>("settings") ?? {});
  let menu = $state<{ ep: EpisodeRow; x: number; y: number } | null>(null);
  let matching = $state(false);
  let query = $state("");
  let found = $state<Anime[]>([]);
  /** What TMDB finds for Change match…: Japanese dramas and films AniList doesn't know. */
  let foundTmdb = $state<TmdbTitle[]>([]);
  let busy = $state(false);
  /** What Find its folder… found in the folder chosen, before anything changes. */
  let moving = $state<ShowMove | null>(null);
  /** Move to another anime… is open: the library's anime to choose from, and what's typed to find one. */
  let regrouping = $state.raw<Library | null>(null);
  let regroupFilter = $state("");
  /** The More menu beside Premine is open. */
  let more = $state(false);
  /** What AniList says the show is about ("" until it's known, or when it says nothing). */
  let about = $state("");

  async function load() {
    const show = id;
    try {
      const v = await callKept<ShowView>("show", { id: show });
      // Another show's page has opened meanwhile.
      if (show !== id) return;
      view = v;
      error = "";
    } catch (e) {
      if (show === id) error = errorText(e);
    }
  }

  onMount(() => {
    app.dark = false;
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
    const close = () => {
      menu = null;
      more = false;
    };
    const escape = (e: KeyboardEvent) => e.key === "Escape" && (menu || more) && close();
    window.addEventListener("click", close);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", escape);
    };
  });

  // A long show opens as fast as a short one: its first screen of episodes is
  // drawn at once, and the rest once that's on screen.
  const FIRST_ROWS = 40;
  let allRows = $state(false);
  const episodes = $derived(allRows ? (view?.episodes ?? []) : (view?.episodes ?? []).slice(0, FIRST_ROWS));
  $effect(() => {
    if (!view || allRows) return;
    const frame = requestAnimationFrame(() => setTimeout(() => (allRows = true)));
    return () => cancelAnimationFrame(frame);
  });

  // Going from one show's page to another's (the title bar, or back) keeps this page:
  // the last show is dropped before it's drawn again, and the new one is asked for.
  $effect.pre(() => {
    const show = id;
    view = kept<ShowView>("show", { id: show });
    error = "";
    menu = null;
    matching = false;
    moving = null;
    regrouping = null;
    allRows = false;
    more = false;
    about = "";
    call<{ text: string }>("showAbout", { id: show })
      .then((r) => show === id && (about = r.text))
      .catch(() => {});
    let timer: ReturnType<typeof setTimeout>;
    // Stopped when the page is left, even with an answer on its way.
    let stopped = false;
    const loop = async () => {
      await load();
      if (stopped) return;
      if (view) setWindowTitle(`${view.card.title} — Terebi`);
      const busy = view?.episodes.some((e) => (e.phone ? ["waiting", "making", "copying"].includes(e.phone.state) : ["pending", "working"].includes(e.subsState) || e.mediaState === "working")) ?? false;
      timer = setTimeout(loop, busy ? 1500 : 6000);
    };
    loop();
    // Each episode's share of known words is worked out again, from Anki as it is now.
    if (!onPhone) call("wordShares", { show }).catch(() => {});
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  const card = $derived(view?.card ?? null);
  /** Follow new episodes is offered: a series that has episodes still to come. */
  const canFollow = $derived(!!card && !card.movie && (!card.anilistEpisodes || card.episodes < card.anilistEpisodes));

  const next = $derived(card?.next ?? null);
  const completion = $derived(view?.completion);
  const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });

  /** Whether an episode plays here now: on the phone, once the phone has it. */
  const ready = (ep: EpisodeRow) => (ep.phone ? ep.phone.state === "ready" : ep.mediaState === "ready");
  /** Whether it's on its way: prepared, or being got from the PC. */
  const coming = (ep: EpisodeRow) => (ep.phone ? ["waiting", "making", "copying"].includes(ep.phone.state) : ep.mediaState === "pending" || ep.mediaState === "working");

  /** Plays an episode, or on the phone gets it when it isn't there. */
  function play(ep: EpisodeRow) {
    if (ready(ep)) goto(`/watch?ep=${ep.id}`);
    else if (ep.phone) {
      if (!coming(ep)) get([ep]);
    } else toast({ key: "notready", state: "info", title: `Episode ${ep.number} is not ready`, text: ep.mediaError || "It is still being prepared." });
  }

  /** Gets episodes from the PC onto the phone. */
  const get = (list: EpisodeRow[]) => act(() => call("phoneGet", { ids: list.map((e) => e.id) }));

  /** The line under an episode's name, and how far along the bar under it is (null for none). */
  function lineOf(ep: EpisodeRow): { text: string; bar: number | null; tone?: "bad" | "warn" } {
    if (ep.phone && (coming(ep) || ep.phone.state === "failed")) {
      const failed = ep.phone.state === "failed";
      return { text: gettingText(ep.phone), bar: failed || !ep.phone.progress ? null : ep.phone.progress, tone: failed ? "bad" : undefined };
    }
    if (!ep.phone) {
      if (ep.mediaState === "working") return { text: `Preparing, ${Math.round(ep.mediaProgress * 100)}%`, bar: ep.mediaProgress };
      if (ep.mediaState === "failed") return { text: "Could not be converted", bar: null, tone: "bad" };
    }
    const part = !ep.watched && ep.position > 20 && ep.duration > 0;
    const text = ep.watched ? "Watched" : part ? `${clock(ep.position)} of ${clock(ep.duration)}` : ep.duration > 0 ? minutes(ep.duration) : "";
    const subs = { none: "No subtitles", failed: "No subtitles", nokey: "No subtitles", check: "Subtitle timing uncertain", working: "Syncing subtitles", listen: "Making subtitles" }[ep.subsState as string];
    return { text: [text, subs].filter(Boolean).join(", "), bar: part ? ep.position / ep.duration : null, tone: subs && ep.subsState !== "working" && ep.subsState !== "listen" ? "warn" : undefined };
  }

  /** What the button that plays the next episode says, and does. */
  const nextRow = $derived(view?.episodes.find((e) => e.id === next?.episodeId) ?? null);
  const nextText = $derived.by(() => {
    if (!card || !next || !nextRow) return "";
    const what = card.movie ? "" : ` Episode ${next.number}`;
    if (ready(nextRow)) return `${next.resume ? "Resume" : "Play"}${what}`;
    if (coming(nextRow)) return lineOf(nextRow).text || "Waiting";
    return onPhone ? `Download${what}` : `Episode ${next.number} Is Not Ready`;
  });
  /** How far the next episode is, and what's left of it. */
  const nextPart = $derived(next?.resume && next.duration > 0 ? next.position / next.duration : null);
  const leftText = $derived(!next?.duration ? "" : nextPart === null ? minutes(next.duration) : `${minutes(next.duration - next.position)} left`);
  /** On the phone: the episodes it could get, and those it has. */
  const missingHere = $derived((view?.episodes ?? []).filter((e) => e.phone && (e.phone.state === "none" || e.phone.state === "failed")));
  const unwatchedMissing = $derived(missingHere.filter((e) => !e.watched));
  const here = $derived((view?.episodes ?? []).filter((e) => e.phone?.state === "ready"));

  function rowMenu(e: MouseEvent, ep: EpisodeRow) {
    e.preventDefault();
    e.stopPropagation();
    menu = { ep, x: Math.min(e.clientX, window.innerWidth - 240), y: Math.min(e.clientY, window.innerHeight - 280) };
  }

  async function act(fn: () => Promise<unknown>) {
    // Started before the menu closes: its buttons read the episode from the menu.
    const doing = fn();
    menu = null;
    try {
      await doing;
    } catch (e) {
      toast({ key: "showerr", state: "failed", title: "The change was not made", text: errorText(e) });
    }
    load();
  }

  async function chooseSubtitle(ep: EpisodeRow) {
    try {
      const path = await pickFile(`Subtitles for Episode ${ep.number}`, ["srt", "ass", "ssa", "vtt"], "Subtitles");
      if (!path) return;
      const name = path.split(/[\\/]/).pop() ?? "";
      toast({ key: "usesub", state: "working", title: "Syncing the file", text: name });
      await call("useSubtitle", { id: ep.id, path });
      toast({ key: "usesub", state: "done", title: "Subtitles synced", text: name });
    } catch (e) {
      toast({ key: "usesub", state: "failed", title: "The file could not be used", text: errorText(e) });
    }
    load();
  }

  async function search() {
    busy = true;
    try {
      const count = card?.episodes ?? 0;
      const [anilist, tmdb] = await Promise.allSettled([call<Anime[]>("searchAnilist", { query, count }), call<TmdbTitle[]>("searchTmdb", { query, count })]);
      found = anilist.status === "fulfilled" ? anilist.value : [];
      foundTmdb = tmdb.status === "fulfilled" ? tmdb.value : [];
      if (anilist.status === "rejected" && tmdb.status === "rejected") error = errorText(anilist.reason);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function rematch(a: Anime) {
    if (!card) return;
    const show = card.id;
    matching = false;
    await act(() => call("rematch", { id: show, anilistId: a.id }));
  }

  async function rematchTmdb(t: TmdbTitle) {
    if (!card) return;
    const show = card.id;
    matching = false;
    await act(() => call("rematch", { id: show, tmdbId: t.id }));
  }

  /** The anime this show could be listed under: every other one in the library, those whose name has what's typed. */
  const otherAnime = $derived.by(() => {
    if (!regrouping || !card) return [];
    const typed = regroupFilter.trim().toLowerCase();
    return animeOf(regrouping.shows.filter((s) => s.id !== card.id))
      .filter((a) => a.id !== card.series.id && (!typed || [a.title, a.native].some((t) => t.toLowerCase().includes(typed))))
      .sort((a, b) => a.title.localeCompare(b.title));
  });

  async function openRegroup() {
    regroupFilter = "";
    try {
      regrouping = await callKept<Library>("library");
    } catch (e) {
      toast({ key: "showerr", state: "failed", title: "Could not read the library", text: errorText(e) });
    }
  }

  /** Lists this show under the anime `to` (its key), on its own (0), or where AniList has it (null). */
  async function regroup(to: number | null) {
    if (!card) return;
    const show = card.id;
    regrouping = null;
    await act(() => call("moveShow", { id: show, to }));
  }

  async function freeSpace() {
    if (!card) return;
    try {
      const r = await call<{ episodes: number; bytes: number }>("freeSpace", { show: card.id });
      toast({ key: "free", state: "done", title: r.episodes ? `Freed ${bytes(r.bytes)}` : "Nothing to free", text: r.episodes ? `Deleted converted copies of ${plural(r.episodes, "watched episode")}. The original files are kept.` : "Only converted copies of watched episodes are deleted." });
    } catch (e) {
      toast({ key: "free", state: "failed", title: "Could not free up space", text: errorText(e) });
    }
    load();
  }

  const missing = $derived((view?.episodes ?? []).filter((e) => ["none", "nokey", "failed"].includes(e.subsState)).length);

  /** Who makes subtitles Jimaku doesn't have: "MAI-Transcribe", "ElevenLabs", "Whisper" (all three on OpenRouter) or "Kanaria". */
  const maker = $derived(view?.making.maker ?? "Kanaria");

  async function makeAll() {
    if (!card) return;
    try {
      const r = await call<{ queued: number }>("makeSubs", { show: card.id });
      toast({ key: "making", state: "info", title: `Making subtitles for ${plural(r.queued, "episode")}`, text: `With ${maker}, a few minutes per episode.` });
    } catch (e) {
      toast({ key: "making", state: "failed", title: "Could not make subtitles", text: errorText(e) });
    }
    load();
  }

  async function getKanaria() {
    try {
      await call("getKanaria");
      toast({ key: "kanaria", state: "working", title: "Downloading Kanaria", text: "Progress is shown in Downloads." }, 6000);
    } catch (e) {
      toast({ key: "kanaria", state: "failed", title: "Could not download Kanaria", text: errorText(e) });
    }
  }

  async function lookAgain() {
    if (!card) return;
    const show = card;
    toast({ key: "rescan", state: "working", title: "Looking for new episodes", text: show.folder });
    try {
      const r = await call<{ added: number }>("rescan", { id: show.id });
      toast({ key: "rescan", state: "done", title: r.added ? `Added ${plural(r.added, "episode")}` : "No new episodes", text: r.added ? "They are being prepared." : "" });
    } catch (e) {
      toast({ key: "rescan", state: "failed", title: "Could not read the folder", text: errorText(e) });
    }
    load();
  }

  /** Follows the show, so its new episodes download themselves, or stops. */
  async function follow(on: boolean) {
    if (!card) return;
    const show = card;
    if (on) toast({ key: "follow", state: "working", title: "Searching for new episodes", text: show.title });
    try {
      const r = await call<{ following: boolean; looked?: { like: string | null; started: number[] }; error?: string | null }>("follow", { show: show.id, on });
      const after = "New episodes are downloaded as they are released.";
      if (!r.following) toast({ key: "follow", state: "done", title: "Automatic downloads turned off", text: show.title });
      else if (r.error) toast({ key: "follow", state: "failed", title: "The search site could not be reached", text: `${r.error} The next attempt is in one hour.` });
      else if (!r.looked?.like) toast({ key: "follow", state: "info", title: "No release to follow", text: "None of the files is named after its release and episode, such as [Group] Show - 05." });
      else if (r.looked.started.length) toast({ key: "follow", state: "done", title: `Downloading ${r.looked.started.length > 1 ? "episodes" : "Episode"} ${r.looked.started.join(", ")}`, text: after });
      else toast({ key: "follow", state: "done", title: "Automatic downloads turned on", text: after });
    } catch (e) {
      toast({ key: "follow", state: "failed", title: "The change was not made", text: errorText(e) });
    }
    load();
  }

  /** What the page says when a show's rips aren't where Telly has them. */
  function awayText(m: MissingRips): string {
    if (m.folderMissing) return "The folder was not found. The drive may be disconnected, or the folder was moved.";
    if (m.missing === m.episodes) return "The video files were not found.";
    return m.missing === 1 ? `1 of ${m.episodes} video files was not found.` : `${m.missing} of ${m.episodes} video files were not found.`;
  }

  /** Asks which folder the show is in now, and shows what Telly finds of its rips there. */
  async function findFolder() {
    if (!card) return;
    const show = card;
    const folder = await pickFolder(`Folder of ${show.title}`);
    if (!folder) return;
    try {
      moving = await call<ShowMove>("relinkShow", { id: show.id, folder });
    } catch (e) {
      toast({ key: "relink", state: "failed", title: "Could not read the folder", text: errorText(e) });
    }
  }

  /** Points the show at the folder found, and its episodes at their rips there. */
  async function useFolder() {
    const found = moving;
    if (!found) return;
    moving = null;
    try {
      const done = await call<ShowMove>("relinkShow", { id: found.showId, folder: found.to, apply: true });
      const left = done.missing.map((m) => m.number).join(", ");
      const text = done.missing.length ? `Not found: ${done.missing.length === 1 ? "episode" : "episodes"} ${left}` : done.to;
      toast({ key: "relink", state: "done", title: `Found ${plural(done.found.length, "episode")}`, text });
    } catch (e) {
      toast({ key: "relink", state: "failed", title: "The folder was not changed", text: errorText(e) });
    }
    load();
  }

  async function remove() {
    const show = card;
    if (!show || !confirm(`Remove ${show.title} from the library?\n\nThe video files are kept. Converted copies and downloaded subtitles are deleted.`)) return;
    try {
      await call("removeShow", { id: show.id });
      goto("/");
    } catch (e) {
      toast({ key: "remove", state: "failed", title: `Could not remove ${show.title}`, text: errorText(e) });
    }
  }
</script>

<div class="page scroll">
  <PageTop back={card && card.series.parts > 1 ? `/anime?id=${card.series.id}` : "/"}>
    {#if card}
      <span class="more-box">
        <button type="button" class="round" class:on={more} aria-label="More" aria-haspopup="menu" aria-expanded={more} title="More" onclick={(e) => { e.stopPropagation(); menu = null; more = !more; }}><Icon name="more" /></button>
        {#if more}
          <div class="menu more-menu" role="menu">
            {#if onPhone}
              {#if missingHere.length}<button type="button" role="menuitem" onclick={() => get(unwatchedMissing.length ? unwatchedMissing : missingHere)}>Download {plural((unwatchedMissing.length ? unwatchedMissing : missingHere).length, "Episode")}</button>{/if}
              {#if here.length}<button type="button" role="menuitem" onclick={() => act(() => call("phoneRemove", { ids: here.map((e) => e.id) }))}>Remove {plural(here.length, "Download")}</button>{/if}
              {#if missingHere.length || here.length}<hr />{/if}
            {/if}
            {#if downloadsOn(settings) && !card.movie}
              <button type="button" role="menuitem" onclick={() => card && goto(`/downloads?show=${card.id}`)}>Find More Episodes</button>
              {#if view?.following}
                <button type="button" role="menuitem" onclick={() => follow(false)}>Stop Automatic Downloads</button>
              {:else if canFollow}
                <button type="button" role="menuitem" onclick={() => follow(true)}>Download New Episodes Automatically</button>
              {/if}
            {/if}
            {#if !onPhone}<button type="button" role="menuitem" onclick={lookAgain}>Check Folder for Episodes</button>{/if}
            <button type="button" role="menuitem" onclick={() => act(() => call("retrySubs", { show: card.id }))}>Search Subtitles Again</button>
            {#if !onPhone}
              <hr />
              <button type="button" role="menuitem" onclick={() => { matching = true; query = card?.titleRomaji || card?.title || ""; found = []; foundTmdb = []; search(); }}>Change Match…</button>
              <button type="button" role="menuitem" onclick={openRegroup}>Move to Another Series…</button>
              <button type="button" role="menuitem" onclick={freeSpace}>Free Up Space</button>
              <hr />
              <button type="button" role="menuitem" class="bad" onclick={remove}>Remove from Library…</button>
            {/if}
          </div>
        {/if}
      </span>
    {/if}
  </PageTop>

  {#if error && !(onPhone && app.phone && !app.phone.pc)}<p class="err">{error}</p>{/if}
  {#if onPhone && app.phone && !app.phone.pc}<PhoneConnect />{/if}
  {#if card}
    {#snippet band()}
      {#if nextRow}<Band text={nextText} sub={leftText} part={nextPart} icon={ready(nextRow) || !onPhone ? "play" : "download"} busy={coming(nextRow)} disabled={coming(nextRow) || (!onPhone && !ready(nextRow))} onclick={() => nextRow && play(nextRow)} />{/if}
    {/snippet}
    <div class="cols">
      <ShowHead
        cover={card.cover}
        color={card.coverColor}
        native={card.titleNative}
        title={card.title}
        caption={card.coverCaption}
        {about}
        band={next && nextRow ? band : undefined}
        lines={[
          [card.year, card.movie ? "Movie" : card.anilistEpisodes && card.anilistEpisodes > card.episodes ? `${card.episodes} of ${card.anilistEpisodes} episodes` : plural(card.episodes, "episode")].filter(Boolean).join(", "),
          completion?.finishedAt ? `Finished ${date.format(completion.finishedAt)}${completion.rewatches.length === 1 ? `, rewatched ${date.format(completion.rewatches[0])}` : completion.rewatches.length ? `, rewatched ${completion.rewatches.length} times` : ""}` : "",
        ]}
      >
        {#if downloadsOn(settings) && !card.movie && card.anilistEpisodes && card.anilistEpisodes > card.episodes}<a class="btn big quiet" href="/downloads?show={card.id}"><Icon name="download" /><span>Find More Episodes</span></a>{/if}
        {#if !onPhone}<button type="button" class="btn big quiet" onclick={() => card && goto(`/premine?show=${card.id}`)} title="Create Anki cards for the words of this show"><Icon name="card" /><span>Premine</span></button>{/if}
      </ShowHead>

      {#if !onPhone && view?.ripsMissing}
        <div class="notice">
          <span>{awayText(view.ripsMissing)}</span>
          <button type="button" class="btn small quiet" onclick={findFolder}>Find Folder…</button>
        </div>
      {/if}
      {#if !onPhone && card.subsReady < card.episodes}
        <div class="notice"><span class="spin"></span><span>Searching for subtitles, {card.subsReady} of {card.episodes} done</span></div>
      {:else if !onPhone && missing > 0}
        <div class="notice">
          <span>{plural(missing, "episode")} without subtitles</span>
          {#if view?.making.ready}
            <button type="button" class="btn small quiet" onclick={makeAll} title="Subtitles made with speech recognition by {maker}">Make Subtitles</button>
          {:else if view?.making.needsModel}
            <button type="button" class="btn small quiet" onclick={getKanaria} title="Kanaria makes subtitles with speech recognition on this computer (287 MB)">Download Kanaria</button>
          {/if}
        </div>
      {/if}
      {#if !onPhone && card.anilistEpisodes && card.episodes > card.anilistEpisodes}
        <div class="notice"><span>The folder has {card.episodes} episodes, but AniList lists {card.anilistEpisodes}. Change Match can correct this.</span></div>
      {/if}

      <div class="eps">
        {#each episodes as ep (ep.id)}
          {@const l = lineOf(ep)}
          <div class="ep" class:watched={ep.watched} class:now={ep.id === next?.episodeId} role="presentation" oncontextmenu={(e) => rowMenu(e, ep)}>
            <button type="button" class="ep-main" onclick={() => play(ep)} title={onPhone ? undefined : ep.file}>
              <span class="ep-n">{card.movie ? "" : ep.number}</span>
              <span class="ep-text">
                <b>{card.movie ? card.title : `Episode ${ep.number}`}</b>
                <small class:bad={l.tone === "bad"} class:warn={l.tone === "warn"} title={onPhone ? undefined : subsHelp(ep.subsState, ep.subsDetail, ep.subsFile, maker)}>{l.text}</small>
                {#if l.bar !== null}<span class="bar"><i style:width="{Math.round(l.bar * 100)}%"></i></span>{/if}
              </span>
              {#if ep.words?.uses && ep.words.known}<span class="ep-known" title="{ep.words.known} of {ep.words.uses} words">{Math.round((100 * ep.words.known) / ep.words.uses)}% known</span>{/if}
            </button>
            {#if ready(ep)}
              <button type="button" class="ep-act ok" aria-label="Episode {ep.number}: more" title={onPhone ? "On This Phone" : "More"} onclick={(e) => rowMenu(e, ep)}><Icon name="check" /></button>
            {:else if coming(ep)}
              <button type="button" class="ep-act" aria-label="Episode {ep.number}: more" title="More" onclick={(e) => rowMenu(e, ep)}><span class="spin"></span></button>
            {:else if ep.phone}
              <button type="button" class="ep-act" aria-label="Download Episode {ep.number}" title="Download" onclick={() => get([ep])}><Icon name="download" /></button>
            {:else}
              <button type="button" class="ep-act bad" aria-label="Episode {ep.number}: more" title="More" onclick={(e) => rowMenu(e, ep)}><Icon name="warn" /></button>
            {/if}
          </div>
        {/each}
      </div>
      {#if !onPhone}<p class="muted folder">{card.folder}</p>{/if}
    </div>
  {/if}
</div>

{#if menu}
  {@const ep = menu.ep}
  <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px" role="menu">
    {#if ready(ep)}<button type="button" role="menuitem" onclick={() => goto(`/watch?ep=${ep.id}`)}>Play</button>{/if}
    <button type="button" role="menuitem" onclick={() => act(() => call("markWatched", { id: ep.id, watched: !ep.watched }))}>{ep.watched ? "Mark as Unwatched" : "Mark as Watched"}</button>
    {#if ep.phone}
      {#if ready(ep)}<button type="button" role="menuitem" onclick={() => act(() => call("phoneRemove", { ids: [ep.id] }))}>Remove Download</button>
      {:else if coming(ep)}<button type="button" role="menuitem" onclick={() => act(() => call("phoneRemove", { ids: [ep.id] }))}>Cancel Download</button>
      {:else}<button type="button" role="menuitem" onclick={() => get([ep])}>Download</button>{/if}
    {:else}
      <button type="button" role="menuitem" onclick={() => chooseSubtitle(ep)}>Use Subtitle File…</button>
      <button type="button" role="menuitem" onclick={() => act(() => call("retrySubs", { id: ep.id }))}>Search Subtitles Again</button>
      {#if view?.making.ready}
        <button type="button" role="menuitem" onclick={() => act(() => call("makeSubs", { id: ep.id }))}>Make Subtitles with {maker}</button>
      {/if}
      {#if ep.mediaState === "failed" || ep.mediaState === "ready"}
        <button type="button" role="menuitem" onclick={() => act(() => call("retryMedia", { id: ep.id }))}>Convert Again</button>
      {/if}
    {/if}
  </div>
{/if}

{#if moving}
  {@const total = moving.found.length + moving.missing.length}
  <div class="modal-bg" role="presentation" onclick={(e) => e.target === e.currentTarget && (moving = null)}>
    <div class="sheet" role="dialog" aria-modal="true" aria-label="Find Folder">
      <div class="mv-head">
        <h3>{moving.found.length} of {plural(total, "episode")} found</h3>
        <p class="sheet-note mono">{moving.to}</p>
      </div>
      {#if moving.missing.length}
        <div class="mv-missing">
          <p class="sheet-note">Not found:</p>
          <ul class="mv-list scroll">
            {#each moving.missing as m (m.id)}
              <li><span class="ep-n">{m.number}</span><span class="mono" title={m.path}>{m.path.split(/[\\/]/).pop()}</span></li>
            {/each}
          </ul>
        </div>
      {/if}
      <p class="sheet-note">
        {moving.found.length
          ? "Progress, cards and subtitles are kept. The files are not moved."
          : "No episodes of this show are in this folder."}
      </p>
      <div class="sheet-foot">
        <button type="button" class="btn quiet" onclick={() => (moving = null)}>Cancel</button>
        <button type="button" class="btn quiet" onclick={findFolder}>Choose Another Folder…</button>
        <button type="button" class="btn" disabled={!moving.found.length} onclick={useFolder}>Use This Folder</button>
      </div>
    </div>
  </div>
{/if}

{#if regrouping && card}
  <div class="modal-bg" role="presentation" onclick={(e) => e.target === e.currentTarget && (regrouping = null)}>
    <div class="sheet" role="dialog" aria-modal="true" aria-label="Move to Another Series">
      <input class="input" bind:value={regroupFilter} placeholder="Search" aria-label="Search the library" />
      <div class="results scroll">
        {#if view?.seriesMoved}
          <button type="button" class="result plain" onclick={() => regroup(null)}><span class="r-body"><span class="r-en">Use the AniList Grouping</span></span></button>
        {/if}
        {#if card.series.parts > 1}
          <button type="button" class="result plain" onclick={() => regroup(0)}><span class="r-body"><span class="r-en">Separate Series</span></span></button>
        {/if}
        {#each otherAnime as a (a.id)}
          <button type="button" class="result plain" onclick={() => regroup(a.id)}>
            <span class="r-body">
              <span class="r-en">{a.title}</span>
              <span class="r-meta">{a.parts.length > 1 ? partsText(a.parts) : a.native}</span>
            </span>
          </button>
        {/each}
      </div>
      <div class="sheet-foot"><button type="button" class="btn quiet" onclick={() => (regrouping = null)}>Cancel</button></div>
    </div>
  </div>
{/if}

{#if matching}
  <div class="modal-bg" role="presentation" onclick={(e) => e.target === e.currentTarget && (matching = false)}>
    <div class="sheet" role="dialog" aria-modal="true" aria-label="Change Match">
      <form class="searchrow" onsubmit={(e) => { e.preventDefault(); search(); }}>
        <input class="input grow" bind:value={query} aria-label="Search AniList and TMDB" />
        <button type="submit" class="btn" disabled={busy}>{busy ? "Searching…" : "Search"}</button>
      </form>
      <div class="results scroll">
        {#each found as a (a.id)}
          <button type="button" class="result" onclick={() => rematch(a)}>
            {#if a.cover}<img src={a.cover} alt="" />{:else}<span class="noimg"></span>{/if}
            <span class="r-body">
              <span class="r-jp" lang="ja">{a.native || a.romaji}</span>
              <span class="r-en">{a.english || a.romaji}</span>
              <span class="r-meta">{[a.format, a.year, a.episodes ? `${a.episodes} episodes` : ""].filter(Boolean).join(", ")}</span>
            </span>
          </button>
        {/each}
        {#if foundTmdb.length}
          <div class="r-source">Dramas and movies from TMDB</div>
          {#each foundTmdb as t (t.id)}
            <button type="button" class="result" onclick={() => rematchTmdb(t)}>
              {#if t.cover}<img src={t.cover} alt="" />{:else}<span class="noimg"></span>{/if}
              <span class="r-body">
                <span class="r-jp" lang="ja">{t.native || t.english}</span>
                <span class="r-en">{t.english}</span>
                <span class="r-meta">{[t.format === "MOVIE" ? "Movie" : "Series", t.year].filter(Boolean).join(", ")}</span>
              </span>
            </button>
          {/each}
        {/if}
      </div>
      <div class="sheet-foot"><button type="button" class="btn quiet" onclick={() => (matching = false)}>Cancel</button></div>
    </div>
  </div>
{/if}

<style>
  .cols { max-width: 860px; }
  .notice { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 14px; margin-bottom: 10px; padding: 12px 16px; border-radius: var(--card); background: var(--surface); font-size: 14px; color: var(--ink-2); }
  .notice .btn { margin-left: auto; background: var(--sunk); }
  .more-box { position: relative; }
  .more-menu { position: absolute; top: calc(100% + 8px); right: 0; width: max-content; max-width: calc(100vw - 32px); }
  .eps { border-top: 1px solid var(--rule); }
  /* Rows off screen aren't laid out or painted until they're scrolled to. */
  .ep { display: flex; align-items: center; border-bottom: 1px solid var(--rule); content-visibility: auto; contain-intrinsic-size: auto 64px; }
  .ep-main { all: unset; flex: 1; min-width: 0; display: flex; align-items: center; gap: 14px; min-height: 64px; box-sizing: border-box; padding: 9px 0; cursor: pointer; -webkit-tap-highlight-color: transparent; }
  .ep-main:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; border-radius: 10px; }
  .ep-n { flex: none; width: 24px; text-align: center; font-weight: 600; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  .ep.now .ep-text b, .ep.now .ep-n { color: var(--accent); }
  .ep-n:empty { display: none; }
  .ep-text { flex: 1; min-width: 0; display: grid; gap: 2px; }
  .ep-text b { font-weight: 700; }
  .watched .ep-text b { color: var(--ink-3); }
  .ep-main:hover b { color: var(--accent); }
  .ep-text small { font-size: 13px; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  .ep-text small.warn { color: var(--warn); }
  .ep-text small.bad { color: var(--bad); }
  .ep-text .bar { margin-top: 5px; }
  .ep-known { flex: none; font-size: 13px; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  @media (max-width: 599px) { .ep-known { display: none; } }
  .ep-act { flex: none; display: grid; place-items: center; width: var(--tap); height: var(--tap); margin-right: -10px; padding: 0; border: 0; border-radius: 50%; background: none; color: var(--ink-3); cursor: pointer; }
  .ep-act:hover { background: var(--surface); }
  .ep-act.ok { color: var(--ok); }
  .ep-act.bad { color: var(--bad); }
  .ep-act :global(svg) { width: 21px; height: 21px; }
  .folder { margin-top: 18px; overflow-wrap: anywhere; }
  .mv-head { display: grid; gap: 4px; }
  .mv-head h3 { font: 600 17px/1.3 var(--font-ui); }
  .mv-missing { display: grid; gap: 6px; }
  .mv-list { display: grid; max-height: 220px; overflow: auto; margin: 0; padding: 0; border-top: 1px solid var(--rule); }
  .mv-list li { list-style: none; display: grid; grid-template-columns: 44px minmax(0, 1fr); gap: 12px; padding: 7px 6px; border-bottom: 1px solid var(--rule); font-size: 13px; }
  .mv-list .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ep-n { font-variant-numeric: tabular-nums; }
  .searchrow { display: flex; gap: 8px; }
  .results { display: grid; gap: 4px; max-height: 460px; overflow: auto; }
  .result { all: unset; display: grid; grid-template-columns: 46px minmax(0, 1fr); gap: 12px; align-items: center; padding: 6px; border-radius: 6px; cursor: pointer; }
  .result:hover { background: var(--sunk); }
  .result:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .result.plain { grid-template-columns: minmax(0, 1fr); padding: 9px 8px; }
  .result img, .result .noimg { width: 46px; aspect-ratio: 135 / 190; object-fit: cover; border-radius: 2px; background: var(--sunk); display: block; }
  .r-body { display: grid; gap: 2px; min-width: 0; }
  .r-jp { font: 700 15px/1.25 var(--font-jp-title); }
  .r-en { font-size: 13px; }
  .r-meta { font-size: 12px; color: var(--ink-3); }
  .r-source { padding: 12px 6px 4px; font-size: 12px; font-weight: 600; color: var(--ink-3); }
</style>
