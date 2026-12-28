<script lang="ts">
  import type { Snippet } from "svelte";
  import Cover from "./Cover.svelte";

  /** The top of a show's page: its cover and names, what it's about, and in `children` the buttons under them. */
  let { cover = "", color = "", native = "", title, caption = false, lines = [], about = "", children }: {
    cover?: string;
    color?: string;
    native?: string;
    title: string;
    caption?: boolean;
    lines?: string[];
    about?: string;
    children?: Snippet;
  } = $props();

  let open = $state(false);
  let box = $state<HTMLParagraphElement | undefined>();
  /** The description is longer than the lines it's cut to. */
  let long = $state(false);

  $effect(() => {
    void title;
    open = false;
  });

  $effect(() => {
    if (!box || open || !about) return;
    const el = box;
    const measure = () => (long = el.scrollHeight > el.clientHeight + 1);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  });
</script>

<div class="head">
  <div class="cover"><Cover {cover} {color} {native} {title} {caption} /></div>
  <div class="names">
    <h1>{title}</h1>
    {#if native && native !== title}<p class="jp" lang="ja">{native}</p>{/if}
    {#each lines.filter(Boolean) as line, i (i)}<p class="muted">{line}</p>{/each}
  </div>
</div>
{#if children}<div class="acts">{@render children()}</div>{/if}
{#if about}
  <div class="about">
    <p class:open bind:this={box}>{about}</p>
    {#if long || open}<button type="button" class="link-btn" aria-expanded={open} onclick={() => (open = !open)}>{open ? "Show Less" : "Show More"}</button>{/if}
  </div>
{/if}

<style>
  .head { display: flex; align-items: flex-end; gap: 16px; margin-bottom: 18px; }
  .cover { flex: none; width: 112px; }
  .names { min-width: 0; display: grid; gap: 4px; }
  .names h1 { font: 700 21px/1.2 var(--font-ui); overflow-wrap: anywhere; }
  .jp { color: var(--ink-2); }
  .acts { display: flex; flex-wrap: wrap; gap: 10px; margin-bottom: 16px; }
  .acts :global(a) { text-decoration: none; }
  .acts :global(.btn) { font-variant-numeric: tabular-nums; }
  .acts :global(.btn.go) { flex: 1 1 60%; }
  .acts :global(.btn.go .spin) { border-color: color-mix(in srgb, var(--btn-ink) 30%, transparent); border-top-color: var(--btn-ink); }
  .about { display: grid; justify-items: start; gap: 4px; margin-bottom: 16px; }
  .about p { color: var(--ink-2); line-height: 1.5; white-space: pre-line; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .about p.open { display: block; }
  @media (min-width: 600px) {
    .head { gap: 24px; }
    .cover { width: 168px; }
    .names h1 { font-size: 30px; letter-spacing: -.01em; }
    .acts :global(.btn.go) { flex: none; min-width: 220px; }
  }
</style>
