<script lang="ts">
  import { goto } from "$app/navigation";
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  /** The top of a page: its title, or a way back; `children` are the round buttons at its end. */
  let { title = "", logo = false, back, children }: { title?: string; logo?: boolean; back?: string | (() => void); children?: Snippet } = $props();
</script>

<header class="top">
  {#if back}
    <button type="button" class="round" aria-label="Back" title="Back" onclick={() => (typeof back === "string" ? goto(back) : back?.())}><Icon name="back" /></button>
  {/if}
  {#if logo}<img src="/logo.png" alt="" />{/if}
  {#if title}<h1 class:after={!!back}>{title}</h1>{:else}<span class="grow"></span>{/if}
  {@render children?.()}
</header>

<style>
  img { flex: none; height: 36px; margin-right: 2px; }
  .after { margin-left: 6px; font-size: 22px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
