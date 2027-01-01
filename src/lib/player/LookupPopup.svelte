<script lang="ts">
  // What a tapped word means, on the phone (lookup.svelte.ts): each word the
  // tap starts, the longest first, in Hachidori's own popup
  // (lib/dictionary-popup), as the PC shows a word. Its + adds a card, and a
  // word tapped in a definition is looked up in its place. A dictionary that
  // couldn't be installed is said under it. It takes the room above the line
  // being read (`under`), which stays where it is.
  import { onMount, untrack } from "svelte";
  import type { DictionaryPopup } from "$lib/dictionary-popup";
  import { onPhone } from "$lib/phone";
  import { swipeDown } from "$lib/swipe-down";
  import { dictionaryStyles, lookUp, progress, type Found } from "$lib/lookup.svelte";

  /** `under`: the line being read, which the popup takes the room above. `fill`: on the second screen it takes the room it's given instead. `sheet`: a sheet at the foot of the upright player, in the app's colors, as in Mimizuku. `ask`: how a word tapped in a definition is looked up there. */
  let { found, error, onadd, under = null, fill = false, sheet = false, onclose, ask = lookUp }: { found: Found[]; error: string; onadd: (f: Found) => void; under?: HTMLElement | null; fill?: boolean; sheet?: boolean; onclose?: () => void; ask?: (text: string) => Promise<Found[]> } = $props();

  /** One entry per word and reading: a word the deinflector found twice is shown once. */
  function once(list: Found[]): Found[] {
    return list.filter((f, i) => list.findIndex((g) => g.term.expression === f.term.expression && g.term.reading === f.term.reading) === i);
  }
  const entries = $derived(once(found));
  /** What the popup says when there's no entry to show. */
  const said = $derived(
    error ||
      (entries.length
        ? ""
        : progress.installing
          ? `Installing dictionaries (${progress.installing}).`
          : !progress.count
            ? onPhone
              ? "No dictionaries. They are copied from the PC when it is connected."
              : "No dictionaries. Their folder can be selected in Settings, Dictionaries and Names."
            : "No word found."),
  );

  /** The popup flat on the page, for the second screen. */
  const FLAT = `
    .gsm-hoshidicts-popup { border: 0 !important; border-radius: 0 !important; box-shadow: none !important; }
    .gsm-hoshidicts-primary-header { padding: 4px 14px !important; }
    .gsm-hoshidicts-content-scroll { padding: 2px 14px 10px !important; }
    .gsm-hoshidicts-glossary-card { border: 0 !important; border-radius: 0 !important; padding: 2px 0 6px !important; background: none !important; }
  `;

  /** The sheet of the upright player. The sizes are those of Mimizuku's dictionary (web/style.css): change them together. */
  const SHEET = `
    .gsm-hoshidicts-popup {
      --hoshidicts-palette-base-100: var(--sheet) !important; --hoshidicts-palette-base-200: var(--surface) !important; --hoshidicts-palette-base-300: var(--sunk) !important;
      --hoshidicts-palette-base-content: var(--ink) !important; --hoshidicts-palette-primary: var(--accent) !important; --hoshidicts-palette-primary-content: var(--btn-ink) !important;
      --hoshidicts-palette-secondary: var(--accent) !important; --hoshidicts-palette-accent: var(--accent) !important;
      border: 0 !important; border-radius: 0 !important; box-shadow: none !important; background: none !important; font-family: var(--font-ui) !important;
    }
    .gsm-hoshidicts-result-chrome { max-height: none !important; overflow: visible !important; background: none !important; border: 0 !important; }
    .gsm-hoshidicts-primary-header { align-items: flex-end !important; padding: 6px 18px 2px !important; background: none !important; border: 0 !important; }
    .gsm-hoshidicts-content-scroll { padding: 6px 18px 18px !important; }
    .gsm-hoshidicts-expression { font: 700 30px/1.2 var(--font-jp-title) !important; }
    .gsm-hoshidicts-expression rt { font: 500 13px/1.3 var(--font-ui) !important; color: var(--ink-2) !important; }
    .gsm-hoshidicts-glossary-card { padding: 10px 12px 12px !important; border: 1px solid var(--rule) !important; border-radius: 12px !important; background: none !important; box-shadow: none !important; }
    .gsm-hoshidicts-glossary-grid { gap: 10px !important; }
    .gsm-hoshidicts-definitions { padding: 0 !important; list-style: none !important; }
    .gsm-hoshidicts-dictionary-tag { --tag-color: var(--dict) !important; padding: 3px 9px !important; margin-bottom: 6px !important; border: 0 !important; border-radius: 4px !important; background: var(--dict) !important; color: #fff !important; font: 700 11px/1.3 var(--font-ui) !important; }
    .gsm-hoshidicts-glossary-content { font-size: 16px !important; line-height: 1.55 !important; }
    .gsm-hoshidicts-mine-button { width: auto !important; min-width: 44px !important; height: 36px !important; flex: none !important; padding: 0 14px !important; border: 0 !important; border-radius: 18px !important; background: var(--surface) !important; color: var(--accent) !important; font: 700 14px/1 var(--font-ui) !important; }
    .gsm-hoshidicts-mine-button[data-card-state="add"] .gsm-hoshidicts-mine-icon { display: none !important; }
    .gsm-hoshidicts-mine-button[data-card-state="add"]::after { content: "Add to Anki"; }
  `;

  /** Each dictionary keeps one color, the same as in Mimizuku (app/db.py); another one gets its color from its name. */
  const COLORS = ["#3d78a8", "#b8553f", "#2f8a76", "#8a5fb0", "#a8742a", "#b04a78", "#5f8a3a", "#6e6a62"];
  const KNOWN: [string, number][] = [["daijirin", 2], ["明鏡", 1], ["小学館例解", 0], ["Jitendex", 3]];
  function colorOf(dictionary: string): string {
    const known = KNOWN.find(([name]) => dictionary.startsWith(name));
    return COLORS[known ? known[1] : 4 + ([...dictionary].reduce((a, c) => a + c.codePointAt(0)!, 0) % 4)];
  }
  const colors = () =>
    [...new Set(entries.flatMap((e) => e.term.glossaries.map((g) => g.dictionary)))].map((d) => `[data-dictionary=${JSON.stringify(d)}] { --dict: ${colorOf(d)}; }`).join("\n");

  let host = $state<HTMLDivElement | null>(null);
  let popup: DictionaryPopup<Found> | null = null;

  /** Shows the words tapped. Not again for a lookup inside the popup, which changes the styles kept but not the words. */
  function show() {
    // Read even while the popup is still loading, so the next words looked up are shown too.
    const words = entries;
    if (said) popup?.notice(said);
    else {
      if (sheet) popup?.setTheme({ css: SHEET + colors() });
      popup?.render(words, { styles: untrack(() => dictionaryStyles.list) });
    }
  }

  onMount(() => {
    let gone = false;
    // Loaded when a word is first tapped: the popup is Hachidori's whole renderer, which the PC's player never needs.
    import("$lib/dictionary-popup").then(({ createDictionaryPopup }) => {
      if (gone || !host) return;
      // Hachidori's own colours, which are dark, as the full-screen player is. The sheet puts the app's over them.
      popup = createDictionaryPopup<Found>(host, {
        theme: "default",
        // Nearly solid, where Hachidori's is 85%: over a page that's enough, but the player's own words showed through.
        opacity: sheet ? 100 : 97,
        // On the second screen it's the whole page, as LFG's panel is: no box around it, nor around each definition.
        css: sheet ? SHEET : fill ? FLAT : undefined,
        onAddCard: (f) => onadd(f),
        lookup: async (text) => ({ results: once(await ask(text)), styles: dictionaryStyles.list }),
      });
      show();
    });
    return () => {
      gone = true;
      popup?.destroy();
    };
  });

  $effect(show);

  let box = $state<HTMLDivElement | null>(null);
  /** How tall the popup may be, in px (0 until it's measured), and whether it goes over the line for want of room above it. */
  let room = $state(0);
  let over = $state(false);
  /** The least height an entry can be read in. */
  const LEAST = 130;

  // The room between the top of the player and the line, kept as either changes size.
  $effect(() => {
    const [popupBox, line] = [box, under];
    const player = popupBox?.offsetParent;
    if (!popupBox || !player || sheet) return;
    const measure = () => {
      const top = player.getBoundingClientRect().top + 8;
      const above = line && line.offsetHeight > 0 ? line.getBoundingClientRect().top - 8 - top : 0;
      over = above < LEAST;
      room = Math.round(over ? player.clientHeight - 16 : above);
    };
    const watch = new ResizeObserver(measure);
    watch.observe(player);
    if (line) watch.observe(line);
    measure();
    return () => watch.disconnect();
  });

  /** The entry a controller is on. */
  let current = 0;
  $effect(() => {
    void entries;
    current = 0;
  });

  /** A controller's L1 and R1: on to the entry before or after. */
  export function step(by: number) {
    current = Math.min(entries.length - 1, Math.max(0, current + by));
    popup?.setCurrent(current);
  }

  /** A controller's A: adds the card of the entry it's on. */
  export function add() {
    if (entries[current]) onadd(entries[current]);
  }

  /** A controller's right stick: scrolls the definitions. */
  export function scroll(by: number) {
    const inside = popup?.element.shadowRoot?.querySelectorAll<HTMLElement>("*") ?? [];
    [...inside].find((el) => el.scrollHeight > el.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(el).overflowY))?.scrollBy(0, by);
  }

  /** A controller's B: back from a word looked up in a definition. False when there's nothing to go back to. */
  export function back(): boolean {
    return popup?.back() ?? false;
  }
</script>

{#if sheet}<button type="button" class="shade" aria-label="Close Dictionary" onclick={onclose}></button>{/if}
<div class="popup" class:over={over && !fill} class:fill class:low={sheet} role="dialog" aria-label="Dictionary" use:swipeDown={sheet ? onclose : undefined} bind:this={box} style:max-height={room && !fill ? `${room}px` : null}>
  {#if sheet}<span class="grip" aria-hidden="true"></span>{/if}
  <div class="entries" bind:this={host}></div>
  {#if progress.failed && !error}<p class="note">{progress.failed}</p>{/if}
</div>

<style>
  /* Above the line being read (z-index 31), and as tall as the room there. Over it only when that's too little to read an entry in. */
  .popup { position: absolute; left: 50%; top: 8px; transform: translateX(-50%); width: min(560px, calc(100% - 24px)); max-height: calc(100% - 16px); display: flex; flex-direction: column; gap: 6px; z-index: 30; }
  .popup.over { z-index: 32; }
  /* Hachidori's popup draws its own box. It's as tall as its entries, and no taller than this may be: past that the definitions scroll inside. */
  .entries { flex: 0 1 auto; min-height: 0; display: flex; flex-direction: column; }
  .popup.fill { position: static; transform: none; width: auto; max-height: none; flex: 1; min-height: 0; }
  .popup.low { top: auto; bottom: 0; left: 0; right: 0; transform: none; width: auto; max-width: 760px; max-height: 72dvh; margin: 0 auto; gap: 0; padding-bottom: var(--bar-bottom, 0px); border-radius: 18px 18px 0 0; --surface: var(--on-sheet); background: var(--sheet); box-shadow: 0 -6px 30px rgba(0, 0, 0, .18); z-index: 33; animation: sheet-in .22s var(--ease); }
  .shade { position: absolute; inset: 0; z-index: 32; padding: 0; border: 0; background: rgba(0, 0, 0, .28); animation: shade-in .2s ease-out; }
  .grip { flex: none; width: 38px; height: 5px; margin: 8px auto 2px; border-radius: 3px; background: var(--rule); }
  .low .note { margin: 0 18px 12px; background: var(--surface); color: var(--ink-2); }
  @keyframes sheet-in { from { transform: translateY(40px); opacity: 0; } }
  @keyframes shade-in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .popup.low, .shade { animation: none; } }
  .note { flex: none; margin: 0; padding: 6px 12px; border-radius: 10px; background: rgba(39, 38, 48, .92); color: var(--vid-ink-2); font-size: 14px; }
</style>
