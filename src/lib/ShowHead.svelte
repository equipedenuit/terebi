<script lang="ts">
  import type { Snippet } from "svelte";
  import Cover from "./Cover.svelte";

  /** The top of a show's page: its cover and names, what it's about, and in `children` the buttons under them. */
  let { cover = "", color = "", native = "", title, caption = false, lines = [], about = "", band, children }: {
    cover?: string;
    color?: string;
    native?: string;
    title: string;
    caption?: boolean;
    lines?: string[];
    about?: string;
    /** The band across the foot of the cover (Band.svelte). */
    band?: Snippet;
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
  <div class="cover" class:footed={!!band}><Cover {cover} {color} {native} {title} {caption} /></div>
  {#if native && native !== title}<p class="jp" lang="ja" style:--n={native.length}>{native}</p>{/if}
</div>
{#if band}<div class="across">{@render band()}</div>{/if}
<div class="under">
  <div class="names">
    <h1>{title}</h1>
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
  /* The cover, its name written down its side, and the band across its foot. */
  .head { --w: min(168px, 44vw); display: flex; gap: 18px; }
  .cover { flex: none; width: var(--w); view-transition-name: cover; }
  .cover.footed { --cv-radius: 10px 10px 0 0; }
  .jp { --tall: calc(var(--w) * 190 / 135 - 12px); writing-mode: vertical-rl; max-height: var(--tall); max-width: 104px; overflow: hidden; padding-top: 2px; font: 700 clamp(17px, var(--tall) / (var(--n) * 1.08), 27px)/1.35 var(--font-jp-title); letter-spacing: .02em; line-break: strict; word-break: auto-phrase; }
  .across { margin: 0 calc(-1 * var(--side)); }
  .under { margin: 16px 0; }
  .names { min-width: 0; display: grid; gap: 4px; }
  .names h1 { font: 700 22px/1.2 var(--font-ui); overflow-wrap: anywhere; }
  .acts { display: flex; flex-wrap: wrap; column-gap: 10px; }
  .acts > :global(*) { margin-bottom: 14px; }
  .acts :global(a) { text-decoration: none; }
  .acts :global(.btn) { font-variant-numeric: tabular-nums; }
  .acts :global(.btn.go) { flex: 1 1 60%; }
  .acts :global(.btn.go .spin) { border-color: color-mix(in srgb, var(--btn-ink) 30%, transparent); border-top-color: var(--btn-ink); }
  .about { display: grid; justify-items: start; gap: 4px; margin-bottom: 16px; }
  .about p { color: var(--ink-2); line-height: 1.5; white-space: pre-line; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .about p.open { display: block; }
  @media (min-width: 600px) {
    .across { margin-inline: 0; --band-radius: 0 10px 10px 10px; }
    .names h1 { font-size: 30px; letter-spacing: -.01em; }
    .acts :global(.btn.go) { flex: none; min-width: 220px; }
  }
</style>
