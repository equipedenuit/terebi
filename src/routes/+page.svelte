<script module lang="ts">
  type Tab = "all" | "watching" | "finished";
  /** The tab chosen last, kept while Telly is open: coming back from a show keeps it. */
  let lastTab: Tab = "all";
  let lastTop = 0;
  /** The anime opened last: its cover glides back to its place. */
  let lastOpen = "";
</script>

<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, tick } from "svelte";
  import AddSheet from "$lib/AddSheet.svelte";
  import Cover from "$lib/Cover.svelte";
  import Icon from "$lib/Icon.svelte";
  import LibraryFilter from "$lib/LibraryFilter.svelte";
  import PageTop from "$lib/PageTop.svelte";
  import PhoneConnect from "$lib/PhoneConnect.svelte";
  import { call, callKept, errorText, kept, mediaUrl, pickFolder, setWindowTitle, type Library, type Settings, type ShowCard } from "$lib/api";
  import { clock } from "$lib/format";
  import { applied, libraryChoices, listed as listedBy, listingOf, NO_FILTERS, statusOf } from "$lib/listing";
  import { pad } from "$lib/pad.svelte";
  import { onPhone } from "$lib/phone";
  import { isPlannedCard, loadPlanned, planned, plannedCard, removePlanned } from "$lib/planned.svelte";
  import { onSecond, second, showSecond } from "$lib/second.svelte";
  import { animeOf, coverLine, playable, type AnimeCard } from "$lib/series";
  import { app } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";

  let lib = $state.raw<Library | null>(kept<Library>("library"));
  let error = $state("");
  let adding = $state<string | null>(null);
  let menu = $state<{ anime: AnimeCard; x: number; y: number } | null>(null);
  let tab = $state<Tab>(lastTab);
  let box = $state<HTMLElement | null>(null);

  async function load() {
    // The phone has nothing to show before it knows its PC.
    if (onPhone && app.phone && !app.phone.pc) return;
    loadPlanned();
    try {
      lib = await callKept<Library>("library");
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(() => {
    app.dark = false;
    setWindowTitle("Terebi");
    tick().then(() => box && (box.scrollTop = lastTop));
    // /?add=<folder> opens Add Folder on that folder (handy for testing in a browser).
    const folder = page.url.searchParams.get("add");
    if (folder) adding = folder;
    let timer: ReturnType<typeof setTimeout>;
    // Stopped when the page is left, even with an answer on its way.
    let stopped = false;
    const loop = async () => {
      await load();
      if (stopped) return;
      const busy = lib?.shows.some((s) => s.phone?.getting || (!s.phone && (s.status === "getting" || s.subsReady < s.episodes))) ?? false;
      timer = setTimeout(loop, busy || !lib ? 2000 : 8000);
    };
    loop();
    const close = () => (menu = null);
    window.addEventListener("click", close);
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
    // Each show's share of known words is brought up to date with Anki as it is now.
    if (!onPhone) call("wordShares").catch(() => {});
    return () => {
      stopped = true;
      clearTimeout(timer);
      window.removeEventListener("click", close);
    };
  });

  // An anime is listed once, with its seasons and movies inside (series.ts).
  // Those added without episodes are listed with them.
  const shows = $derived(animeOf([...(lib?.shows ?? []), ...planned.list.map(plannedCard)]));

  // Which of the Library's shows are listed, and in what order: what its Filter chooses (listing.ts). Kept in Settings.
  let settings = $state<Settings>(kept<Settings>("settings") ?? {});
  const libraries = $derived(lib?.libraries ?? []);
  /** The libraries the Filter can leave out. */
  const choices = $derived(libraryChoices(libraries, shows));
  // How far you are is the tabs' to choose.
  const listing = $derived({ ...listingOf(settings, choices), withoutStatus: [] });

  function choose(key: string, value: unknown) {
    settings = { ...settings, [key]: value };
    call("setSetting", { key, value }).catch(() => {});
  }

  /** Everything the Filter left out is listed again; its order stays. */
  function clear() {
    for (const [key, value] of Object.entries(NO_FILTERS)) choose(key, value);
  }

  /** Every anime the Filter leaves in. */
  const filtered = $derived(listedBy(shows, listing, libraries));
  const listed = $derived(tab === "all" ? filtered : filtered.filter((a) => statusOf(a) === tab));
  const tabs = $derived<[Tab, string, number][]>([
    ["all", "All", filtered.length],
    ["watching", "Watching", filtered.filter((a) => statusOf(a) === "watching").length],
    ["finished", "Finished", filtered.filter((a) => statusOf(a) === "finished").length],
  ]);

  /** Where an anime's cover leads: its one show's page, or its own page of seasons and movies. */
  const pageOf = (a: AnimeCard) => (isPlannedCard(a.current) ? `/entry?id=${a.current.anilistId}` : a.parts.length === 1 ? `/show?id=${a.parts[0].id}` : `/anime?id=${a.id}`);

  /** The show watched last, whose next episode the band at the top plays. */
  const going = $derived((lib?.shows ?? []).filter((s) => s.next && s.lastWatchedAt && s.status !== "finished").sort((a, b) => (b.lastWatchedAt ?? 0) - (a.lastWatchedAt ?? 0))[0]);
  const partOf = (s: ShowCard) => (s.next?.resume && s.next.duration ? s.next.position / s.next.duration : 0);

  /** How much of an anime you've watched, from 0 to 1. */
  function seen(a: AnimeCard): number {
    const all = a.parts.reduce((n, p) => n + p.episodes, 0);
    return all ? (a.parts.reduce((n, p) => n + p.watched, 0) + partOf(a.current)) / all : 0;
  }
  function glide(e: MouseEvent, a: AnimeCard) {
    lastOpen = String(a.id);
    box?.querySelectorAll<HTMLElement>(".gl").forEach((g) => (g.style.viewTransitionName = ""));
    const cover = (e.currentTarget as HTMLElement).querySelector<HTMLElement>(".gl");
    if (cover) cover.style.viewTransitionName = "cover";
  }

  async function add() {
    const folder = await pickFolder("Add Folder");
    if (folder) adding = folder;
  }

  /** The pointer is on an anime: its page is fetched now, to be there on the click. */
  function ahead(a: AnimeCard) {
    if (isPlannedCard(a.current)) return;
    callKept("show", { id: a.current.id }).catch(() => {});
  }

  function context(e: MouseEvent, a: AnimeCard) {
    e.preventDefault();
    e.stopPropagation();
    menu = { anime: a, x: Math.min(e.clientX, innerWidth - 230), y: Math.min(e.clientY, innerHeight - 120) };
  }

  async function remove(s: ShowCard) {
    menu = null;
    if (!confirm(`Remove ${s.title} from the library?\n\nThe video files are kept. Converted copies and downloaded subtitles are deleted.`)) return;
    try {
      await call("removeShow", { id: s.id });
    } catch (e) {
      toast({ key: "remove", state: "failed", title: `Could not remove ${s.title}`, text: errorText(e) });
    }
    load();
  }

  // A second screen offers what's being watched that's on the phone, and plays what's touched there.
  $effect(() => {
    if (!second.on) return;
    showSecond(
      "watching",
      (lib?.shows ?? [])
        .filter((s) => s.next?.onPhone)
        .sort((a, b) => (b.lastWatchedAt ?? 0) - (a.lastWatchedAt ?? 0))
        .map((s) => {
          const n = s.next!;
          return { episode: n.episodeId, title: s.title, label: `${s.movie ? "Movie" : `Episode ${n.number}`}${n.resume ? `, from ${clock(n.position)}` : ""}`, cover: mediaUrl(`/cover/${s.id}`) };
        }),
    );
  });
  onMount(() => onSecond((touched) => touched.type === "watch" && goto(`/watch?ep=${touched.episode}`)));
</script>

<div class="page scroll" bind:this={box} onscroll={() => (lastTop = box?.scrollTop ?? 0)}>
  <PageTop title="Terebi" logo>
    {#if shows.length}<LibraryFilter {listing} libraries={choices} shown={filtered.length} total={shows.length} onchoose={choose} onclear={clear} />{/if}
    {#if !onPhone}<button type="button" class="round" aria-label="Add Folder…" title="Add Folder…" onclick={add}><Icon name="plus" /></button>{/if}
    <a class="round" href="/settings" aria-label="Settings" title="Settings"><Icon name="gear" /></a>
  </PageTop>

  {#if lib && !onPhone && (!lib.setup.ffmpeg || !lib.setup.jimaku)}
    <p class="setup">
      {#if !lib.setup.ffmpeg}<span>FFmpeg is missing. It is needed to play and convert videos.</span>{/if}
      {#if !lib.setup.jimaku}<span>A Jimaku API key is needed to find subtitles.</span>{/if}
      <a href="/settings" class="link-btn">Open Settings</a>
    </p>
  {/if}
  {#if error && !(onPhone && !app.phone?.pc)}<p class="err">{error}</p>{/if}

  {#if onPhone && app.phone && !app.phone.pc}
    <PhoneConnect />
  {:else if lib && !shows.length}
    <div class="none">
      <h2>No Shows Yet</h2>
      <p>Search for a show to add or download it{onPhone ? "" : ", or add a folder of videos"}.</p>
      <div class="none-acts">
        <a class="btn" href="/search"><Icon name="search" /><span>Search</span></a>
        {#if !onPhone}<button type="button" class="btn quiet" onclick={add}><Icon name="plus" /><span>Add Folder…</span></button>{/if}
      </div>
    </div>
  {:else if lib}
    {#if going?.next}
      <a class="go" href={playable(going) ? `/watch?ep=${going.next.episodeId}` : `/show?id=${going.id}`}>
        <span class="go-cv"><Cover cover={going.cover} color={going.coverColor} native={going.titleNative} title={going.title} /></span>
        <span class="go-text"><b>{going.title}</b><small>{going.movie ? "Movie" : `Episode ${going.next.number} of ${Math.max(going.episodes, going.anilistEpisodes ?? 0)}`}</small><span class="b-bar"><i style:width="{Math.round(partOf(going) * 100)}%"></i></span></span>
        <Icon name={playable(going) || !onPhone ? "play" : "download"} />
      </a>
    {/if}
    <div class="chips" role="group" aria-label="Show">
      {#each tabs as [id, name, n] (id)}
        <button type="button" aria-pressed={tab === id} onclick={() => (lastTab = tab = id)}>{name}<small>{n}</small></button>
      {/each}
    </div>
    {#if onPhone && app.phone && !app.phone.reachable}<p class="muted away">Offline. Downloaded episodes can be played.</p>{/if}
    {#if listed.length}
      <div class="covers">
        {#each listed as a (a.id)}
          {@const s = a.parts[0]}
          <a class="card banded" href={pageOf(a)} onclick={(e) => glide(e, a)} onpointerenter={() => ahead(a)} oncontextmenu={(e) => context(e, a)}>
            <span class="gl" style:view-transition-name={String(a.id) === lastOpen ? "cover" : null}><Cover cover={s.cover} color={s.coverColor} native={a.native} title={a.title} caption={s.coverCaption} /></span>
            <span class="cover-band" class:ready={playable(a.current)}><span class="t" title={a.title}>{a.title}</span><span class="m">{coverLine(a)}</span>{#if statusOf(a) === "watching"}<span class="b-bar"><i style:width="{Math.round(seen(a) * 100)}%"></i></span>{/if}</span>
          </a>
        {/each}
      </div>
    {:else if applied(listing)}
      <p class="empty">No shows match the filters. <button type="button" class="link-btn" onclick={clear}>Clear Filters</button></p>
    {:else}
      <p class="empty">{tab === "watching" ? "No shows in progress." : "No finished shows."}</p>
    {/if}
  {:else if !error}
    <p class="muted"><span class="spin"></span></p>
  {/if}
  {#if pad.used}<p class="muted keys">D-pad: move, A: select, B: back, right stick: scroll</p>{/if}
</div>

{#if menu}
  {@const one = menu.anime.parts.length === 1}
  {@const now = menu.anime.current}
  <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px" role="menu">
    {#if playable(now)}
      <button type="button" role="menuitem" onclick={() => now.next && goto(`/watch?ep=${now.next.episodeId}`)}>{now.movie ? "Play" : `Play Episode ${now.next?.number}`}</button>
    {/if}
    <button type="button" role="menuitem" onclick={() => menu && goto(pageOf(menu.anime))}>{isPlannedCard(now) ? "Open" : one ? "Show Episodes" : "Show Seasons and Movies"}</button>
    {#if isPlannedCard(now)}
      <button type="button" role="menuitem" class="bad" onclick={() => { const p = planned.list.find((e) => e.id === now.anilistId); if (p) removePlanned(p); }}>Remove from Library</button>
    {:else if one && !onPhone}
      <button type="button" role="menuitem" class="bad" onclick={() => menu && remove(menu.anime.parts[0])}>Remove from Library…</button>
    {/if}
  </div>
{/if}

{#if adding}
  <AddSheet folder={adding} onclose={() => (adding = null)} onadded={() => { adding = null; load(); }} />
{/if}

<style>
  .setup { display: flex; flex-wrap: wrap; gap: 6px 14px; align-items: baseline; padding: 12px 16px; margin: 0 0 18px; border-radius: var(--card); background: var(--surface); font-size: 14px; color: var(--ink-2); }
  .none { display: grid; gap: 10px; padding: 12vh 0; justify-items: center; text-align: center; color: var(--ink-2); }
  .none h2 { font: 700 22px/1.25 var(--font-ui); color: var(--ink); }
  .none-acts { display: flex; gap: 10px; margin-top: 10px; }
  a.btn { text-decoration: none; }
  .away { margin: -6px 0 14px; }
  .gl { display: block; }
  .card { min-width: 0; color: inherit; text-decoration: none; -webkit-tap-highlight-color: transparent; }
  .card :global(.cv) { transition: filter .15s; }
  .card:hover :global(.cv) { filter: brightness(1.08); }
  .card:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
  /* The cover stands a little out of its band. */
  .go { position: relative; display: flex; align-items: center; gap: 14px; height: 60px; margin: 28px calc(-1 * var(--side)) 24px; padding: 0 20px 0 var(--side); transition: transform .18s var(--ease); background: var(--btn); color: var(--btn-ink); text-decoration: none; -webkit-tap-highlight-color: transparent; }
  .go:active { transform: scale(.985); }
  @media (min-width: 900px) { .go { margin-inline: 0; border-radius: 10px; } }
  .go:hover { background: var(--btn-hover); }
  .go:focus-visible { outline-offset: -4px; outline-color: var(--btn-ink); }
  .go-cv { flex: none; width: 60px; --cv-radius: 6px; box-shadow: 0 1px 5px rgba(0, 0, 0, .35); }
  .go-text { flex: 1; min-width: 0; display: grid; }
  .go-text b { font: 700 16px/1.3 var(--font-ui); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .go-text small { font-size: 14px; }
  .go-text .b-bar { margin-top: 4px; }
  .go > :global(svg) { flex: none; width: 24px; height: 24px; }
  .keys { margin-top: 22px; text-align: center; }
</style>
