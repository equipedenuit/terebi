<script lang="ts">
  /** Stats' row of big figures: what each is, the figure as numbers and units, and a line under it. */
  let { tiles }: { tiles: { label: string; parts: { n: string; unit: string }[]; sub: string }[] } = $props();
</script>

<dl class="tiles" style:--n={tiles.length}>
  {#each tiles as t (t.label)}
    <div class="tile">
      <dt>{t.label}</dt>
      <dd class="t-n">{#each t.parts as p, i (i)}<span>{p.n}</span>{#if p.unit}<span class="t-unit">{p.unit}</span>{/if}{/each}</dd>
      {#if t.sub}<dd class="t-sub">{t.sub}</dd>{/if}
    </div>
  {/each}
</dl>

<style>
  .tiles { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin: 0; }
  @media (min-width: 900px) { .tiles { grid-template-columns: repeat(var(--n), minmax(0, 1fr)); } }
  .tile { min-width: 0; display: flex; flex-direction: column; gap: 5px; padding: 16px 18px; border-radius: var(--card); background: var(--surface); }
  dt { font: 600 13.5px/1.3 var(--font-ui); color: var(--ink-2); }
  dd { margin: 0; }
  .t-n { font: 700 30px/1.1 var(--font-ui); letter-spacing: -.01em; white-space: nowrap; }
  .t-unit { font-size: 16px; letter-spacing: 0; color: var(--ink-2); margin: 0 7px 0 3px; }
  .t-unit:last-child { margin-right: 0; }
  .t-sub { font-size: 12.5px; color: var(--ink-3); }
</style>
