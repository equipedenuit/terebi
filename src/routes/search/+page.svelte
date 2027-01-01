<script lang="ts">
  // The search: shows in the library, lines in their subtitles, and anime on
  // AniList to add to the library or download.
  import { replaceState } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import Cover from "$lib/Cover.svelte";
  import Icon from "$lib/Icon.svelte";
  import PageTop from "$lib/PageTop.svelte";
  import Scene from "$lib/Scene.svelte";
  import { callKept, errorText, kept, mediaUrl, setWindowTitle, type FoundLine, type Library, type LineSearch, type Pick, type Settings, type ShowCard } from "$lib/api";
  import { clock, plural } from "$lib/format";
  import { onPhone } from "$lib/phone";
  import { addPlanned, entryLink, isPlanned, loadPlanned } from "$lib/planned.svelte";
  import { animeOf, coverLine } from "$lib/series";
  import { findLines, findOnAniList, findShows, groupLines, pickMeta } from "$lib/search";
  import { app } from "$lib/state.svelte";

  let field = $state<HTMLInputElement | null>(null);

  type Kind = "all" | "shows" | "lines" | "anilist";
  let kind = $state<Kind>("all");
  let lib = $state.raw<Library | null>(kept<Library>("library"));
  let settings = $state<Settings>(kept<Settings>("settings") ?? {});

  // What's found, and for which words.
  let shows = $state.raw<{ for: string; list: ShowCard[] } | null>(null);
  let lines = $state.raw<{ for: string; found: LineSearch } | null>(null);
  let anilist = $state.raw<{ for: string; picks: Pick[]; error: string } | null>(null);

  /** The shows whose every line is listed. */
  let opened = $state<Record<number, boolean>>({});
  /** The scene playing: the lines as they were listed when it opened, and which of them it's of. */
  let scene = $state<{ lines: FoundLine[]; at: number } | null>(null);
  /** The line the drop-down under the search opened, as "episode-line", played once it's found. */
  let asked = page.url.searchParams.get("line");

  const q = $derived(app.search.trim());
  /** Whether the library is in: the search is made again once it is, and not each time it changes. */
  const haveLib = $derived(lib !== null);

  onMount(() => {
    app.dark = false;
    app.search = page.url.searchParams.get("q") ?? "";
    if (!app.search && !onPhone) field?.focus();
    loadPlanned();
    callKept<Library>("library").then((l) => (lib = l)).catch(() => {});
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
  });

  $effect(() => {
    const text = q;
    // Asked again once the library is in, on a first visit with nothing kept (and not as it changes after,
    // which would close the scene playing).
    void haveLib;
    setWindowTitle(text ? `${text} — Terebi` : "Search — Terebi");
    if (!text) return;
    const timer = setTimeout(async () => {
      if (page.url.searchParams.get("q") !== text) replaceState(`/search?q=${encodeURIComponent(text)}`, {});
      const all = lib?.shows ?? [];
      // The phone has the subtitles of a few episodes only.
      const found = onPhone ? Promise.resolve<LineSearch>({ lines: [], shows: {} }) : findLines(text);
      findOnAniList(text)
        .then((picks) => q === text && (anilist = { for: text, picks, error: "" }))
        .catch((e) => q === text && (anilist = { for: text, picks: [], error: errorText(e) }));
      const named = await findShows(all, text);
      if (q !== text) return;
      shows = { for: text, list: named };
      const answer = await found;
      if (q !== text) return;
      lines = { for: text, found: answer };
      opened = {};
      scene = null;
    }, 250);
    return () => clearTimeout(timer);
  });

  const named = $derived(shows?.for === q ? shows.list : null);
  const groups = $derived(lines?.for === q ? groupLines(lines.found, lib?.shows ?? []) : null);
  const picks = $derived(anilist?.for === q ? anilist : null);
  const allLines = $derived((groups ?? []).flatMap((g) => g.lines));
  const lineCount = $derived((groups ?? []).reduce((n, g) => n + g.total, 0));
  /** A show with many lines lists a few until it's opened. */
  const listedOf = (g: { show: ShowCard; lines: FoundLine[] }) => (g.lines.length > 8 && !opened[g.show.id] ? g.lines.slice(0, 6) : g.lines);
  const nothing = $derived(!!named && !!groups && !!picks && !named.length && !groups.length && !picks.picks.length);

  // The line the drop-down opened plays as soon as it's listed.
  $effect(() => {
    if (!asked || !groups || !lib) return;
    const at = allLines.findIndex((l) => `${l.episodeId}-${l.line}` === asked);
    asked = null;
    if (at >= 0) scene = { lines: allLines, at };
  });

  const show = (k: Kind) => kind === "all" || kind === k;
</script>

<div class="page scroll">
  <PageTop title="Search" />
  <form class="find" role="search" onsubmit={(e) => { e.preventDefault(); field?.blur(); }}>
    <Icon name="search" />
    <input id="search" type="search" autocomplete="off" bind:this={field} bind:value={app.search} placeholder={onPhone ? "Anime" : "Anime or subtitle line"} aria-label="Search" />
  </form>

  {#if !q}
    <div class="links">
      <a href="/recommended"><Icon name="library" /><span>Recommendations</span></a>
      <a href="/downloads"><Icon name="download" /><span>Search for Releases</span></a>
    </div>
  {:else}
    <div class="chips" role="group" aria-label="Show">
      <button type="button" aria-pressed={kind === "all"} onclick={() => (kind = "all")}>All</button>
      <button type="button" aria-pressed={kind === "shows"} onclick={() => (kind = "shows")}>Library{#if named}<small>{named.length}</small>{/if}</button>
      {#if !onPhone}<button type="button" aria-pressed={kind === "lines"} onclick={() => (kind = "lines")}>Lines{#if groups}<small>{lineCount.toLocaleString("en-GB")}</small>{/if}</button>{/if}
      <button type="button" aria-pressed={kind === "anilist"} onclick={() => (kind = "anilist")}>AniList{#if picks && !picks.error}<small>{picks.picks.length}</small>{/if}</button>
    </div>
    {#if nothing}<p class="empty">No results for “{q}”.</p>{/if}

    {#if show("shows") && named && (named.length || kind === "shows")}
      <section>
        <h2 class="h2">Library</h2>
        {#if named.length}
          <div class="covers">
            {#each named as s (s.id)}
              <a class="card" href="/show?id={s.id}">
                <Cover cover={s.cover} color={s.coverColor} native={s.titleNative} title={s.title} caption={s.coverCaption} />
                <span class="t" title={s.title}>{s.title}</span>
                <span class="m">{coverLine(animeOf([s])[0])}</span>
              </a>
            {/each}
          </div>
        {:else}
          <p class="empty">No shows found.</p>
        {/if}
      </section>
    {/if}

    {#if show("lines") && groups && (groups.length || kind === "lines")}
      <section>
        <h2 class="h2">Lines</h2>
        {#if !groups.length}<p class="empty">No lines found.</p>{/if}
        {#each groups as g (g.show.id)}
          <div class="lgroup">
            <div class="lg-head">
              <span class="lg-cv"><Cover cover={g.show.cover} color={g.show.coverColor} native={g.show.titleNative} title={g.show.title} /></span>
              <a class="lg-title" href="/show?id={g.show.id}">{g.show.title}</a>
              <span class="muted">{plural(g.total, "line")}</span>
            </div>
            <div class="lrows">
              {#each listedOf(g) as l (`${l.episodeId} ${l.line}`)}
                <button type="button" class="lrow" onclick={() => (scene = { lines: allLines, at: allLines.indexOf(l) })} aria-label="Play scene: {l.before}{l.word}{l.after} {g.show.title}{g.show.movie ? "" : `, Episode ${l.number}`}, {clock(l.start)}">
                  <span class="lthumb">
                    <img src={mediaUrl(`/picture/${l.episodeId}/${l.picture}`)} alt="" loading="lazy" decoding="async" onerror={(e) => ((e.currentTarget as HTMLImageElement).hidden = true)} />
                    <span class="lplay"><Icon name="play" /></span>
                    <span class="ltime">{clock(l.start)}</span>
                  </span>
                  <span class="lbody">
                    <span class="lq" lang="ja">{l.before}<mark>{l.word}</mark>{l.after}</span>
                    {#if !g.show.movie}<span class="lmeta">Episode {l.number}</span>{/if}
                  </span>
                </button>
              {/each}
            </div>
            {#if listedOf(g).length < g.lines.length}
              <button type="button" class="link-btn more" onclick={() => (opened = { ...opened, [g.show.id]: true })}>Show {g.lines.length - listedOf(g).length} More</button>
            {:else if g.total > g.lines.length}
              <p class="more lnote">{g.lines.length} of {g.total} lines, the easiest first.</p>
            {/if}
          </div>
        {/each}
      </section>
    {/if}

    {#if show("anilist") && !nothing}
      <section>
        <h2 class="h2">AniList</h2>
        {#if !picks}
          <p class="muted"><span class="spin"></span></p>
        {:else if picks.error}
          <p class="err">Could not search AniList: {picks.error}</p>
        {:else if !picks.picks.length}
          <p class="empty">No other anime found.</p>
        {:else}
          <div class="found">
            {#each picks.picks as p (p.id)}
              <div class="hit">
                <a href={entryLink(p)}>
                  <span class="hcv"><Cover cover={p.cover} color={p.color} native={p.native} title={p.title} /></span>
                  <span class="htext"><b>{p.title}</b><small>{[pickMeta(p), p.unreleased ? "not released yet" : ""].filter(Boolean).join(", ")}</small></span>
                </a>
                {#if isPlanned(p.id)}
                  <span class="round in" role="img" aria-label="In Library" title="In Library"><Icon name="check" /></span>
                {:else}
                  <button type="button" class="round" aria-label="Add {p.title} to Library" title="Add to Library" onclick={() => addPlanned(p)}><Icon name="plus" /></button>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </section>
    {/if}
  {/if}
</div>

{#if scene}
  <Scene lines={scene.lines} bind:at={scene.at} showOf={(l) => lib?.shows.find((s) => s.id === l.showId)} {settings} onclose={() => (scene = null)} />
{/if}

<style>
  .find { display: flex; align-items: center; gap: 10px; max-width: 620px; height: 48px; margin-bottom: 16px; padding: 0 16px; border-radius: 24px; background: var(--surface); color: var(--ink-3); }
  .find:focus-within { outline: 2px solid var(--accent); }
  .find :global(svg) { flex: none; width: 20px; height: 20px; }
  .find input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: none; font: 16px/1 var(--font-ui); color: var(--ink); }
  .links { display: grid; max-width: 620px; }
  .links a { display: flex; align-items: center; gap: 14px; min-height: 56px; border-bottom: 1px solid var(--rule); font-weight: 600; text-decoration: none; }
  .links a:hover { color: var(--accent); }
  .links :global(svg) { width: 21px; height: 21px; color: var(--ink-3); }
  section { margin-bottom: 30px; }
  .card { display: block; min-width: 0; color: inherit; text-decoration: none; }
  .card:hover :global(.cv) { filter: brightness(1.08); }
  .t { margin-top: 10px; font: 700 15px/1.3 var(--font-ui); overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .m { display: block; margin-top: 3px; font-size: 13px; color: var(--ink-3); }
  .found { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 380px), 1fr)); gap: 0 32px; }
  .hit { display: flex; align-items: center; gap: 12px; min-width: 0; border-bottom: 1px solid var(--rule); }
  .hit a { flex: 1; min-width: 0; display: flex; align-items: center; gap: 14px; padding: 10px 0; text-decoration: none; }
  .hit a:hover b { color: var(--accent); }
  .hcv { flex: none; width: 54px; --cv-radius: 8px; }
  .htext { min-width: 0; display: grid; gap: 3px; }
  .htext b { font: 700 15px/1.3 var(--font-ui); overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .htext small { font-size: 13px; color: var(--ink-3); }
  .round.in { background: none; color: var(--ok); cursor: default; }
  .lgroup { margin-bottom: 22px; }
  .lg-head { display: flex; align-items: center; gap: 10px; margin: 0 0 6px; padding-left: 8px; min-width: 0; }
  .lg-cv { width: 24px; flex: none; --cv-radius: 4px; }
  .lg-title { font: 700 15px/1.3 var(--font-ui); color: inherit; text-decoration: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lg-title:hover { text-decoration: underline; }
  .lrows { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 380px), 1fr)); gap: 2px 16px; }
  .lrow { all: unset; box-sizing: border-box; display: grid; grid-template-columns: 112px minmax(0, 1fr); gap: 14px; align-items: center; min-width: 0; padding: 8px; border-radius: 10px; cursor: pointer; }
  .lrow:hover { background: var(--sunk); }
  .lrow:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .lthumb { position: relative; display: block; aspect-ratio: 16 / 9; border-radius: 4px; overflow: hidden; background: var(--sunk); }
  .lrow:hover .lthumb { background: var(--rule-2); }
  .lthumb img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; display: block; }
  .lplay { position: absolute; left: 50%; top: 50%; width: 30px; height: 30px; margin: -15px 0 0 -15px; border-radius: 50%; display: grid; place-items: center; background: rgba(0, 0, 0, .62); color: #fff; opacity: 0; transition: opacity .15s; }
  .lplay :global(svg) { width: 14px; height: 14px; margin-left: 2px; }
  .lrow:hover .lplay, .lrow:focus-visible .lplay { opacity: 1; }
  .ltime { position: absolute; right: 4px; bottom: 4px; padding: 2px 4px; border-radius: 3px; background: rgba(0, 0, 0, .66); color: #f2f2f0; font: 500 11.5px/1 var(--font-mono); font-variant-numeric: tabular-nums; }
  .lbody { display: grid; gap: 3px; min-width: 0; }
  .lq { font: 500 15px/1.45 var(--font-jp); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .lq mark { font-weight: 700; color: inherit; background: linear-gradient(transparent 58%, var(--mark-soft) 58%); }
  .lmeta { font-size: 13px; color: var(--ink-3); }
  .more { margin: 6px 0 0 8px; }
  .lnote { font-size: 13px; color: var(--ink-3); }
</style>
