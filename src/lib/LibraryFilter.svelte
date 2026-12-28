<script lang="ts">
  import Icon from "./Icon.svelte";
  import { applied, KNOWN, SORTS, type Kind, type LibraryChoice, type Listing, type Sort } from "./listing";

  /** `libraries` are those that can be left out, and `shown` of `total` anime are listed. */
  let {
    listing,
    libraries,
    shown,
    total,
    onchoose,
    onclear,
  }: {
    listing: Listing;
    libraries: LibraryChoice[];
    shown: number;
    total: number;
    onchoose: (key: string, value: unknown) => void;
    onclear: () => void;
  } = $props();

  const count = $derived(applied(listing));

  let open = $state(false);
  let wrap = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();
  let panel = $state<HTMLElement>();

  // Open, a click outside it or Esc closes it.
  // A click, not the press before it: closing can move the page, and what was pressed has to get its click first.
  $effect(() => {
    if (!open) return;
        const outside = (e: MouseEvent) => {
      if (wrap && !wrap.contains(e.target as Node)) open = false;
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      open = false;
      button?.focus();
    };
    window.addEventListener("click", outside);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("click", outside);
      window.removeEventListener("keydown", key);
    };
  });

  /** A new order starts its usual way round. */
  function sortBy(sort: Sort) {
    onchoose("library.sort", sort.id);
    onchoose("library.reversed", false);
  }

  /** `list` with `item` left out when it should be, and not when it shouldn't. */
  const without = <T,>(list: T[], item: T, out: boolean) => (out ? [...list, item] : list.filter((i) => i !== item));

  const kinds: [Kind, string][] = [["all", "All"], ["series", "Series"], ["movies", "Movies"]];
</script>

<div class="filter" bind:this={wrap}>
  <button type="button" class="round" class:set={count > 0} bind:this={button} aria-haspopup="dialog" aria-expanded={open} aria-label={count ? `Sort and Filter, ${count} applied` : "Sort and Filter"} title="Sort and Filter" onclick={() => (open = !open)}><Icon name="filter" /></button>
  {#if open}
    <div class="panel" role="dialog" aria-label="Sort and Filter" bind:this={panel}>
      <div class="cols">
        <div class="group sort" role="radiogroup" aria-label="Sort by">
          <span class="label">Sort by</span>
          {#each SORTS as sort (sort.id)}
            <label class="opt"><input type="radio" name="library-sort" checked={listing.sort.id === sort.id} onchange={() => sortBy(sort)} /><span>{sort.label}</span></label>
          {/each}
          <div class="seg order" role="group" aria-label="Order">
            {#each listing.sort.orders as order, i (order)}
              <button type="button" aria-pressed={listing.reversed === (i === 1)} onclick={() => onchoose("library.reversed", i === 1)}>{order}</button>
            {/each}
          </div>
        </div>
        <div class="filters">
          <div class="group">
            <span class="label">Show</span>
            <div class="seg" role="group" aria-label="Show">
              {#each kinds as [value, label] (value)}
                <button type="button" aria-pressed={listing.kind === value} onclick={() => onchoose("library.show", value)}>{label}</button>
              {/each}
            </div>
          </div>
          {#if libraries.length > 1}
            <div class="group" role="group" aria-label="Libraries">
              <span class="label">Libraries</span>
              {#each libraries as library (library.name)}
                <label class="opt">
                  <input type="checkbox" checked={!listing.without.includes(library.name)} onchange={(e) => onchoose("library.without", without(listing.without, library.name, !e.currentTarget.checked))} />
                  <span>{library.name || "Not in a library"}</span>
                  <small>{library.count}</small>
                </label>
              {/each}
            </div>
          {/if}
          <div class="group">
            <span class="label">Words known</span>
            <div class="seg" role="group" aria-label="Words known">
              {#each KNOWN as least (least)}
                <button type="button" aria-pressed={listing.known === least} onclick={() => onchoose("library.known", least)}>{least ? `${least}%+` : "Any"}</button>
              {/each}
            </div>
          </div>
          <label class="opt"><input type="checkbox" checked={listing.ready} onchange={(e) => onchoose("library.ready", e.currentTarget.checked)} /><span>Ready to play only</span></label>
        </div>
      </div>
      <div class="foot">
        <span>{shown} of {total} {total === 1 ? "show" : "shows"}</span>
        <span class="grow"></span>
        {#if count}<button type="button" class="link-btn" onclick={onclear}>Clear Filters</button>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .filter { position: relative; }
  .set { background: var(--tint-bg); color: var(--tint-ink); }
  .panel { position: absolute; z-index: 20; top: calc(100% + 8px); right: 0; width: 572px; max-width: calc(100vw - 32px); background: var(--surface); border-radius: var(--card); box-shadow: var(--shadow-lg); font: 400 14.5px/1.3 var(--font-ui); color: var(--ink); }
  .cols { display: grid; grid-template-columns: 240px minmax(0, 1fr); }
  .sort { padding: 16px; border-right: 1px solid var(--rule); }
  .filters { display: grid; gap: 16px; align-content: start; padding: 16px; }
  .group { display: grid; justify-items: start; align-content: start; }
  .label { margin-bottom: 6px; font: 600 13px/1.2 var(--font-ui); color: var(--ink-3); }
  .opt { justify-self: stretch; display: flex; align-items: center; gap: 10px; min-height: 36px; margin: 0 -8px; padding: 0 8px; border-radius: 8px; cursor: pointer; }
  .opt:hover { background: var(--sunk); }
  .opt input { width: 18px; height: 18px; margin: 0; flex: none; accent-color: var(--accent); }
  .opt small { margin-left: auto; font-size: 12px; color: var(--ink-3); }
  .order { justify-self: stretch; display: flex; margin-top: 12px; }
  .order button { flex: 1; white-space: nowrap; }
  .foot { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 0 16px; border-top: 1px solid var(--rule); font-size: 13px; color: var(--ink-2); }
  /* On a phone it comes up from the bottom, the order above the filters. */
  @media (max-width: 660px) {
    .panel { position: fixed; z-index: 60; top: auto; left: 0; right: 0; bottom: var(--bar); width: auto; max-width: none; max-height: 76vh; overflow-y: auto; border-radius: 18px 18px 0 0; }
    .cols { grid-template-columns: minmax(0, 1fr); }
    .sort { border-right: 0; border-bottom: 1px solid var(--rule); }
  }
</style>
