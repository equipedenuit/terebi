<script lang="ts">
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import AddSheet from "$lib/AddSheet.svelte";
  import Icon from "$lib/Icon.svelte";
  import { call, callKept, errorText, kept, setWindowTitle, type DownloadsView, type Queue, type Queued, type Settings, type Torrent, downloadsOn } from "$lib/api";
  import PageTop from "$lib/PageTop.svelte";
  import { bytes } from "$lib/format";
  import { gettingText, onPhone } from "$lib/phone";
  import { app } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";

  /** How many finished downloads are listed. */
  const FINISHED_SHOWN = 8;

  let downloads = $state.raw<DownloadsView | null>(kept<DownloadsView>("downloads"));
  let queue = $state.raw<Queue | null>(null);
  let settings = $state.raw<Settings>(kept<Settings>("settings") ?? {});
  /** A folder of downloads being added to the library. */
  let adding = $state<string | null>(null);

  const downloading = $derived(downloads?.torrents.filter((t) => t.state !== "done") ?? []);
  const finished = $derived(downloads?.torrents.filter((t) => t.state === "done").slice(0, FINISHED_SHOWN) ?? []);

  onMount(() => {
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
    app.dark = false;
    setWindowTitle("Downloads — Terebi");
    let stopped = false;
    let downloadsTimer: ReturnType<typeof setTimeout>;
    // What Telly is doing changes by the second; downloads are asked for less often once they're done.
    const work = setInterval(() => call<Queue>("queue").then((q) => (queue = q)).catch(() => {}), 1500);
    call<Queue>("queue").then((q) => (queue = q)).catch(() => {});
    const loop = async () => {
      downloads = await callKept<DownloadsView>("downloads").catch(() => downloads);
      if (stopped) return;
      downloadsTimer = setTimeout(loop, downloading.length ? 2500 : 8000);
    };
    loop();
    return () => {
      stopped = true;
      clearInterval(work);
      clearTimeout(downloadsTimer);
    };
  });

  /** "2 h left", "14 min left". */
  const left = (seconds: number) => (seconds < 60 * 60 ? `${Math.max(1, Math.round(seconds / 60))} min left` : `${Math.round(seconds / 3600)} h left`);

  /** How a download is going, in a few words. */
  function progressText(t: Torrent): string {
    if (t.state === "finding") return "Searching for peers";
    if (t.state === "error") return t.error || "Download failed";
    if (t.state === "checking") return "Checking files";
    const pct = `${Math.floor(t.progress * 100)}% of ${bytes(t.size)}`;
    const rest = t.state === "paused" ? ["paused"] : t.state === "waiting" ? ["waiting for peers"] : [t.speed > 0 ? `${bytes(t.speed)}/s` : "", t.eta !== null ? left(t.eta) : ""];
    return [pct, ...rest].filter(Boolean).join(", ");
  }

  /** What the phone gets from the PC. */
  const getting = $derived(app.phone?.getting ?? []);
  const working = $derived(!!queue && (queue.now.length > 0 || queue.waiting.length > 0));

  /** Gets an episode again, or takes it off the list. */
  async function onIt(cmd: "phoneGet" | "phoneRemove", id: number) {
    try {
      await call(cmd, { ids: [id] });
    } catch (e) {
      toast({ key: "download", state: "failed", title: "The change was not made", text: errorText(e) });
    }
  }

  /** Pauses a download or carries on with it, or takes it off the list; the page shows the answer. */
  async function act(t: Torrent, what: "pause" | "resume" | "remove") {
    if (t.id === null) return;
    if (what === "remove" && !confirm(`Remove ${t.name} from the list?\n\n${t.state === "done" ? "It is no longer shared." : "The download stops."} Downloaded files are kept.`)) return;
    try {
      downloads = what === "remove" ? await call<DownloadsView>("removeDownload", { id: t.id }) : await call<DownloadsView>("pauseDownload", { id: t.id, paused: what === "pause" });
    } catch (e) {
      toast({ key: "download", state: "failed", title: "The change was not made", text: errorText(e) });
    }
  }

  /** "Fairy Tail, episodes 12, 13"; a film by its title. */
  function named(waiting: Queued[]): string {
    const shows = new Map<string, Queued[]>();
    for (const q of waiting) shows.set(q.title, [...(shows.get(q.title) ?? []), q]);
    return [...shows].map(([title, qs]) => (qs[0].episodes === 1 ? title : `${title}, ${qs.length === 1 ? "episode" : "episodes"} ${qs.map((q) => q.number).join(", ")}`)).join("; ");
  }
</script>

<div class="page scroll">
  <PageTop title="Downloads">
    {#if downloadsOn(settings)}<a class="round" href="/downloads" aria-label="Search for Releases" title="Search for Releases"><Icon name="plus" /></a>{/if}
  </PageTop>
  <div class="narrow">
    {#if downloads?.error}<p class="err">{downloads.error}</p>{/if}
    {#if !onPhone && downloads?.offers.length}
      <h2 class="h2">Ready to Add</h2>
      <ul>
        {#each downloads.offers as o (o.folder)}
          <li>
            <div class="body"><b>{o.name}</b><small title={o.folder}>{o.downloading ? "Partly downloaded" : "Downloaded"}</small></div>
            <button type="button" class="btn small" onclick={() => (adding = o.folder)}>Add to Library…</button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if getting.length}
      <h2 class="h2">To This Phone</h2>
      <ul>
        {#each getting as g (g.id)}
          <li>
            <a class="body" href="/show?id={g.show}">
              <b>{g.title || "Episode"}{g.title && g.number !== null ? `, Episode ${g.number}` : ""}</b>
              {#if g.progress > 0 && g.state !== "failed"}<span class="bar"><i style:width="{g.progress * 100}%"></i></span>{/if}
              <small class:bad={g.state === "failed"}>{gettingText(g)}</small>
            </a>
            {#if g.state === "failed"}<button type="button" class="round" aria-label="Try Again" title="Try Again" onclick={() => onIt("phoneGet", g.id)}><Icon name="refresh" /></button>{/if}
            <button type="button" class="round" aria-label="Cancel Download" title="Cancel Download" onclick={() => onIt("phoneRemove", g.id)}><Icon name="x" /></button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if downloading.length}
      <h2 class="h2">{onPhone ? "To the PC" : "Downloading"}</h2>
      <ul>
        {#each downloading as t (t.hash)}
          <li>
            <svelte:element this={t.show ? "a" : "div"} class="body" href={t.show ? `/show?id=${t.show}` : undefined}>
              <b>{t.name}</b>
              <span class="bar" role="progressbar" aria-label="Downloaded" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(t.progress * 100)}><i style:width="{t.progress * 100}%"></i></span>
              <small class:bad={t.state === "error"} class:warn={t.state === "waiting"}>{progressText(t)}</small>
            </svelte:element>
            {#if t.id !== null}
              {#if t.state === "paused" || t.state === "error"}
                <button type="button" class="round" aria-label="Resume" title="Resume" onclick={() => act(t, "resume")}><Icon name="play" /></button>
              {:else}
                <button type="button" class="round" aria-label="Pause" title="Pause" onclick={() => act(t, "pause")}><Icon name="pause" /></button>
              {/if}
              <button type="button" class="round" aria-label="Remove…" title="Remove…" onclick={() => act(t, "remove")}><Icon name="x" /></button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if working}
      <h2 class="h2">{onPhone ? "Being Prepared on the PC" : "Being Prepared"}</h2>
      <ul>
        {#each queue?.now ?? [] as t, i (i)}
          <li>
            <svelte:element this={t.showId ? "a" : "div"} class="body" href={t.showId ? `/show?id=${t.showId}` : undefined}>
              <b>{t.label}</b>
              {#if t.progress > 0}<span class="bar"><i style:width="{t.progress * 100}%"></i></span><small>{Math.round(t.progress * 100)}%</small>{/if}
            </svelte:element>
          </li>
        {/each}
        {#each queue?.waiting ?? [] as w (w.kind)}
          <li><div class="body"><b>{w.what}</b><small>{w.count} waiting: {named(w.first)}{w.count > w.first.length ? "…" : ""}</small></div></li>
        {/each}
      </ul>
    {/if}

    {#if finished.length}
      <h2 class="h2">Finished</h2>
      <ul>
        {#each finished as t (t.hash)}
          <li>
            <svelte:element this={t.show ? "a" : "div"} class="body" href={t.show ? `/show?id=${t.show}` : undefined}>
              <b>{t.name}</b><small>{[bytes(t.size), t.show ? "in the library" : "not in the library"].join(", ")}</small>
            </svelte:element>
            {#if t.id !== null}<button type="button" class="round" aria-label="Remove…" title="Remove…" onclick={() => act(t, "remove")}><Icon name="x" /></button>{/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if downloads && !downloading.length && !getting.length && !working && !finished.length && !downloads.offers.length}
      <p class="empty">No downloads.</p>
    {:else if !downloads && !getting.length}
      <p class="muted"><span class="spin"></span></p>
    {/if}
  </div>
</div>

{#if adding}
  <AddSheet folder={adding} onclose={() => (adding = null)} onadded={(id) => { adding = null; goto(`/show?id=${id}`); }} />
{/if}

<style>
  .narrow > .h2:first-child { margin-top: 4px; }
  ul { padding: 0; list-style: none; border-top: 1px solid var(--rule); }
  li { display: flex; align-items: center; gap: 8px; min-height: 64px; padding: 10px 0; border-bottom: 1px solid var(--rule); }
  .body { flex: 1; min-width: 0; display: grid; gap: 5px; text-decoration: none; }
  a.body:hover b { color: var(--accent); }
  b { font: 700 15px/1.35 var(--font-ui); overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  small { font-size: 13px; color: var(--ink-3); font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
  .warn { color: var(--warn); }
  .bad { color: var(--bad); }
</style>
