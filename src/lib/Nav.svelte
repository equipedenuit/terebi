<script lang="ts">
  import { page } from "$app/state";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { app } from "./state.svelte";

  /** Telly's pages: under the thumb on a phone, down the side in a wide window. */
  const PAGES: { href: string; name: string; icon: IconName; also: string[] }[] = [
    { href: "/", name: "Library", icon: "library", also: ["/show", "/anime", "/premine"] },
    { href: "/search", name: "Search", icon: "search", also: ["/recommended", "/downloads"] },
    { href: "/processing", name: "Downloads", icon: "download", also: [] },
    { href: "/stats", name: "Statistics", icon: "stats", also: ["/stats/show"] },
  ];
  const at = $derived(page.url.pathname);
  /** Something is downloading or being prepared, here or for the phone. */
  const busy = $derived(!!app.activity?.downloading || !!app.activity?.tasks.length || !!app.phone?.getting.some((g) => g.state !== "failed"));
</script>

<nav aria-label="Pages">
  {#each PAGES as p (p.href)}
    <a href={p.href} aria-current={at === p.href || p.also.includes(at) ? "page" : undefined}>
      <span class="ic"><Icon name={p.icon} />{#if p.href === "/processing" && busy}<i></i>{/if}</span>
      <span>{p.name}</span>
    </a>
  {/each}
</nav>

<style>
  nav { view-transition-name: nav; flex: none; display: flex; justify-content: space-around; padding: 8px 8px calc(8px + env(safe-area-inset-bottom)); background: var(--bg); border-top: 1px solid var(--rule); user-select: none; -webkit-user-select: none; }
  a { flex: 1; display: grid; justify-items: center; gap: 3px; font: 600 11.5px/1.3 var(--font-ui); color: var(--ink-3); text-decoration: none; -webkit-tap-highlight-color: transparent; }
  .ic { position: relative; display: grid; place-items: center; width: 60px; height: 30px; border-radius: 15px; transition: background .12s; }
  .ic :global(svg) { width: 22px; height: 22px; }
  .ic i { position: absolute; top: 3px; right: 15px; width: 9px; height: 9px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 2px var(--bg); }
  a:hover, a[aria-current] { color: var(--ink); }
  a:hover .ic { background: var(--surface); }
  a[aria-current] .ic { background: var(--tint-bg); color: var(--tint-ink); }
  @media (min-width: 900px) {
    nav { order: -1; width: 92px; flex-direction: column; justify-content: flex-start; gap: 20px; padding: 20px 6px; border-top: 0; border-right: 1px solid var(--rule); }
    a { flex: none; font-size: 12px; }
  }
</style>
