<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  /** The band across a page that plays what's next, like the paper band around a Japanese book. */
  let { text, sub = "", part = null, icon = "play", busy = false, disabled = false, onclick }: { text: string; sub?: string; part?: number | null; icon?: IconName; busy?: boolean; disabled?: boolean; onclick: () => void } = $props();
</script>

<button type="button" class="band" {disabled} {onclick}>
  <span class="b-text"><b>{text}</b>{#if sub}<small>{sub}</small>{/if}{#if part !== null}<span class="b-bar"><i style:width="{Math.round(part * 100)}%"></i></span>{/if}</span>
  {#if busy}<span class="spin"></span>{:else}<Icon name={icon} />{/if}
</button>

<style>
  .band { position: relative; display: flex; align-items: center; gap: 16px; width: 100%; min-height: 64px; padding: 11px 20px 12px; border: 0; border-radius: var(--band-radius, 0); transition: transform .18s var(--ease); background: var(--btn); color: var(--btn-ink); text-align: left; cursor: pointer; -webkit-tap-highlight-color: transparent; }
  .band:active:not(:disabled) { transform: scale(.985); }
  .band:hover:not(:disabled) { background: var(--btn-hover); }
  .band:disabled { background: var(--sunk); color: var(--ink-2); cursor: default; }
  .band > :global(svg) { flex: none; width: 28px; height: 28px; }
  .band .spin { width: 20px; height: 20px; }
  .b-text { flex: 1; min-width: 0; display: grid; gap: 1px; }
  b { font: 700 18px/1.3 var(--font-ui); font-variant-numeric: tabular-nums; }
  small { font-size: 14px; }
</style>
