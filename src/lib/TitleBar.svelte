<script lang="ts">
  import { inTauri } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./state.svelte";

  async function win(action: "minimize" | "toggleMaximize" | "close") {
    if (!inTauri) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow()[action]();
  }
</script>

<!-- The window's own bar: it moves the window and has its buttons. -->
<header class="wt" class:dark={app.dark} data-tauri-drag-region>
  <span class="wt-name" data-tauri-drag-region>Terebi</span>
  {#if inTauri}
    <span class="wt-caps">
      <button type="button" aria-label="Minimize" title="Minimize" onclick={() => win("minimize")}><Icon name="min" /></button>
      <button type="button" aria-label="Maximize" title="Maximize" onclick={() => win("toggleMaximize")}><Icon name="max" /></button>
      <button type="button" class="close" aria-label="Close" title="Close" onclick={() => win("close")}><Icon name="close" /></button>
    </span>
  {/if}
</header>

<style>
  .wt { position: relative; z-index: 70; height: 34px; flex: none; display: flex; align-items: center; justify-content: center; background: var(--bg-2); border-bottom: 1px solid var(--rule); user-select: none; -webkit-user-select: none; }
  .wt-name { font: 600 12.5px/1 var(--font-ui); color: var(--ink-3); }
  .wt-caps { position: absolute; right: 0; top: 0; display: flex; height: 100%; }
  .wt-caps button { width: 44px; height: 100%; display: grid; place-items: center; color: var(--ink-2); background: none; border: 0; }
  .wt-caps button:hover { background: var(--sunk); color: var(--ink); }
  .wt-caps button.close:hover { background: #c42b1c; color: #fff; }
  .wt-caps :global(svg) { width: 14px; height: 14px; }
  .wt.dark { background: var(--vid-bar); border-bottom-color: var(--vid-edge); }
  .wt.dark .wt-name, .wt.dark .wt-caps button { color: var(--vid-ink-2); }
  .wt.dark .wt-caps button:hover { background: var(--vid-hover); color: var(--vid-ink); }
  .wt.dark .wt-caps button.close:hover { background: #c42b1c; color: #fff; }
</style>
