<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import AddSheet from "$lib/AddSheet.svelte";
  import Band from "$lib/Band.svelte";
  import Cover from "$lib/Cover.svelte";
  import Icon from "$lib/Icon.svelte";
  import { call, callKept, errorText, kept, pickFolder, setWindowTitle, type Library, type ShowCard } from "$lib/api";
  import PageTop from "$lib/PageTop.svelte";
  import ShowHead from "$lib/ShowHead.svelte";
  import { bytes, plural } from "$lib/format";
  import { onPhone } from "$lib/phone";
  import { animeOf, coverLine, kindOf, partsText, playable, wordsOf, type AnimeCard } from "$lib/series";
  import { app } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";

  // An anime's page: its seasons, movies and specials in the library, in the
  // order they came out. Each opens its own page of episodes.

  const id = $derived(Number(page.url.searchParams.get("id")));
  let lib = $state.raw<Library | null>(kept<Library>("library"));
  let error = $state("");
  let adding = $state<string | null>(null);
  let more = $state(false);

  async function load() {
    try {
      lib = await callKept<Library>("library");
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(() => {
    app.dark = false;
    let timer: ReturnType<typeof setTimeout>;
    // Stopped when the page is left, even with an answer on its way.
    let stopped = false;
    const loop = async () => {
      await load();
      if (stopped) return;
      const busy = anime?.parts.some((s) => s.phone?.getting || (!s.phone && (s.status === "getting" || s.subsReady < s.episodes))) ?? false;
      timer = setTimeout(loop, busy ? 2000 : 8000);
    };
    loop();
    const close = () => (more = false);
    window.addEventListener("click", close);
    return () => {
      window.removeEventListener("click", close);
      stopped = true;
      clearTimeout(timer);
    };
  });

  const anime = $derived(animeOf((lib?.shows ?? []).filter((s) => s.series.id === id))[0] ?? null);
  const first = $derived(anime?.parts[0] ?? null);
  const now = $derived(anime?.current ?? null);
  const words = $derived(anime ? wordsOf(anime) : { uses: 0, known: 0 });

  /** What AniList says the first season or movie is about ("" until it's known, or when it says nothing). */
  let about = $state("");
  const firstId = $derived(first?.id ?? null);

  $effect(() => {
    const part = firstId;
    about = "";
    if (part === null) return;
    call<{ text: string }>("showAbout", { id: part })
      .then((r) => part === firstId && (about = r.text))
      .catch(() => {});
  });

  $effect(() => {
    if (anime) setWindowTitle(`${anime.title} — Terebi`);
    // Its last show was removed, or moved to another anime.
    else if (lib) goto("/");
  });

  /** What the button that plays the next part says. */
  function playText(s: ShowCard): string {
    const n = s.next;
    if (!n) return "";
    const what = s.movie ? "" : ` Episode ${n.number}`;
    if (playable(s)) return `${n.resume ? "Resume" : "Play"}${what}`;
    return s.phone ? `Download${what}` : `Episode ${n.number} Is Not Ready`;
  }

  /** Plays the next episode, or on the phone gets it when it isn't there. */
  async function playNext(s: ShowCard) {
    if (!s.next) return;
    if (playable(s)) return void goto(`/watch?ep=${s.next.episodeId}`);
    try {
      await call("phoneGet", { ids: [s.next.episodeId] });
    } catch (e) {
      toast({ key: "showerr", state: "failed", title: "Could not start the download", text: errorText(e) });
    }
    load();
  }

  /** How far through a part you are. */
  const progress = (s: ShowCard) => coverLine({ parts: [s], current: s } as AnimeCard);

  async function add() {
    const folder = await pickFolder();
    if (folder) adding = folder;
  }

  /** Does `work` to every part, each whatever happens to the others; says which parts it couldn't do. */
  async function eachPart(work: (part: ShowCard) => Promise<void>): Promise<string> {
    const failed: string[] = [];
    for (const s of anime?.parts ?? []) {
      try {
        await work(s);
      } catch (e) {
        failed.push(`${s.title}: ${errorText(e)}`);
      }
    }
    return failed.join(", ");
  }

  async function lookAgain() {
    if (!anime) return;
    toast({ key: "rescan", state: "working", title: "Checking for new episodes", text: anime.title });
    let added = 0;
    const failed = await eachPart(async (s) => void (added += (await call<{ added: number }>("rescan", { id: s.id })).added));
    const title = added ? `Added ${plural(added, "episode")}` : failed ? "Could not read a folder" : "No new episodes";
    const text = failed ? (added ? `Could not read ${failed}` : failed) : added ? "They are being prepared." : "";
    toast({ key: "rescan", state: failed && !added ? "failed" : "done", title, text });
    load();
  }

  async function findSubtitles() {
    if (!anime) return;
    const failed = await eachPart((s) => call("retrySubs", { show: s.id }));
    if (failed) toast({ key: "showerr", state: "failed", title: "Could not search for subtitles", text: failed });
    load();
  }

  async function freeSpace() {
    if (!anime) return;
    let episodes = 0;
    let freed = 0;
    const failed = await eachPart(async (s) => {
      const r = await call<{ episodes: number; bytes: number }>("freeSpace", { show: s.id });
      episodes += r.episodes;
      freed += r.bytes;
    });
    if (failed && !episodes) toast({ key: "free", state: "failed", title: "Could not free up space", text: failed });
    else toast({ key: "free", state: "done", title: episodes ? `Freed ${bytes(freed)}` : "Nothing to free", text: failed ? `Could not free ${failed}` : episodes ? `Deleted converted copies of ${plural(episodes, "watched episode")}. The original files are kept.` : "Only converted copies of watched episodes are deleted." });
    load();
  }

  async function remove() {
    if (!anime) return;
    const a = anime;
    if (!confirm(`Remove ${a.title} (${partsText(a.parts)}) from the library?\n\nThe video files are kept. Converted copies and downloaded subtitles are deleted.`)) return;
    const failed = await eachPart((s) => call("removeShow", { id: s.id }));
    if (!failed) return void goto("/");
    toast({ key: "remove", state: "failed", title: `Could not remove all of ${a.title}`, text: failed });
    load();
  }
</script>

<div class="page scroll">
  <PageTop back="/">
    {#if anime && !onPhone}
      <span class="more-box">
        <button type="button" class="round" class:on={more} aria-label="More" aria-haspopup="menu" aria-expanded={more} title="More" onclick={(e) => { e.stopPropagation(); more = !more; }}><Icon name="more" /></button>
        {#if more}
          <div class="menu more-menu" role="menu">
            <button type="button" role="menuitem" onclick={add}>Add Season or Movie…</button>
            <button type="button" role="menuitem" onclick={lookAgain}>Check Folders for Episodes</button>
            <button type="button" role="menuitem" onclick={findSubtitles}>Search Subtitles Again</button>
            <button type="button" role="menuitem" onclick={freeSpace}>Free Up Space</button>
            <hr />
            <button type="button" role="menuitem" class="bad" onclick={remove}>Remove from Library…</button>
          </div>
        {/if}
      </span>
    {/if}
  </PageTop>
  {#if error}<p class="err">{error}</p>{/if}
  {#if anime && first && now}
    {#snippet band()}
      {#if now?.next}<Band text={playText(now)} sub={now.title} part={now.next.resume && now.next.duration ? now.next.position / now.next.duration : null} icon={now.phone && !playable(now) ? "download" : "play"} disabled={!now.phone && !now.next.ready} onclick={() => now && playNext(now)} />{/if}
    {/snippet}
    <div class="narrow">
      <ShowHead band={now.next ? band : undefined} cover={first.cover} color={first.coverColor} native={anime.native} title={anime.title} caption={first.coverCaption} {about} lines={[partsText(anime.parts), words.known ? `${Math.round((100 * words.known) / words.uses)}% of words known` : ""]}>
        {#if !onPhone}<button type="button" class="btn big quiet" onclick={() => anime && goto(`/premine?anime=${anime.id}`)} title="Create Anki cards for the words of this series"><Icon name="card" /><span>Premine</span></button>{/if}
      </ShowHead>
      <div class="parts">
        {#each anime.parts as s (s.id)}
          <a href="/show?id={s.id}" aria-current={s.id === now.id && s.status !== "finished" ? "true" : undefined}>
            <span class="pcv"><Cover cover={s.cover} color={s.coverColor} native={s.titleNative} title={s.title} /></span>
            <span class="ptext"><b>{s.title}</b><small>{[kindOf(s), s.year, progress(s) === "Movie" ? "" : progress(s)].filter(Boolean).join(", ")}</small></span>
            {#if s.wordsUses}<span class="known">{Math.round((100 * s.wordsKnown) / s.wordsUses)}% known</span>{/if}
            {#if s.status === "finished"}<span class="ok"><Icon name="check" /></span>{/if}
          </a>
        {/each}
      </div>
    </div>
  {/if}
</div>

{#if adding}
  <AddSheet folder={adding} onclose={() => (adding = null)} onadded={() => { adding = null; load(); }} />
{/if}

<style>
  .more-box { position: relative; }
  .more-menu { position: absolute; top: calc(100% + 8px); right: 0; width: max-content; }
  .parts { border-top: 1px solid var(--rule); }
  .parts a { display: flex; align-items: center; gap: 14px; padding: 10px 0; border-bottom: 1px solid var(--rule); text-decoration: none; }
  .pcv { flex: none; width: 54px; --cv-radius: 8px; }
  .ptext { flex: 1; min-width: 0; display: grid; gap: 3px; }
  .ptext b { font: 700 15px/1.3 var(--font-ui); }
  .parts a:hover b, .parts a[aria-current] b { color: var(--accent); }
  .ptext small, .known { font-size: 13px; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  .known { flex: none; }
  @media (max-width: 599px) { .known { display: none; } }
  .ok { flex: none; display: grid; color: var(--ok); }
  .ok :global(svg) { width: 21px; height: 21px; }
</style>
