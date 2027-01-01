<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import Icon from "$lib/Icon.svelte";
  import PageTop from "$lib/PageTop.svelte";
  import Band from "$lib/Band.svelte";
  import ShowHead from "$lib/ShowHead.svelte";
  import { callKept, downloadsOn, kept, setWindowTitle, type Pick, type Settings } from "$lib/api";
  import { addPlanned, entryOf, isPlanned, loadPlanned, removePlanned } from "$lib/planned.svelte";
  import { aboutText, downloadLink, openOnAniList, pickMeta } from "$lib/search";
  import { app } from "$lib/state.svelte";

  // An anime with no episodes in the library: added to it, and downloaded, from here.

  const id = $derived(Number(page.url.searchParams.get("id")));
  let settings = $state.raw<Settings>(kept<Settings>("settings") ?? {});
  // What the page opened on stays once it's taken off the list.
  let opened = $state.raw<Pick | null>(null);
  const p = $derived(entryOf(id) ?? (opened?.id === id ? opened : null));
  const added = $derived(isPlanned(id));

  onMount(() => {
    app.dark = false;
    callKept<Settings>("settings").then((s) => (settings = s)).catch(() => {});
    loadPlanned().then(() => {
      if (!p) goto("/", { replaceState: true });
    });
  });

  $effect(() => {
    if (!p) return;
    opened = p;
    setWindowTitle(`${p.title} — Terebi`);
  });

  const back = () => (history.length > 1 ? history.back() : goto("/"));
</script>

<div class="page scroll">
  <PageTop {back}>
    {#if p && added}<button type="button" class="round" aria-label="Remove from Library" title="Remove from Library" onclick={() => p && removePlanned(p)}><Icon name="trash" /></button>{/if}
  </PageTop>
  {#if p}
    <div class="narrow">
      {#snippet band()}
        {#if !added}<Band text="Add to Library" icon="plus" onclick={() => p && addPlanned(p)} />
        {:else if p}<Band text={p.format === "MOVIE" ? "Download Movie" : "Download Episodes"} icon="download" onclick={() => p && goto(downloadLink(p))} />{/if}
      {/snippet}
      <ShowHead band={added && (p.unreleased || !downloadsOn(settings)) ? undefined : band} cover={p.cover} color={p.color} native={p.native} title={p.title} lines={[pickMeta(p), p.genres.join(", "), p.unreleased ? "Not released yet" : ""]} about={aboutText(p)}>
        {#if !added && !p.unreleased && downloadsOn(settings)}
          <a class="btn big quiet" href={downloadLink(p)}><Icon name="download" /><span>{p.format === "MOVIE" ? "Download Movie" : "Download Episodes"}</span></a>
        {/if}
      </ShowHead>
      <button type="button" class="link-btn" onclick={() => p && openOnAniList(p.id)}>Open in AniList</button>
    </div>
  {/if}
</div>
