// Anime added to the library before any of its episodes (planned.rs). They're
// listed in the Library with the shows, and each has a page (routes/entry) to
// download it from. One leaves the list once its first episode is there.
import { call, callKept, errorText, kept, type Pick, type Planned, type ShowCard } from "./api";
import { toast } from "./toast-store.svelte";

export const planned = $state<{ list: Planned[] }>({ list: kept<Planned[]>("planned") ?? [] });

export async function loadPlanned(): Promise<void> {
  planned.list = await callKept<Planned[]>("planned").catch(() => planned.list);
}

export const isPlanned = (anilistId: number) => planned.list.some((p) => p.id === anilistId);

async function change(cmd: string, args: Record<string, unknown>, failed: string): Promise<boolean> {
  try {
    planned.list = await call<Planned[]>(cmd, args);
    return true;
  } catch (e) {
    toast({ key: "planned", state: "failed", title: failed, text: errorText(e) });
    return false;
  }
}

export const addPlanned = (pick: Pick) => change("addPlanned", { pick: $state.snapshot(pick) }, `Could not add ${pick.title}`);
export const removePlanned = (p: Pick) => change("removePlanned", { id: p.id }, `Could not remove ${p.title}`);

/** The anime whose pages were opened, by AniList ID: a page opens with what its cover knew. */
const seen = new Map<number, Pick>();

/** The address of an anime's page: its show's when it has episodes here. */
export function entryLink(p: Pick): string {
  if (p.show !== null) return `/show?id=${p.show}`;
  seen.set(p.id, p);
  return `/entry?id=${p.id}`;
}

export const entryOf = (anilistId: number): Pick | null => planned.list.find((p) => p.id === anilistId) ?? seen.get(anilistId) ?? null;

/** Whether a card of the Library is an anime without episodes: its ID is minus its AniList ID. */
export const isPlannedCard = (s: ShowCard) => s.id < 0;

/** A planned anime as the Library's other cards are, so that it's sorted and filtered with them. */
export function plannedCard(p: Planned): ShowCard {
  return {
    id: -p.id,
    folder: "",
    title: p.title,
    titleNative: p.native,
    titleEnglish: p.english,
    titleRomaji: p.romaji,
    anilistId: p.id,
    anilistEpisodes: p.episodes,
    format: p.format,
    year: p.year,
    coverUrl: p.cover,
    coverColor: p.color,
    jimakuId: null,
    addedAt: p.addedAt,
    lastWatchedAt: null,
    tmdbId: null,
    cover: p.cover,
    coverCaption: false,
    movie: p.format === "MOVIE",
    wordsUses: 0,
    wordsKnown: 0,
    episodes: 0,
    watched: 0,
    mediaReady: 0,
    subsReady: 0,
    subsFound: 0,
    status: "new",
    next: null,
    cards: 0,
    // Listed by itself, whatever the library has of the same anime.
    series: { id: -1_000_000_000 - p.id, title: p.title, native: p.native, order: 0, parts: 1, next: null },
    library: null,
  };
}
