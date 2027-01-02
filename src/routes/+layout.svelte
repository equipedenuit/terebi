<script lang="ts">
  import "@fontsource/zen-kaku-gothic-new/500.css";
  import "@fontsource/zen-kaku-gothic-new/700.css";
  import "@fontsource/ibm-plex-mono/400.css";
  import "@fontsource/ibm-plex-mono/500.css";
  import "../app.css";
  import { onMount, tick, type Snippet } from "svelte";
  import { afterNavigate, goto, onNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import Nav from "$lib/Nav.svelte";
  import TitleBar from "$lib/TitleBar.svelte";
  import Toasts from "$lib/Toasts.svelte";
  import { call, hachidoriStart } from "$lib/api";
  import { padStart, startPad } from "$lib/pad.svelte";
  import { onPhone, videoPlayed } from "$lib/phone";
  import { startSecond } from "$lib/second.svelte";
  import { app, watchActivity, watchPhone } from "$lib/state.svelte";

  let { children }: { children: Snippet } = $props();

  /** The pages with Telly's other pages beside them: not the player, the first-time setup or the second screen. */
  const bare = $derived(app.dark || ["/watch", "/second", "/setup"].includes(page.url.pathname));

  /** Ctrl+K goes to the search from any page. */
  function onkeydown(e: KeyboardEvent) {
    if (bare || !e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== "k") return;
    e.preventDefault();
    if (page.url.pathname === "/search") document.querySelector<HTMLInputElement>("#search")?.select();
    else goto("/search");
  }

  // The screen is held still until the next page and its cover are there, for 200 ms at most.
  onNavigate((nav) => {
    const player = [nav.from, nav.to].some((p) => ["/watch", "/second", "/setup"].includes(p?.url.pathname ?? ""));
    // WebKitGTK 2.52 (Terebi on Linux) crashes on every view transition, and the window closes.
    const webkitGtk = /Linux/i.test(navigator.userAgent) && !/Chrome|Firefox/i.test(navigator.userAgent);
    if (player || webkitGtk || !document.startViewTransition || document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    return new Promise((go) => {
      const t = document.startViewTransition(async () => {
        const until = Date.now() + 200;
        go();
        await Promise.race([nav.complete, new Promise((r) => setTimeout(r, 200))]);
        while (Date.now() < until && !document.querySelector(".page .cv")) await new Promise((r) => setTimeout(r, 10));
      });
      t.ready.catch(() => {});
      t.finished.catch(() => {});
    });
  });

  // With a controller, a new page starts with the ring on it.
  afterNavigate(() => {
    if (onPhone) tick().then(padStart);
  });

  onMount(() => {
    // The phone has no Hachidori: its backend looks words up.
    if (onPhone) {
      // An older Telly kept your dictionaries in the page's storage: that copy goes.
      try {
        indexedDB.deleteDatabase("/dicts");
      } catch {
        // Nothing was kept there.
      }
      // The page on a second screen (routes/second) is told everything by this one, on the main screen.
      if (location.pathname === "/second") return;
      // A controller moves a ring around the page (pad.svelte.ts), and a second screen shows the lines (second.svelte.ts).
      const stops = [startPad(), startSecond(), watchPhone(), watchActivity()];
      return () => stops.forEach((stop) => stop());
    }
    const stop = watchActivity();
    // WebView2 has loaded Hachidori by the time the page is up: start its engine.
    hachidoriStart().catch(() => {});
    // Without Windows' HEVC Video Extensions, WebView2 plays no HEVC: Telly converts those rips.
    videoPlayed(["hevc", "hevc-10"])
      .then((video) => call("webviewPlays", { video }))
      .catch(() => {});
    return stop;
  });
</script>

<svelte:window {onkeydown} />

<div class="shell" class:dark={app.dark} class:bare>
  {#if !app.fullscreen && !app.compact && !onPhone}<TitleBar />{/if}
  <div class="pages">
    <main class="body">
      {@render children()}
    </main>
    {#if !bare}<Nav />{/if}
  </div>
  <Toasts />
</div>

<style>
  .shell { position: fixed; inset: 0; display: flex; flex-direction: column; background: var(--bg); }
  .shell.dark { background: var(--vid); }
  .pages { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  /* Room for the bar of pages, for what floats over a page. */
  .shell:not(.bare) { --bar: calc(65px + env(safe-area-inset-bottom)); }
  @media (min-width: 900px) {
    .pages { flex-direction: row; }
    .shell:not(.bare) { --bar: 0px; }
    .body { min-width: 0; }
  }
  .body { position: relative; flex: 1; min-height: 0; overflow: hidden; }
</style>
