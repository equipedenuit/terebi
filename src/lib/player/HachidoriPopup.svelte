<script lang="ts" module>
  // Hachidori's own popup renderer (static/hachidori, copied from the prepared
  // extension by scripts/copy-hachidori-render.mjs), loaded once.
  const SCRIPTS = [
    "vendor/languages/registry.js",
    "reader-options.js",
    "external-links.js",
    "render/glossary.js",
    "render/popup.js",
    "language-text.js",
    "theme-host.js",
  ];
  let loading: Promise<void> | null = null;

  function load(): Promise<void> {
    loading ??= (async () => {
      const css = document.createElement("link");
      css.rel = "stylesheet";
      css.href = "/hachidori/content.css";
      document.head.append(css);
      for (const src of SCRIPTS) {
        await new Promise<void>((resolve, reject) => {
          const s = document.createElement("script");
          s.src = "/hachidori/" + src;
          s.onload = () => resolve();
          s.onerror = () => reject(new Error(`Hachidori's popup couldn't load (${src})`));
          document.head.append(s);
        });
      }
    })();
    return loading;
  }
</script>

<script lang="ts">
  // What a clicked word means on Linux, where Hachidori can't run in the app:
  // Telly's own lookups (lookups.rs), drawn by Hachidori's popup renderer, so
  // it looks as Hachidori does in the browser. Add card mines the shown word.
  import { onDestroy, onMount } from "svelte";
  import type { Found } from "$lib/lookup.svelte";

  let {
    found,
    source,
    sentence,
    offset,
    adding,
    onadd,
  }: { found: Found[]; source: HTMLElement | null; sentence: string; offset: number; adding: string; onadd: (f: Found) => void } = $props();

  let host: HTMLDivElement;
  let view: any = null;
  let popup: HTMLDivElement | null = null;
  let options: any = null;
  let language: any = null;
  let cleanup: (() => void)[] = [];
  let failed = $state("");

  function positionPopup() {
    const g = globalThis as any;
    if (!popup || !source) return;
    const factor = g.HDPopup.popupCoordinateScale(1, options.popupScalePercent);
    const position = g.HDPopup.calculatePopupPosition(
      g.HDPopup.scaleRect(source.getBoundingClientRect(), factor),
      { width: options.popupWidthPx, height: options.popupHeightPx },
      { width: innerWidth * factor, height: innerHeight * factor },
    );
    for (const key of ["left", "top", "width", "height"] as const) popup.style[key] = `${position[key]}px`;
    const edge = g.HDPopup.resolveToolbarPosition(options.popupToolbarPosition, position.placement, popup.dataset.toolbarPosition);
    if (popup.dataset.toolbarPosition !== edge) view?.setToolbarPosition(edge);
  }

  function mineButton(result: Found) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "gsm-hoshidicts-mine-button";
    button.title = "Add a card for this word";
    button.setAttribute("aria-label", button.title);
    const icon = document.createElement("span");
    icon.className = "gsm-hoshidicts-mine-icon hd-icon";
    icon.dataset.icon = "add";
    icon.setAttribute("aria-hidden", "true");
    button.append(icon);
    button.addEventListener("click", (e) => {
      e.stopPropagation();
      onadd(result);
    });
    return button;
  }

  function render() {
    const g = globalThis as any;
    if (!view || !source) return;
    const candidate = {
      query: sentence.slice(offset),
      sentence,
      matchOffset: offset,
      sourceElements: [source],
      sourceText: sentence,
      sourceOffset: offset,
    };
    const results = found.map((f) => ({
      ...f,
      trace: f.process,
      preprocessorSteps: 0,
      term: { score: 0, ...f.term, pitches: f.term.pitches.map((p) => ({ transcriptions: [], ...p })) },
    }));
    view.renderResults(results, candidate, {
      ...g.HDPopup.metadataOptions(options),
      language,
      definitionBlurState: "revealed",
      showCompactDefinitionSummary: options.showCompactDefinitionSummary,
      compactDefinitionSummaryCount: options.compactDefinitionSummaryCount,
      compactDefinitionSummaryDictionary: options.compactDefinitionSummaryDictionary,
      dictionaryPresentation: [],
      dictionaryTabGroups: [],
      popupImageSources: null,
      async resolveMedia() {
        throw new Error("Dictionary pictures aren't shown in Telly yet.");
      },
    });
    positionPopup();
  }

  onMount(async () => {
    try {
      await load();
    } catch (e) {
      failed = e instanceof Error ? e.message : String(e);
      return;
    }
    const g = globalThis as any;
    options = { ...g.HDReaderOptions.DEFAULT_OPTIONS };
    language = g.HDThemeHost.createLanguage();
    const shadow = host.attachShadow({ mode: "open" });
    const appearance = g.HDPopup.createPopupAppearance(host);
    popup = document.createElement("div");
    popup.className = "gsm-hoshidicts-popup";
    shadow.append(popup);
    const themeHost = g.HDThemeHost.createThemeHost({
      getOptions: () => options,
      assetUrl: (path: string) => new URL("/hachidori/" + path, location.origin).href,
      onReady() {
        appearance.refreshHighlight();
        positionPopup();
      },
    });
    themeHost.attach(shadow);
    view = themeHost.createView({
      document,
      window,
      popup,
      language,
      // The word is marked by the player (telly-look), which leaves furigana out.
      sourceHighlighter: g.HDPopup.createSourceHighlighter(window, document, "gsm-hoshidicts-match", shadow),
      appendExpressionRuby: g.HDGlossary.appendExpressionRuby,
      createPronunciationPitchAccent: g.HDGlossary.createPronunciationPitchAccent,
      appendTextOnlyGlossary: g.HDGlossary.appendTextOnlyGlossary,
      appendStructuredImage: g.HDGlossary.appendStructuredImage,
      parseTagList: g.HDGlossary.parseTagList,
      getPopupColumns: () => options.popupColumns,
      getImageHoverPreview: () => options.imageHoverPreview,
      getPopupScalePercent: () => options.popupScalePercent,
      customButtons: options.customButtons,
      positionPopup,
      sourceHighlightEnabled: false,
      onKanjiClick() {},
      onAddCustomEntry() {},
      onCustomLinkClick() {},
      onResultsRendered({ miningActions = [] }: { miningActions?: { actions: HTMLElement; result: Found }[] }) {
        for (const { actions, result } of miningActions) actions?.prepend(mineButton(result));
      },
    });
    view.setSourceHighlightEnabled(false);
    appearance.update(options);
    void themeHost.sync();
    cleanup.push(() => view?.destroy(), () => appearance.destroy());
    const reposition = () => positionPopup();
    addEventListener("resize", reposition);
    cleanup.push(() => removeEventListener("resize", reposition));
    render();
  });

  // A new lookup in the same popup.
  $effect(() => {
    void found;
    void source;
    void offset;
    render();
  });

  // While a card is being added, the buttons wait.
  $effect(() => {
    const busy = !!adding;
    for (const b of popup?.parentNode?.querySelectorAll?.(".gsm-hoshidicts-mine-button") ?? []) (b as HTMLButtonElement).disabled = busy;
  });

  onDestroy(() => {
    for (const f of cleanup) f();
  });
</script>

<div class="hd-host" bind:this={host} lang="ja"></div>
{#if failed}<p class="hd-failed">{failed}</p>{/if}

<style>
  .hd-host { position: fixed; left: 0; top: 0; width: 0; height: 0; z-index: 40; }
  .hd-failed { position: absolute; left: 50%; top: 12px; transform: translateX(-50%); z-index: 40; background: var(--vid-panel); color: var(--vid-ink); padding: 8px 12px; border-radius: 8px; font: 500 14px var(--font-ui); }
</style>
