<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, tick } from "svelte";
  import Icon from "$lib/Icon.svelte";
  import PageTop from "$lib/PageTop.svelte";
  import PhoneConnect from "$lib/PhoneConnect.svelte";
  import LibrarySheet from "$lib/LibrarySheet.svelte";
  import DictionarySettings from "$lib/DictionarySettings.svelte";
  import MichiSettings from "$lib/MichiSettings.svelte";
  import {
    call,
    callKept,
    kept,
    errorText,
    hachidoriInfo,
    hachidoriStart,
    inTauri,
    openHachidoriSettings,
    pickFile,
    pickFolder,
    pickSaveFile,
    relayStatus,
    restartTelly,
    setWindowTitle,
    type Backup,
    type BackupFile,
    type ClaudeStatus,
    type DownloadsView,
    type HachidoriInfo,
    type HostStatus,
    type NamesStatus,
    type OwnHachidori,
    type KnownSources, type Settings,
    type DownloadLibrary,
    type LibraryView,
    type MissingRips,
    type ShowMove,
    type Status,
  } from "$lib/api";
  import { IN_SETTINGS, askAnki, askJimaku, checks, dictionariesCheck, hachidoriCheck, linked as linkedTo, noteType as noteTypeOf, type AnkiFacts, type Check } from "$lib/checks";
  import { bytes, plural } from "$lib/format";
  import { app, connectPhone } from "$lib/state.svelte";
  import { toast } from "$lib/toast-store.svelte";
  import { SUB_LIFTS, SUB_SIZE, SUB_SIZES, liftText } from "$lib/player/sub-look";
  import { onPhone, ownLookups } from "$lib/phone";

  let settings = $state<Settings>(kept<Settings>("settings") ?? {});
  let status = $state<Status | null>(kept<Status>("status"));
  let hd = $state<HachidoriInfo | null>(null);
  let relay = $state("Off");
  let key = $state(String(kept<Settings>("settings")?.["jimaku.key"] ?? ""));
  let showKey = $state(false);
  let error = $state("");
  let saved = $state<Record<string, boolean>>({});
  let claude = $state<ClaudeStatus | null>(kept<ClaudeStatus>("claudeStatus"));
  let names = $state<NamesStatus | null>(kept<NamesStatus>("namesStatus"));
  let own = $state<OwnHachidori | null>(kept<OwnHachidori>("ownHachidori"));
  /** What Known words chooses from; null while Anki is closed. */
  let sources = $state<KnownSources | null>(kept<KnownSources>("knownSources"));
  /** Whether Jimaku takes the key, and what Anki has, for the list of what's not working. */
  let jimakuWorks = $state<string | null>(null);
  let ankiHas = $state<AnkiFacts | null>(null);
  /** Shows whose rips aren't where Telly has them, and Moved rips' folders and what it found. */
  let away = $state<MissingRips[]>([]);
  let movedFrom = $state("");
  let movedTo = $state("");
  let moved = $state<ShowMove[] | null>(null);
  let libraries = $state<LibraryView[]>(kept<LibraryView[]>("libraries") ?? []);
  /** The computer's network connections, for Downloads to choose the one to download through. */
  let connections = $state<{ name: string; connected: boolean }[]>([]);
  /** The library being added (at: null) or edited in its sheet. */
  let editing = $state<{ at: number | null } | null>(null);

  /** Every part is asked for at once, and shows as it comes. */
  async function load() {
    try {
      await Promise.all([
        callKept<Settings>("settings").then((s) => {
          settings = s;
          key = String(s["jimaku.key"] ?? "");
          askJimaku(s).then((j) => (jimakuWorks = j));
          askAnki(s).then((a) => (ankiHas = a));
        }),
        callKept<Status>("status").then((s) => (status = s)),
        hachidoriInfo().then((h) => (hd = h)),
        relayStatus().then((r) => (relay = r)),
        callKept<NamesStatus>("namesStatus").then((n) => (names = n)),
        callKept<OwnHachidori>("ownHachidori").then((o) => (own = o)),
        callKept<ClaudeStatus>("claudeStatus").then((c) => (claude = c)),
        callKept<KnownSources>("knownSources").then((k) => (sources = k)).catch(() => (sources = null)),
        callKept<DownloadsView>("downloads").then((d) => (downloadsFolder = d.folder)).catch(() => {}),
        callKept<LibraryView[]>("libraries").then((l) => (libraries = l)),
        call<{ name: string; connected: boolean }[]>("connections").then((c) => (connections = c)).catch(() => {}),
        loadAway(),
      ]);
    } catch (e) {
      error = errorText(e);
    }
  }

  /** The PC's side of the phone (phone.rs). */
  let phone = $state<{ on: boolean; listening: boolean; code: string; addresses: string[]; phones: { id: string; name: string; at: number }[] } | null>(null);
  async function setPhone(on: boolean) {
    phone = await call("setPhoneSharing", { on });
    // The server takes a moment to start listening.
    setTimeout(async () => (phone = await call("phoneSharing")), 3500);
  }
  async function forgetPhone(id: string) {
    phone = await call("forgetPhone", { id });
  }

  onMount(() => {
    app.dark = false;
    setWindowTitle("Settings — Terebi");
    // The phone has only the settings of watching: nothing else here is its to ask about.
    if (onPhone) {
      callKept<Settings>("settings").then((s) => (settings = s)).catch((e) => (error = errorText(e)));
      return;
    }
    load();
    call<typeof phone>("phoneSharing").then((p) => (phone = p)).catch(() => {});
    let unlisten: (() => void) | null = null;
    let left = false;
    if (inTauri) {
      import("@tauri-apps/api/event")
        .then(({ listen }) =>
          listen<HostStatus>("hachidori-status", (e) => {
            if (hd) hd.status = e.payload;
          }),
        )
        // Left before it was listening: it stops at once.
        .then((u) => (left ? u() : (unlisten = u)))
        // Without it, Hachidori's status stays as it was when the page opened.
        .catch(() => {});
    }
    const timer = setInterval(async () => {
      status = await call<Status>("status").catch(() => status);
      relay = await relayStatus().catch(() => relay);
      names = await call<NamesStatus>("namesStatus").catch(() => names);
      own = await call<OwnHachidori>("ownHachidori").catch(() => own);
      // A library being read: its count goes up as its shows are added.
      if (libraries.some((l) => l.adding)) libraries = await call<LibraryView[]>("libraries").catch(() => libraries);
      if (status?.anki && !ankiHas) ankiHas = await askAnki(settings);
      // A VPN connecting or dropping shows in the list of connections.
      if (pane === "library") connections = await call<{ name: string; connected: boolean }[]>("connections").catch(() => connections);
    }, 5000);
    return () => {
      left = true;
      clearInterval(timer);
      unlisten?.();
    };
  });

  async function set(k: string, value: unknown) {
    settings[k] = value;
    try {
      await call("setSetting", { key: k, value });
      saved[k] = true;
      setTimeout(() => (saved[k] = false), 1500);
      // What's not working is checked again for what changed.
      if (k === "jimaku.key") askJimaku(settings).then((j) => (jimakuWorks = j));
      if (k.startsWith("anki.")) askAnki(settings).then((a) => (ankiHas = a));
      if (k === "openrouter.key") callKept<ClaudeStatus>("claudeStatus").then((c) => (claude = c)).catch(() => {});
    } catch (e) {
      toast({ key: "set", state: "failed", title: "Not saved", text: errorText(e) });
    }
  }

  /** A choice of which cards count as known, and how many notes it finds. */
  async function setKnown(k: string, value: unknown) {
    await set(k, value);
    callKept<KnownSources>("knownSources").then((s) => (sources = s)).catch(() => {});
  }

  /** The note types that count: none chosen means every one with the word's field. */
  const knownTypes = $derived(Array.isArray(settings["known.noteTypes"]) ? (settings["known.noteTypes"] as string[]) : []);

  /** The note types ticked: every one when none was chosen. The last one can't be unticked, as none chosen is every one. */
  const tickedTypes = $derived(knownTypes.length ? knownTypes : (sources?.noteTypes ?? []));

  function toggleKnownType(type: string) {
    const all = sources?.noteTypes ?? [];
    const next = tickedTypes.includes(type) ? tickedTypes.filter((t) => t !== type) : [...tickedTypes, type];
    if (!next.length) return;
    setKnown("known.noteTypes", all.every((t) => next.includes(t)) ? [] : next);
  }

  const str = (k: string, d = "") => String(settings[k] ?? d);
  /** A speed limit as typed, in whole KB a second: 0 (no limit) for nothing or less. */
  const speed = (typed: string) => Math.max(0, Math.round(Number(typed) || 0));
  const bool = (k: string, d: boolean) => (typeof settings[k] === "boolean" ? (settings[k] as boolean) : d);

  /** Settings' pages, as the list at its side has them. */
  const PAGES = [
    { id: "overview", name: "Overview" },
    { id: "library", name: "Library and Downloads" },
    { id: "subtitles", name: "Subtitles" },
    { id: "playing", name: "Playback" },
    { id: "cards", name: "Cards and Anki" },
    { id: "lookups", name: "Dictionaries and Names" },
    { id: "explain", name: "Explanations and Recaps" },
    { id: "keys", name: "Keys and Accounts" },
    { id: "backup", name: "Backup and Data" },
  ];
  const pageName = (id: string) => PAGES.find((p) => p.id === id)?.name ?? "";

  /** What the search looks through: each setting, its page, and the group it's in there, which a link to Settings can name (/settings#moved). `words` are what else it might be looked for by. */
  const FIND: { label: string; page: string; group: string; words?: string }[] = [
    { label: "Libraries", page: "library", group: "libraries", words: "folders series movies add library look for new shows" },
    { label: "Folder for new shows", page: "library", group: "downloads", words: "downloads" },
    { label: "Search site", page: "library", group: "downloads", words: "address tracker turn on" },
    { label: "Download and upload speed, at most", page: "library", group: "downloads", words: "torrent limit rate bandwidth" },
    { label: "Seed finished downloads", page: "library", group: "downloads", words: "torrent seeding upload stop" },
    { label: "Open a port on the router (UPnP)", page: "library", group: "downloads", words: "torrent upnp port forwarding" },
    { label: "Network connection", page: "library", group: "downloads", words: "torrent vpn network adapter bind" },
    { label: "Free space to keep", page: "library", group: "downloads", words: "torrent disk space room" },
    { label: "Moved files", page: "library", group: "moved", words: "drive letter folder find" },
    { label: "Free up space", page: "library", group: "disk", words: "disk copies" },
    { label: "Folder for converted episodes", page: "library", group: "disk", words: "disk space" },
    { label: "Jimaku", page: "subtitles", group: "finding" },
    { label: "Subtitle size", page: "subtitles", group: "finding" },
    { label: "Show translations", page: "subtitles", group: "finding", words: "translate french english both" },
    { label: "Translation language", page: "subtitles", group: "finding", words: "translate french english" },
    { label: "Generated subtitles", page: "subtitles", group: "machine", words: "kanaria openrouter model mai-transcribe elevenlabs" },
    { label: "Play next episode automatically", page: "playing", group: "play", words: "autoplay countdown" },
    { label: "Resume when the dictionary is closed", page: "playing", group: "play", words: "lookup pause word popup" },
    { label: "Skip endings", page: "playing", group: "play", words: "outro credits" },
    { label: "End card", page: "playing", group: "play", words: "summary stats countdown" },
    { label: "Episodes to convert ahead", page: "playing", group: "play" },
    { label: "Convert all episodes while idle", page: "playing", group: "play" },
    { label: "Phone", page: "playing", group: "phone", words: "your phone android pair code sync get from pc" },
    { label: "Pause processing while a game is running", page: "playing", group: "games" },
    { label: "More games", page: "playing", group: "games" },
    { label: "FFmpeg", page: "playing", group: "ffmpeg", words: "ffprobe" },
    { label: "AnkiConnect address", page: "cards", group: "connection" },
    { label: "Anki Beacon", page: "cards", group: "connection" },
    { label: "Deck", page: "cards", group: "cards-where" },
    { label: "Note type", page: "cards", group: "cards-where" },
    { label: "Fields", page: "cards", group: "cards-fields", words: "sentence picture audio source miscinfo" },
    { label: "Margin around the line", page: "cards", group: "cards-fields", words: "clip length" },
    { label: "Known words", page: "cards", group: "known", words: "studied mature deck note types word field" },
    { label: "Link to Hachidori in the browser", page: "lookups", group: "hachidori" },
    { label: "Relay", page: "lookups", group: "hachidori" },
    { label: "Dictionaries", page: "lookups", group: ownLookups ? "dictionaries" : "hachidori", words: "yomitan folder import add order remove" },
    { label: "Hachidori settings", page: "lookups", group: "hachidori" },
    { label: "Character names", page: "lookups", group: "names", words: "spoilers dictionary colour" },
    { label: "Model", page: "explain", group: "answers", words: "claude haiku sonnet opus" },
    { label: "Answer language", page: "explain", group: "answers", words: "english japanese" },
    { label: "Recaps", page: "explain", group: "recap", words: "recap time away" },
    { label: "Jimaku API key", page: "keys", group: "api-keys" },
    { label: "OpenRouter API key", page: "keys", group: "api-keys" },
    { label: "AniList", page: "keys", group: "accounts", words: "sign in token list" },
    { label: "Claude Code", page: "keys", group: "accounts" },
    { label: "Back up and restore", page: "backup", group: "backup" },
    { label: "Tidepool", page: "backup", group: "tidepool", words: "log" },
    { label: "Michi", page: "backup", group: "michi", words: "study tracker send sync address server" },
    { label: "Data folders", page: "backup", group: "data", words: "folder" },
  ];

  /** What the address names after its #: a page, or a group on one. */
  const named = $derived(decodeURIComponent(page.url.hash.slice(1)));
  const pane = $derived(PAGES.some((p) => p.id === named) ? named : (FIND.find((f) => f.group === named)?.page ?? "overview"));
  /** The page's scrolling box. */
  let box = $state<HTMLElement | null>(null);

  // A page opens at its top; a group named in the address is scrolled to.
  $effect(() => {
    const id = named;
    tick().then(() => {
      const group = PAGES.some((p) => p.id === id) ? null : document.getElementById(id);
      if (group) group.scrollIntoView({ block: "start" });
      else if (box) box.scrollTop = 0;
    });
  });

  /** What's typed in the search, and the settings it finds (null when nothing is typed). */
  let finding = $state("");
  const found = $derived.by(() => {
    const words = finding.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return null;
    return FIND.filter((f) => {
      const text = `${f.label} ${f.words ?? ""} ${pageName(f.page)}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });

  async function chooseFfmpeg() {
    const path = await pickFile("Select FFmpeg", ["exe"], "ffmpeg");
    if (!path) return;
    await set("tools.ffmpeg", path);
    try {
      status = await call<Status>("findTools");
    } catch (e) {
      toast({ key: "tools", state: "failed", title: "Could not search for FFmpeg", text: errorText(e) });
    }
  }

  async function lookAgain() {
    try {
      status = await call<Status>("findTools");
      toast({ key: "tools", state: status.tools.ffmpeg ? "done" : "failed", title: status.tools.ffmpeg ? "FFmpeg found" : "FFmpeg not found", text: status.tools.ffmpeg ?? "Select the program manually." });
    } catch (e) {
      toast({ key: "tools", state: "failed", title: "Could not search for FFmpeg", text: errorText(e) });
    }
  }

  /** Chooses the field of the note type that one of a card's parts goes in. */
  async function setField(k: string, field: string) {
    await set(k, field);
    status = await call<Status>("status").catch(() => status);
  }

  const noteType = $derived(noteTypeOf(settings));

  async function copyBeacon() {
    try {
      await navigator.clipboard.writeText(status?.beaconAddress ?? "");
      toast({ key: "beacon", state: "done", title: "Address copied", text: "Paste it into the Anki Beacon configuration in Anki." });
    } catch {
      toast({ key: "beacon", state: "failed", title: "Could not copy the address", text: "Select it and press Ctrl+C." });
    }
  }

  async function freeAll() {
    try {
      const r = await call<{ episodes: number; bytes: number }>("freeSpace", { show: null });
      toast({ key: "free", state: "done", title: r.episodes ? `Freed ${bytes(r.bytes)}` : "Nothing to free", text: r.episodes ? `Deleted converted copies of ${plural(r.episodes, "watched episode")}.` : "Only converted copies of watched episodes are deleted." });
    } catch (e) {
      toast({ key: "free", state: "failed", title: "Could not free up space", text: errorText(e) });
    }
    // Asked for again every 5 seconds anyway.
    status = await call<Status>("status").catch(() => status);
  }

  /** Moves Telly's copies of episodes to another folder (null: Telly's own again). */
  async function moveCopies(folder: string | null) {
    try {
      status = await call<Status>("setMediaFolder", { folder });
      settings = await call<Settings>("settings");
      toast({ key: "copies", state: "working", title: "Moving converted episodes", text: "Progress is shown in Downloads." }, 6000);
    } catch (e) {
      toast({ key: "copies", state: "failed", title: "The folder was not changed", text: errorText(e) });
    }
  }

  async function chooseCopiesFolder() {
    const folder = await pickFolder("Folder for Converted Episodes");
    if (folder) await moveCopies(folder);
  }

  /** The folders that shows whose folders aren't there were in, for "They were in". */
  const oldFolders = $derived([...new Set(away.filter((a) => a.folderMissing).map((a) => a.folder.replace(/[\\/][^\\/]*[\\/]?$/, "")))]);

  async function loadAway() {
    away = await call<MissingRips[]>("missingRips").catch(() => away);
    if (!movedFrom && oldFolders.length === 1) movedFrom = oldFolders[0];
  }

  async function chooseMoved(which: "from" | "to") {
    const folder = await pickFolder(which === "from" ? "Previous Folder" : "New Folder");
    if (!folder) return;
    if (which === "from") movedFrom = folder;
    else movedTo = folder;
    moved = null;
  }

  /** Shows what Telly finds of the rips of every show in "They were in", in "They’re in now", before anything changes. */
  async function findMoved() {
    try {
      moved = await call<ShowMove[]>("relinkLibrary", { from: movedFrom, to: movedTo });
    } catch (e) {
      moved = null;
      toast({ key: "moved", state: "failed", title: "Could not search the folder", text: errorText(e) });
    }
  }

  async function useMoved() {
    try {
      const done = await call<ShowMove[]>("relinkLibrary", { from: movedFrom, to: movedTo, apply: true });
      const found = done.reduce((n, m) => n + m.found.length, 0);
      const shows = done.filter((m) => m.found.length).length;
      toast({ key: "moved", state: "done", title: `Found ${plural(found, "episode")} of ${plural(shows, "show")}`, text: movedTo });
      moved = null;
    } catch (e) {
      toast({ key: "moved", state: "failed", title: "Nothing was changed", text: errorText(e) });
    }
    loadAway();
  }

  /** Just restored from a backup whose shows' rips aren't where it has them (routes/+page.ts sends you here). */
  const restored = page.url.searchParams.has("restored");

  /** Backing up, and the backup chosen to restore once Telly has read what's in it. */
  let backingUp = $state(false);
  let restoring = $state<BackupFile | null>(null);
  /** "unpacking" while Telly unpacks it; "restart" once only a restart is left to do. */
  let restoreStep = $state<"" | "unpacking" | "restart">("");
  const madeOn = new Intl.DateTimeFormat(undefined, { dateStyle: "long", timeStyle: "short" });

  async function backUp() {
    const d = new Date();
    const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const path = await pickSaveFile("Save Backup", ["zip"], "Terebi backup", `Terebi backup ${day}.zip`);
    if (!path) return;
    backingUp = true;
    try {
      const made = await call<Backup & { path: string; bytes: number }>("backUp", { path });
      toast({ key: "backup", state: "done", title: `Backup created: ${plural(made.shows, "show")}, ${bytes(made.bytes)}`, text: made.path });
    } catch (e) {
      toast({ key: "backup", state: "failed", title: "Could not create the backup", text: errorText(e) });
    }
    backingUp = false;
  }

  /** Reads what's in a backup, for Restore and restart to confirm. */
  async function chooseBackup() {
    const path = await pickFile("Select Backup", ["zip"], "Terebi backup");
    if (!path) return;
    try {
      restoring = await call<BackupFile>("readBackup", { path });
      restoreStep = "";
    } catch (e) {
      toast({ key: "restore", state: "failed", title: "Could not read the backup", text: errorText(e) });
    }
  }

  /** Unpacks the backup beside the library, and starts Telly again: it takes the library's place as Telly starts. */
  async function restore() {
    if (!restoring) return;
    restoreStep = "unpacking";
    try {
      await call("restoreBackup", { path: restoring.path });
    } catch (e) {
      restoreStep = "";
      toast({ key: "restore", state: "failed", title: "Could not restore the backup", text: errorText(e) });
      return;
    }
    restoreStep = "restart";
    await restartTelly().catch(() => {});
  }

  const movedFound = $derived(moved?.reduce((n, m) => n + m.found.length, 0) ?? 0);
  const movedTotal = $derived(moved?.reduce((n, m) => n + m.found.length + m.missing.length, 0) ?? 0);
  const movedShows = $derived(moved?.filter((m) => m.found.length).length ?? 0);

  async function chooseDictionaries() {
    const folder = await pickFolder("Dictionary Folder");
    if (!folder) return;
    await set("hachidori.dictionaries", folder);
    own = await call<OwnHachidori>("ownHachidori").catch(() => own);
  }

  const linked = $derived(linkedTo(hd));

  const dictText = $derived(own ? dictionariesCheck(own, hd).text : "");

  const ankiText = $derived.by(() => {
    if (!own || linked) return "";
    if (own.ankiError) return `Anki setup of Hachidori: ${own.ankiError}`;
    return own.deck
      ? `Cards are added to ${own.deck} as ${own.model}.`
      : `Cards are added to the deck of the show as ${own.model}.`;
  });

  async function restartHachidori() {
    try {
      await hachidoriStart();
      hd = await hachidoriInfo();
    } catch (e) {
      toast({ key: "hd", state: "failed", title: "Could not restart Hachidori", text: errorText(e) });
    }
  }

  const hdText = $derived(hachidoriCheck(hd).text);

  /** Every check, the setup's own, once enough is known to say. */
  const all = $derived(status && claude && (hd || !inTauri) ? checks({ settings, status, jimaku: jimakuWorks, anki: ankiHas, own, hd, claude }) : null);
  const check = (id: string): Check | undefined => all?.find((c) => c.id === id);
  const jimaku = $derived(check("jimaku"));
  /** The Overview's three lists: what isn't working, what is, and what's optional and not set up or still being found out. */
  const broken = $derived(all?.filter((c) => c.state === "bad" || c.state === "warn") ?? []);
  const working = $derived(all?.filter((c) => c.state === "ok") ?? []);
  const idle = $derived(all?.filter((c) => c.state === "off" || c.state === "wait") ?? []);
  /** The pages with something not working on them, and how badly. */
  const marks = $derived.by(() => {
    const on: Record<string, "bad" | "warn"> = {};
    for (const c of broken) {
      const at = IN_SETTINGS[c.id]?.page;
      if (at && on[at] !== "bad") on[at] = c.state === "bad" ? "bad" : "warn";
    }
    return on;
  });
  const summary = $derived.by(() => {
    if (!all) return "Checking…";
    if (!broken.length) return "No problems found.";
    return `${plural(broken.length, "problem")} found.`;
  });

  const relayText = $derived(
    ({ Off: "Off", Running: "Running", Anki: "Off while Anki is open: Hachidori Relay is used", PortBusy: "Port 8771 is used by another program" } as Record<string, string>)[relay] ?? relay,
  );

  async function remakeNames() {
    try {
      names = await call<NamesStatus>("rebuildNames");
      toast({ key: "names", state: "working", title: "Rebuilding the character dictionary", text: "Progress is shown in Downloads." }, 6000);
    } catch (e) {
      toast({ key: "names", state: "failed", title: "Could not rebuild the character dictionary", text: errorText(e) });
    }
  }

  const namesText = $derived.by(() => {
    const n = names;
    if (!n) return "";
    if (!n.enabled) return "Off.";
    if (n.working) return `${n.working.label}…`;
    if (n.buildError) return `Could not create the dictionary: ${n.buildError}`;
    if (!n.summary) return "Created when the first show is watched.";
    const what = `${n.summary.characters} characters from ${n.summary.shows.join(", ")} (${bytes(n.summary.bytes)})`;
    if (n.imported) return `Installed${n.importedTo && n.importedTo !== "telly" ? ` in ${n.importedTo}` : ""}: ${what}.`;
    if (n.error) return `Not installed in Hachidori: ${n.error}. The next attempt is in 5 minutes.`;
    return `Waiting to be installed in Hachidori: ${what}.`;
  });

  async function getKanaria() {
    try {
      await call("getKanaria");
      toast({ key: "kanaria", state: "working", title: "Downloading Kanaria", text: "Progress is shown in Downloads." }, 6000);
    } catch (e) {
      toast({ key: "kanaria", state: "failed", title: "Could not download Kanaria", text: errorText(e) });
    }
  }

  /** OpenRouter's models for making subtitles, and who each one's are marked as made by. The first is used until one is picked. */
  const ROUTER_MODELS = [
    ["microsoft/mai-transcribe-2.5", "MAI-Transcribe 2.5", "MAI-Transcribe"],
    ["elevenlabs/scribe-v2", "ElevenLabs Scribe v2", "ElevenLabs"],
    ["openai/whisper-large-v3", "Whisper large v3", "Whisper"],
  ];
  let showRouterKey = $state(false);
  /** Where new shows are downloaded when no folder is chosen. */
  let downloadsFolder = $state("");
  /** Saves the list of libraries, then lists them again with what's in them. The shows in a folder no library has any more leave Telly, so it asks first. */
  async function saveLibraries(list: DownloadLibrary[]) {
    const value = list.map(({ name, kind, folders, downloads }) => ({ name, kind, folders, downloads }));
    const leaving = await call<number>("showsLeaving", { libraries: value }).catch(() => 0);
    if (leaving && !confirm(`Remove ${plural(leaving, "show")} from the library?\n\nThey are in the removed folders. The video files are kept. Converted copies and downloaded subtitles are deleted.`)) return;
    editing = null;
    await set("libraries", value);
    libraries = await call<LibraryView[]>("libraries").catch(() => libraries);
  }
  /** Looks in a library's folders for new shows now; its count goes up as they're added. */
  async function lookIn(at: number) {
    try {
      libraries = await call<LibraryView[]>("lookInLibrary", { at });
    } catch (e) {
      toast({ key: "library", state: "failed", title: "Could not read the library", text: errorText(e) });
    }
  }
  /** Puts the library from its sheet in the list: in its place when edited, else at the end. */
  function saveLibrary(library: DownloadLibrary) {
    const at = editing?.at ?? null;
    saveLibraries(at === null ? [...libraries, library] : libraries.map((l, i) => (i === at ? library : l)));
  }
  async function chooseDownloadsFolder() {
    const folder = await pickFolder("Folder for New Shows");
    if (folder) await setDownloadsFolder(folder);
  }

  /** Chooses where new shows go (null: Downloads\Telly), and shows where that is now. */
  async function setDownloadsFolder(folder: string | null) {
    await set("downloads.folder", folder);
    downloadsFolder = await call<DownloadsView>("downloads").then((d) => d.folder).catch(() => downloadsFolder);
  }
  const routerMaker = $derived((ROUTER_MODELS.find(([id]) => id === str("openrouter.model")) ?? ROUTER_MODELS[0])[2]);

  /** Telly's app on AniList, whose page shows an access token to paste here. */
  const ANILIST_CLIENT_ID = "56672";
  let anilistToken = $state("");

  async function anilistSignIn() {
    try {
      await call("anilistSignIn", { token: anilistToken.trim() });
      anilistToken = "";
      settings = await call<Settings>("settings");
    } catch (e) {
      toast({ key: "anilist", state: "failed", title: "Could not sign in", text: errorText(e) });
    }
  }

  async function anilistSignOut() {
    try {
      await call("anilistSignOut");
      settings = await call<Settings>("settings");
    } catch (e) {
      toast({ key: "anilist", state: "failed", title: "Could not sign out", text: errorText(e) });
    }
  }

  async function openLink(link: string) {
    try {
      if (inTauri) {
        const { openUrl } = await import("@tauri-apps/plugin-opener");
        await openUrl(link);
      } else window.open(link);
    } catch (e) {
      toast({ key: "link", state: "failed", title: "Couldn’t open the browser", text: errorText(e) });
    }
  }
</script>

{#snippet dot(state: string)}
  <i class="dot" class:ok={state === "ok"} class:warn={state === "warn"} class:bad={state === "bad"} class:off={state === "off"}></i>
{/snippet}

{#snippet toggle(key: string, fallback: boolean, label: string, help: string, changed?: (on: boolean) => void)}
  <label class="row">
    <span class="what"><b>{label}</b>{#if help}<small>{help}</small>{/if}</span>
    <input type="checkbox" role="switch" class="switch-box" checked={bool(key, fallback)} onchange={async (e) => { const on = e.currentTarget.checked; await set(key, on); changed?.(on); }} />
  </label>
{/snippet}

<!-- The rows Telly on your phone has too, written once for both. -->
{#snippet subtitleLook()}
  <label class="row">
    <span class="what"><b>Subtitle size</b></span>
    <select class="input ctl" value={str("player.subtitleSize", String(SUB_SIZE))} onchange={(e) => set("player.subtitleSize", Number(e.currentTarget.value))}>
      {#each SUB_SIZES as n}<option value={String(n)}>{n} pixels</option>{/each}
    </select>
  </label>
  <label class="row">
    <span class="what"><b>Subtitle position</b></span>
    <select class="input ctl" value={str("player.subtitleLift", "0")} onchange={(e) => set("player.subtitleLift", Number(e.currentTarget.value))}>
      {#each SUB_LIFTS as n}<option value={String(n)}>{liftText(n)}</option>{/each}
    </select>
  </label>
{/snippet}

{#snippet translations()}
  {@render toggle("player.translation", false, "Show translations", "Below the Japanese, for lines already translated.")}
  <label class="row">
    <span class="what"><b>Translation language</b></span>
    <select class="input ctl" value={str("translate.language", "fr")} onchange={(e) => set("translate.language", e.currentTarget.value)}>
      <option value="fr">French</option>
      <option value="en">English</option>
    </select>
  </label>
{/snippet}

{#snippet episodes()}
  {@render toggle("player.autoplay", true, "Play next episode automatically", "")}
  {@render toggle("player.resumeAfterLookup", true, "Resume when the dictionary is closed", "If off, playback stays paused to look up more words.")}
  {@render toggle("player.endCard", false, "End card", "Episode statistics and an 8-second countdown to the next episode.")}
  {@render toggle("player.skipEndings", false, "Skip endings", "Scenes after the credits are still played.")}
{/snippet}

{#snippet nameColours()}
  {@render toggle("player.names", true, "Color character names in subtitles", "")}
{/snippet}

{#snippet recap()}
  {@render toggle("recap.enabled", true, "Show a recap after a break", "")}
  <label class="row">
    <span class="what"><b>Length of the break</b></span>
    <select class="input ctl" value={String(settings["recap.afterHours"] ?? 8)} onchange={(e) => set("recap.afterHours", Number(e.currentTarget.value))} disabled={!bool("recap.enabled", true)}>
      {#each [[1, "1 hour"], [4, "4 hours"], [8, "8 hours"], [24, "1 day"], [72, "3 days"]] as [h, label]}<option value={String(h)}>{label} or more</option>{/each}
    </select>
  </label>
{/snippet}

{#snippet cardField(key: string, value: string, label: string, help: string)}
  <label class="row">
    <span class="what"><b>{label}</b>{#if help}<small>{help}</small>{/if}</span>
    {#if ankiHas?.fields.length}
      <select class="input ctl" {value} onchange={(e) => setField(key, e.currentTarget.value)}>
        {#if !ankiHas.fields.includes(value)}<option {value}>{value}</option>{/if}
        {#each ankiHas.fields as f (f)}<option value={f}>{f}</option>{/each}
      </select>
    {:else}
      <input class="input ctl" {value} onchange={(e) => setField(key, e.currentTarget.value.trim())} />
    {/if}
  </label>
{/snippet}

{#snippet checkRows(list: Check[])}
  <div class="card">
    {#each list as c (c.id)}
      <a class="row" href="#{IN_SETTINGS[c.id]?.page}" data-sveltekit-replacestate>
        {#if c.state === "wait"}<span class="spin"></span>{:else}{@render dot(c.state)}{/if}
        <b class="name">{IN_SETTINGS[c.id]?.name}</b>
        <span class="detail">{c.text}</span>
        <span class="go"><Icon name="back" /></span>
      </a>
    {/each}
  </div>
{/snippet}

{#if onPhone}
  <div class="page scroll phone">
    <PageTop title="Settings" back="/" />
    {#if error}<p class="err">{error}</p>{/if}
    <section class="group">
      <h3>PC</h3>
      {#if app.phone && !app.phone.pc}
        <PhoneConnect />
      {:else if app.phone}
        <div class="card">
          <div class="row">
            {@render dot(app.phone.reachable ? "ok" : "off")}
            <span class="what"><b>{app.phone.pc?.name || "PC"}</b><small>{app.phone.reachable ? "Connected" : "Not reachable"}, {app.phone.pc?.address}</small></span>
            {#if !app.phone.reachable}<button type="button" class="btn quiet small" onclick={() => connectPhone()}>Connect</button>{/if}
          </div>
        </div>
      {/if}
    </section>
    <section class="group">
      <h3>Downloads</h3>
      <div class="card">
        {@render toggle("phone.autoGet", true, "Download next episodes automatically", "Three episodes ahead for shows in progress.")}
        {#if app.phone}<div class="row"><span class="what"><b>Free space on this phone</b></span><span class="muted">{bytes(app.phone.free)}</span></div>{/if}
      </div>
    </section>
    <section class="group">
      <h3>Subtitles</h3>
      <div class="card">{@render subtitleLook()}{@render translations()}{@render nameColours()}</div>
    </section>
    <DictionarySettings />
    <section class="group">
      <h3>Playback</h3>
      <div class="card">
        {@render toggle("player.vertical", true, "Vertical lines", "Japanese is written from top to bottom when the phone is held upright.")}
        {@render toggle("player.sideButtons", true, "Side buttons", "Shown in full screen while the controls are hidden.")}
        {@render episodes()}
      </div>
    </section>
    <section class="group">
      <h3>Recaps</h3>
      <div class="card">{@render recap()}</div>
    </section>
    <MichiSettings />
  </div>
{:else}
<div class="set scroll" bind:this={box}>
  <div class="cols">
    <aside class="side">
      <PageTop title="Settings" back="/" />
      <label class="find">
        <Icon name="search" />
        <input type="search" bind:value={finding} placeholder="Search" aria-label="Search settings" onkeydown={(e) => { if (e.key === "Escape") finding = ""; }} />
      </label>
      {#if found}
        <nav class="pages" aria-label="Settings found">
          {#each found as f (f.group + f.label)}
            <a href="#{f.group}" data-sveltekit-replacestate onclick={() => (finding = "")}><span class="grow">{f.label}<small>{pageName(f.page)}</small></span></a>
          {:else}
            <p class="note">No settings found.</p>
          {/each}
        </nav>
      {:else}
        <nav class="pages" aria-label="Settings">
          {#each PAGES as p (p.id)}
            <a href="#{p.id}" data-sveltekit-replacestate aria-current={pane === p.id ? "page" : undefined}>
              <span class="grow">{p.name}</span>
              {#if marks[p.id]}<i class="dot" class:warn={marks[p.id] === "warn"} class:bad={marks[p.id] === "bad"} role="img" aria-label="Problem"></i>{/if}
            </a>
          {/each}
        </nav>
      {/if}
    </aside>

    <main>
      {#if error}<p class="err">{error}</p>{/if}

      {#if pane === "overview"}
        <div class="head">
          <div>
            <h2>Overview</h2>
            <p class="lede">{summary}</p>
          </div>
          <button type="button" class="btn quiet" onclick={load}>Check Again</button>
          <button type="button" class="btn quiet" onclick={() => goto("/setup")}>Run Setup Again</button>
        </div>
        {#if broken.length}
          <section class="group">
            <h3>Problems</h3>
            {#each broken as c (c.id)}
              <div class="card alert" class:bad={c.state === "bad"}>
                <div class="row">
                  {@render dot(c.state)}
                  <span class="what"><b>{IN_SETTINGS[c.id]?.name}</b><small>{c.text}</small></span>
                  <a class="btn" href="#{IN_SETTINGS[c.id]?.page}" data-sveltekit-replacestate>Open {pageName(IN_SETTINGS[c.id]?.page ?? "")}</a>
                </div>
              </div>
            {/each}
          </section>
        {/if}
        {#if working.length}
          <section class="group">
            <h3>Working</h3>
            {@render checkRows(working)}
          </section>
        {/if}
        {#if idle.length}
          <section class="group">
            <h3>Not Set Up</h3>
            {@render checkRows(idle)}
          </section>
        {/if}
        <section class="group">
          <h3>Space</h3>
          <div class="card">
            <div class="row">
              <span class="what"><b>Converted episodes: {bytes(status?.spaceUsed ?? 0)}</b><small>Deletes converted copies of watched episodes. The original files are kept.</small></span>
              <button type="button" class="btn quiet" onclick={freeAll}>Free Up Space</button>
            </div>
          </div>
        </section>
      {:else if pane === "library"}
        <div class="head"><div><h2>Library and Downloads</h2></div></div>

        <section class="group" id="libraries">
          <div class="head-row">
            <h3>Libraries</h3>
            <button type="button" class="btn quiet" onclick={() => (editing = { at: null })}><Icon name="plus" /><span>Add Library…</span></button>
          </div>
          <p class="lede">Shows in these folders are added automatically. Downloads are saved here too.</p>
          {#if libraries.length}
            <div class="card">
              {#each libraries as l, i (i)}
                <div class="row top">
                  <span class="what">
                    <span><b>{l.name}</b> <span class="muted">{l.kind === "movies" ? "Movies" : "Series"}, {plural(l.shows, "show")}{#if l.adding}, checking for new shows{/if}</span></span>
                    {#each l.folders as folder, f (f)}
                      <span class="path"><span class="mono">{folder}</span>{#if l.folders.length > 1 && folder === l.downloads} <span class="muted">Download folder</span>{/if}</span>
                    {/each}
                  </span>
                  <button type="button" class="btn quiet small" disabled={l.adding} onclick={() => lookIn(i)}>Check for New Shows</button>
                  <button type="button" class="btn quiet small" onclick={() => (editing = { at: i })}>Edit…</button>
                  <button type="button" class="btn quiet small" onclick={() => saveLibraries(libraries.filter((_, j) => j !== i))}>Remove</button>
                </div>
              {/each}
            </div>
          {:else}
            <p class="muted">No libraries.</p>
          {/if}
        </section>
        {#if editing}
          <LibrarySheet library={editing.at === null ? null : libraries[editing.at]} onclose={() => (editing = null)} onsave={saveLibrary} />
        {/if}

        <section class="group" id="downloads">
          <h3>Downloads</h3>
          <div class="card">
            <div class="row tall">
              <span class="what"><b>Folder for new shows</b><small>Used when no library fits.</small></span>
              <span class="inline"><input class="input grow mono" value={str("downloads.folder") || downloadsFolder} readonly aria-label="Folder for new shows" /><button type="button" class="btn quiet" onclick={chooseDownloadsFolder}>Choose Folder…</button></span>
              {#if str("downloads.folder")}<span><button type="button" class="link-btn" onclick={() => setDownloadsFolder(null)}>Use Default Folder</button></span>{/if}
            </div>
            <label class="row">
              <span class="what"><b>Search site</b><small>Address of a tracker that runs the Nyaa software. Downloads are off when empty.</small></span>
              <input class="input mono ctl" value={str("nyaa.site")} placeholder="https://" aria-label="Search site" onchange={(e) => set("nyaa.site", e.currentTarget.value.trim())} />
            </label>
          </div>
          <div class="card">
            <label class="row">
              <span class="what"><b>Download limit</b><small>KB per second</small></span>
              <input class="input ctl" type="number" min="0" step="100" placeholder="No limit" value={Number(settings["downloads.downLimit"]) || ""} onchange={(e) => set("downloads.downLimit", speed(e.currentTarget.value))} />
            </label>
            <label class="row">
              <span class="what"><b>Upload limit</b><small>KB per second</small></span>
              <input class="input ctl" type="number" min="0" step="100" placeholder="No limit" value={Number(settings["downloads.upLimit"]) || ""} onchange={(e) => set("downloads.upLimit", speed(e.currentTarget.value))} />
            </label>
            {@render toggle("downloads.share", true, "Seed finished downloads", "")}
            {@render toggle("downloads.upnp", true, "Open a port on the router (UPnP)", "Can make downloads faster.")}
            <label class="row">
              <span class="what"><b>Network connection</b><small>With a VPN connection selected, downloads run only while it is connected.</small></span>
              <select class="input ctl" value={str("downloads.adapter")} onchange={(e) => set("downloads.adapter", e.currentTarget.value)}>
                <option value="">Any connection</option>
                {#if str("downloads.adapter") && !connections.some((c) => c.name === str("downloads.adapter"))}<option value={str("downloads.adapter")}>{str("downloads.adapter")} (not connected)</option>{/if}
                {#each connections as c (c.name)}<option value={c.name}>{c.name}{c.connected ? "" : " (not connected)"}</option>{/each}
              </select>
            </label>
            <label class="row">
              <span class="what"><b>Free space to keep</b></span>
              <select class="input ctl" value={String(settings["downloads.keepFree"] ?? 1)} onchange={(e) => set("downloads.keepFree", Number(e.currentTarget.value))}>
                <option value="0">Nothing</option>
                {#each [1, 5, 10, 20, 50] as gb}<option value={String(gb)}>{gb} GB</option>{/each}
              </select>
            </label>
          </div>
        </section>

        <section class="group" id="moved">
          <h3>Moved Files</h3>
          {#if restored && away.length}
            <p class="lede"><b>The library was restored.</b> The files of {plural(away.length, "show")} were not found. Select their new folder.</p>
          {/if}
          <p class="lede">For videos moved to another folder or drive. Progress, cards and subtitles are kept.</p>
          {#if away.length}
            <p class="muted">Not found: {away.map((a) => a.title).join(", ")}</p>
          {/if}
          <div class="card">
            <div class="row tall">
              <span class="what"><b>Previous folder</b></span>
              <span class="inline"><input class="input grow mono" list="moved-from" bind:value={movedFrom} oninput={() => (moved = null)} placeholder="D:\Anime" aria-label="Previous folder" /><button type="button" class="btn quiet" onclick={() => chooseMoved("from")}>Choose…</button></span>
            </div>
            <div class="row tall">
              <span class="what"><b>New folder</b></span>
              <span class="inline"><input class="input grow mono" bind:value={movedTo} oninput={() => (moved = null)} placeholder="E:\Anime" aria-label="New folder" /><button type="button" class="btn quiet" onclick={() => chooseMoved("to")}>Choose…</button></span>
            </div>
            {#if moved}
              <div class="row tall moved">
                <p><b>{movedFound} of {plural(movedTotal, "episode")} found</b>, in {plural(moved.length, "show")}</p>
                <ul class="moved-list">
                  {#each moved as m (m.showId)}
                    <li>
                      <span>{m.title}</span>
                      <span class="right">{m.found.length} of {m.found.length + m.missing.length}</span>
                      <span class="muted mono path">{m.to}</span>
                      {#if m.missing.length}<span class="muted">Not found: {m.missing.length === 1 ? "episode" : "episodes"} {m.missing.map((x) => x.number).join(", ")}</span>{/if}
                    </li>
                  {/each}
                </ul>
                <div class="actions">
                  <button type="button" class="btn" disabled={!movedShows} onclick={useMoved}>Update {plural(movedShows, "Show")}</button>
                  <button type="button" class="btn quiet" onclick={() => (moved = null)}>Cancel</button>
                </div>
              </div>
            {:else}
              <div class="row">
                <button type="button" class="btn quiet" disabled={!movedFrom.trim() || !movedTo.trim()} onclick={findMoved}>Find Files</button>
              </div>
            {/if}
          </div>
          <datalist id="moved-from">
            {#each oldFolders as folder (folder)}<option value={folder}></option>{/each}
          </datalist>
        </section>

        <section class="group" id="disk">
          <h3>Disk Space</h3>
          <div class="card">
            <div class="row">
              <span class="what"><b>Converted episodes: {bytes(status?.spaceUsed ?? 0)}</b><small>Deletes converted copies of watched episodes. The original files are kept.</small></span>
              <button type="button" class="btn quiet" onclick={freeAll}>Free Up Space</button>
            </div>
            <div class="row tall">
              <span class="what"><b>Folder for converted episodes</b></span>
              <span class="inline"><input class="input grow mono" value={status?.mediaDir ?? ""} readonly aria-label="Folder for converted episodes" /><button type="button" class="btn quiet" onclick={chooseCopiesFolder}>Choose Folder…</button></span>
              {#if str("media.folder")}<span><button type="button" class="link-btn" onclick={() => moveCopies(null)}>Use Default Folder</button></span>{/if}
            </div>
          </div>
        </section>
      {:else if pane === "subtitles"}
        <div class="head"><div><h2>Subtitles</h2></div></div>

        <section class="group" id="finding">
          <h3>Search and Display</h3>
          <div class="card">
            <div class="row">
              {#if jimaku}{#if jimaku.state === "wait"}<span class="spin"></span>{:else}{@render dot(jimaku.state)}{/if}{/if}
              <span class="what"><b>Jimaku</b><small>{jimaku?.text ?? "Source of Japanese subtitles."}</small></span>
              <a class="btn quiet" href="#api-keys" data-sveltekit-replacestate>{str("jimaku.key") ? "Change Key" : "Add Key"}</a>
            </div>
            {@render subtitleLook()}
            {@render translations()}
          </div>
        </section>

        <section class="group" id="machine">
          <h3>Generated Subtitles</h3>
          <p class="lede">For episodes without subtitles on Jimaku.</p>
          <div class="card">
            <div class="row">
              <span class="what"><b>Speech recognition</b><small>{str("openrouter.key") ? "A model on OpenRouter. The audio of each episode is sent to it." : "Kanaria, on this computer. With an OpenRouter key, an online model is used instead."}</small></span>
              <a class="btn quiet" href="#api-keys" data-sveltekit-replacestate>{str("openrouter.key") ? "Change Key" : "Add OpenRouter Key"}</a>
            </div>
            {#if str("openrouter.key")}
              <label class="row">
                <span class="what"><b>Model</b><small>Cost per 24-minute episode: MAI-Transcribe about $0.04, ElevenLabs $0.09, Whisper $0.01.</small></span>
                <select class="input ctl" value={str("openrouter.model", ROUTER_MODELS[0][0])} onchange={(e) => set("openrouter.model", e.currentTarget.value)}>
                  {#each ROUTER_MODELS as [id, label]}<option value={id}>{label}</option>{/each}
                </select>
              </label>
            {:else}
              <div class="row">
                {#if status?.tools.kanaria}
                  <span class="muted mono path">{status.tools.kanaria}</span>
                {:else}
                  <button type="button" class="btn quiet" onclick={getKanaria}>Download Kanaria (287 MB)</button>
                {/if}
              </div>
            {/if}
          </div>
        </section>
      {:else if pane === "playing"}
        <div class="head"><div><h2>Playback</h2></div></div>

        <section class="group" id="play">
          <h3>Episodes</h3>
          <div class="card">
            {@render episodes()}
            <label class="row">
              <span class="what"><b>Episodes to convert ahead</b></span>
              <select class="input ctl" value={String(settings["convert.ahead"] ?? 10)} onchange={(e) => set("convert.ahead", Number(e.currentTarget.value))}>
                {#each [3, 5, 10, 20, 50] as n}<option value={String(n)}>{n} episodes</option>{/each}
              </select>
            </label>
            {@render toggle("convert.rest", false, "Convert all episodes while idle", "Uses more disk space.")}
          </div>
        </section>

        <section class="group" id="phone">
          <h3>Phone</h3>
          <div class="card">
            <label class="row">
              <span class="what"><b>Share with Terebi on the phone</b><small>A phone signed in to the same Tailscale account connects automatically.</small></span>
              <input type="checkbox" role="switch" class="switch-box" checked={phone?.on ?? false} onchange={(e) => setPhone(e.currentTarget.checked)} />
            </label>
            {#if phone?.on}
              {#if !phone.listening}
                <div class="row"><span class="what"><small>Starting. Port 8775 must be free.</small></span></div>
              {/if}
              {#if phone.addresses.length}<div class="row"><span class="what"><b>Address</b></span><span class="mono">{phone.addresses.join(", ")}</span></div>{/if}
              <div class="row"><span class="what"><b>Code</b><small>For phones without Tailscale.</small></span><span class="mono">{phone.code}</span></div>
              {#each phone.phones as p (p.id)}
                <div class="row">
                  <span class="what"><b>{p.name}</b><small>Added {new Date(p.at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" })}</small></span>
                  <button type="button" class="btn quiet" aria-label={`Remove ${p.name}`} onclick={() => forgetPhone(p.id)}>Remove</button>
                </div>
              {/each}
            {/if}
          </div>
        </section>

        <section class="group" id="games">
          <h3>Games</h3>
          <div class="card">
            {@render toggle("games.wait", true, "Pause processing while a game is running", "")}
            <label class="row tall">
              <span class="what"><b>More games</b><small>Program names, separated by commas.</small></span>
              <input class="input mono" value={str("games.names")} placeholder="ffxiv_dx11.exe, eldenring.exe" onchange={(e) => set("games.names", e.currentTarget.value.trim())} />
            </label>
          </div>
        </section>

        <section class="group" id="ffmpeg">
          <h3>FFmpeg</h3>
          <div class="card">
            <div class="row top">
              {@render dot(status ? (status.tools.ffmpeg ? "ok" : "bad") : "")}
              <span class="what">
                {#if status?.tools.ffmpeg}
                  <b class="mono path">{status.tools.ffmpeg}</b>
                  <small>{status.tools.version}</small>
                {:else}
                  <b>FFmpeg was not found</b>
                  <small>FFprobe is needed in the same folder.</small>
                {/if}
              </span>
              <button type="button" class="btn quiet" onclick={chooseFfmpeg}>Choose Program…</button>
              <button type="button" class="btn quiet" onclick={lookAgain}>Search Again</button>
            </div>
            {#if status?.tools.ffmpeg}
              <div class="row">
                {@render dot(status.tools.canClip ? "ok" : "bad")}
                <span class="what"><small>{status.tools.canClip ? "Pictures and audio for cards are supported." : "Cards need FFmpeg with libsvtav1 and libopus."}</small></span>
                {#if str("tools.ffmpeg")}<button type="button" class="link-btn" onclick={async () => { await set("tools.ffmpeg", null); lookAgain(); }}>Reset</button>{/if}
              </div>
            {/if}
          </div>
        </section>
      {:else if pane === "cards"}
        <div class="head">
          <div>
            <h2>Cards and Anki</h2>
            <p class="lede">A picture and the audio of the line are added to new cards. Only empty fields are filled.</p>
          </div>
        </div>

        <section class="group" id="connection">
          <h3>Connection</h3>
          <div class="card">
            <label class="row">
              {@render dot(status ? (status.anki ? "ok" : "warn") : "")}
              <span class="what"><b>{status?.anki ? "Anki is connected" : "Anki is not running, or AnkiConnect is not installed"}</b><small>AnkiConnect address</small></span>
              <input class="input mono ctl" value={str("anki.url", "http://127.0.0.1:8765")} onchange={(e) => set("anki.url", e.currentTarget.value.trim())} />
            </label>
            <div class="row top">
              {@render dot(status?.mining?.beacon ? "ok" : status?.mining?.listening ? "warn" : status?.mining?.listenError ? "bad" : "off")}
              <span class="what">
                {#if status?.mining?.beacon}
                  <b>Anki Beacon is connected</b>
                {:else if status?.mining?.listening}
                  <b>Anki Beacon is not connected</b>
                  <small>Optional. To connect it, add this address in Anki under Tools > Add-ons > Anki Beacon > Config.</small>
                  <span class="inline beacon"><input class="input mono grow" value={status.beaconAddress} readonly aria-label="Anki Beacon address" onfocus={(e) => e.currentTarget.select()} /><button type="button" class="btn" onclick={copyBeacon}>Copy Address</button></span>
                {:else}
                  <b>{status?.mining?.listenError ?? "Anki Beacon is not available"}</b>
                {/if}
              </span>
            </div>
          </div>
        </section>

        <section class="group" id="cards-where">
          <h3>Deck and Note Type</h3>
          <div class="card">
            <label class="row">
              <span class="what"><b>Deck</b><small>{check("deck")?.state === "warn" ? check("deck")?.text : "Use {show} in the name for one deck per show."}</small></span>
              <input class="input ctl" list="anki-decks" value={str("anki.deck", "例文マイニング")} onchange={(e) => set("anki.deck", e.currentTarget.value.trim())} />
            </label>
            <label class="row">
              <span class="what"><b>Note type</b><small class:good={check("fields")?.state === "ok"} class:wrong={check("fields")?.state === "bad"}>{check("fields")?.text ?? ""}</small></span>
              {#if ankiHas?.noteTypes.length}
                <select class="input ctl" value={noteType} onchange={(e) => set("anki.noteType", e.currentTarget.value)}>
                  {#if !ankiHas.noteTypes.includes(noteType)}<option value={noteType}>{noteType}</option>{/if}
                  {#each ankiHas.noteTypes as t (t)}<option value={t}>{t}</option>{/each}
                </select>
              {:else}
                <input class="input ctl" value={noteType} onchange={(e) => set("anki.noteType", e.currentTarget.value.trim())} />
              {/if}
            </label>
          </div>
          <datalist id="anki-decks">{#each ankiHas?.decks ?? [] as d (d)}<option value={d}></option>{/each}</datalist>
        </section>

        <section class="group" id="cards-fields">
          <h3>Fields</h3>
          <div class="card">
            {@render cardField("anki.field.sentence", status?.fields.sentence ?? "Sentence", "Sentence", "")}
            {@render cardField("anki.field.picture", status?.fields.picture ?? "Picture", "Picture", "")}
            {@render cardField("anki.field.audio", status?.fields.audio ?? "SentenceAudio", "Audio", "")}
            {@render cardField("anki.field.info", status?.fields.info ?? "MiscInfo", "Source", "Show, episode and time.")}
            <div class="row">
              <span class="what"><b id="clip-label">Margin around the line</b></span>
              <div class="seg" role="group" aria-labelledby="clip-label">
                {#each [["250", "250 milliseconds"], ["500", "500 milliseconds"], ["prev", "From previous line"]] as [v, label]}
                  <button type="button" aria-pressed={str("clip.padding", "250") === v} onclick={() => set("clip.padding", v)}>{label}</button>
                {/each}
              </div>
            </div>
          </div>
        </section>

        <section class="group" id="known">
          <h3>Known Words</h3>
          <p class="lede">Words with a card in Anki that matches these conditions. The cards are not changed.</p>
          {#if sources}
            <div class="card">
              <label class="row">
                <span class="what"><b>Deck</b></span>
                <select class="input ctl" value={str("known.deck")} onchange={(e) => setKnown("known.deck", e.currentTarget.value)}>
                  <option value="">All decks</option>
                  {#each sources.decks as deck (deck)}<option value={deck}>{deck}</option>{/each}
                </select>
              </label>
              <label class="row">
                <span class="what"><b>Word field</b><small>The field that contains the word.</small></span>
                <input class="input ctl" value={str("known.field") || sources.field} onchange={(e) => setKnown("known.field", e.currentTarget.value.trim())} />
              </label>
              <div class="row top">
                <span class="what"><b id="known-types">Note types</b></span>
                <div class="ctl types" role="group" aria-labelledby="known-types">
                  {#each sources.noteTypes as type (type)}
                    <label class="check" title={tickedTypes.length === 1 && tickedTypes[0] === type ? "At least one note type is needed" : undefined}><input type="checkbox" checked={tickedTypes.includes(type)} disabled={tickedTypes.length === 1 && tickedTypes[0] === type} onchange={() => toggleKnownType(type)} /><span>{type}</span></label>
                  {/each}
                </div>
              </div>
              <div class="row">
                <span class="what"><b id="known-when">Card state</b><small>Studied: reviewed at least once. Mature: interval of 21 days or more.</small></span>
                <div class="seg" role="group" aria-labelledby="known-when">
                  {#each [["studied", "Studied"], ["mature", "Mature"]] as [value, label] (value)}
                    <button type="button" aria-pressed={str("known.when", "studied") === value} onclick={() => setKnown("known.when", value)}>{label}</button>
                  {/each}
                </div>
              </div>
              <p class="row note">{sources.studied.toLocaleString("en-GB")} {sources.studied === 1 ? "note" : "notes"} studied, {sources.mature.toLocaleString("en-GB")} of them mature. {#if sources.suspended}{sources.suspended.toLocaleString("en-GB")} suspended, not counted.{/if}</p>
            </div>
          {:else}
            <p class="muted">Open Anki to change these settings.</p>
          {/if}
        </section>
      {:else if pane === "lookups"}
        <div class="head"><div><h2>Dictionaries and Names</h2></div></div>

        <DictionarySettings />

        <section class="group" id="hachidori">
          <h3>Hachidori</h3>
          <p class="lede">{hdText}</p>
          <div class="card">
            {@render toggle("hachidori.link", false, "Link to Hachidori in the browser", "Uses its dictionaries, settings and card format.", restartHachidori)}
            {@render toggle("hachidori.relay", true, "Run the relay while Anki is closed", relayText)}
            <div class="row tall">
              <span class="what"><b>Dictionaries folder</b>{#if dictText}<small>{dictText}</small>{/if}{#if ankiText}<small>{ankiText}</small>{/if}</span>
              <span class="inline"><input class="input grow mono" value={own?.folder ?? ""} placeholder="C:\Users\you\Documents\dictionaries" aria-label="Dictionaries folder" onchange={async (e) => { await set("hachidori.dictionaries", e.currentTarget.value.trim()); own = await call<OwnHachidori>("ownHachidori").catch(() => own); }} /><button type="button" class="btn quiet" onclick={chooseDictionaries}>Choose Folder…</button></span>
            </div>
            <div class="row">
              <button type="button" class="btn quiet" onclick={() => openHachidoriSettings().catch((e) => toast({ key: "hd", state: "failed", title: "Hachidori", text: errorText(e) }))} disabled={!hd?.prepared}>Open Hachidori Settings</button>
              <button type="button" class="btn quiet" onclick={restartHachidori} disabled={!hd?.prepared}>Restart Hachidori</button>
              {#if hd?.version}<span class="muted">Hachidori {hd.version}</span>{/if}
            </div>
          </div>
        </section>

        <section class="group" id="names">
          <h3>Character Names</h3>
          <p class="lede">{namesText}</p>
          <div class="card">
            {@render toggle("names.enabled", true, "Create a character dictionary", "Characters of the six most recently watched shows, from AniList.", async () => { names = await call<NamesStatus>("namesStatus").catch(() => names); })}
            {@render toggle("names.spoilers", false, "Include spoilers", "")}
            {@render nameColours()}
            <div class="row">
              <button type="button" class="btn quiet" onclick={remakeNames} disabled={!names?.enabled}>Rebuild Dictionary</button>
            </div>
          </div>
        </section>
      {:else if pane === "explain"}
        <div class="head">
          <div>
            <h2>Explanations and Recaps</h2>
            <p class="lede">
              {#if claude?.openrouter}
                Provided by gpt-oss on OpenRouter. The subtitles concerned are sent to it.
              {:else if claude?.available}
                Provided by Claude Code on this computer ({claude.version}).
              {:else if claude}
                Claude Code was not found: {claude.detail} Install it and sign in, or add an <a href="#api-keys" data-sveltekit-replacestate>OpenRouter API key</a>.
              {:else}
                Checking…
              {/if}
            </p>
          </div>
        </div>

        <section class="group" id="answers">
          <h3>Answers</h3>
          <div class="card">
            <label class="row">
              <span class="what"><b>Model</b></span>
              <select class="input ctl" value={str("claude.model", "")} onchange={(e) => set("claude.model", e.currentTarget.value)} disabled={claude?.openrouter}>
                <option value="">Haiku 5.5 (fastest)</option>
                <option value="claude-sonnet-5-5">Sonnet 5.5</option>
                <option value="claude-opus-5-5">Opus 5.5</option>
                <option value="default">Default of Claude Code</option>
              </select>
            </label>
            <label class="row">
              <span class="what"><b>Answer language</b></span>
              <select class="input ctl" value={str("claude.language", "en")} onchange={(e) => set("claude.language", e.currentTarget.value)}>
                <option value="en">English</option>
                <option value="ja">Simple Japanese</option>
              </select>
            </label>
          </div>
        </section>

        <section class="group" id="recap">
          <h3>Recaps</h3>
          <div class="card">
            {@render recap()}
          </div>
        </section>
      {:else if pane === "keys"}
        <div class="head"><div><h2>Keys and Accounts</h2></div></div>

        <section class="group" id="api-keys">
          <h3>Keys</h3>
          <div class="card">
            <label class="row tall">
              <span class="what"><b>Jimaku API key</b><small class:good={jimaku?.state === "ok"} class:wrong={jimaku?.state === "bad" && !!str("jimaku.key")}>{saved["jimaku.key"] ? "Saved" : str("jimaku.key") && jimaku ? jimaku.text : "Needed to find subtitles. Free with a Jimaku account."}</small></span>
              <span class="inline">
                <input class="input mono grow" type={showKey ? "text" : "password"} bind:value={key} onchange={() => set("jimaku.key", key.trim())} />
                <button type="button" class="btn quiet" onclick={() => (showKey = !showKey)}>{showKey ? "Hide" : "Show"}</button>
                <button type="button" class="btn quiet" onclick={() => openLink("https://jimaku.cc/account")}>Get Key</button>
              </span>
            </label>
            <label class="row tall">
              <span class="what"><b>OpenRouter API key</b><small>Optional. Used to generate missing subtitles, and for explanations when Claude Code is not available. Audio and subtitles are sent to OpenRouter.</small></span>
              <span class="inline">
                <input class="input mono grow" type={showRouterKey ? "text" : "password"} value={str("openrouter.key")} onchange={(e) => set("openrouter.key", e.currentTarget.value.trim())} />
                <button type="button" class="btn quiet" onclick={() => (showRouterKey = !showRouterKey)}>{showRouterKey ? "Hide" : "Show"}</button>
                <button type="button" class="btn quiet" onclick={() => openLink("https://openrouter.ai/settings/keys")}>Get Key</button>
              </span>
            </label>
          </div>
        </section>

        <section class="group" id="accounts">
          <h3>Accounts</h3>
          <div class="card">
            {#if str("anilist.user")}
              <div class="row">
                {@render dot(str("anilist.error") ? "warn" : "ok")}
                <span class="what"><b>AniList: {str("anilist.user")}</b><small class:wrong={!!str("anilist.error")}>{str("anilist.error") ? `The list was not updated: ${str("anilist.error")}. The next attempt is in 10 minutes.` : "Watched episodes are added to the list."}</small></span>
                <button type="button" class="btn quiet" onclick={anilistSignOut}>Sign Out</button>
              </div>
            {:else}
              <label class="row tall">
                <span class="what"><b>AniList access token</b><small>Adds watched episodes to the AniList list.</small></span>
                <span class="inline">
                  <input class="input mono grow" type="password" bind:value={anilistToken} />
                  <button type="button" class="btn quiet" onclick={() => openLink(`https://anilist.co/api/v2/oauth/authorize?client_id=${ANILIST_CLIENT_ID}&response_type=token`)}>Get Token</button>
                  <button type="button" class="btn" onclick={anilistSignIn} disabled={!anilistToken.trim()}>Sign In</button>
                </span>
              </label>
            {/if}
            <div class="row">
              {#if check("claude")?.state === "wait"}<span class="spin"></span>{:else}{@render dot(check("claude")?.state ?? "")}{/if}
              <span class="what"><b>Claude Code</b><small>{check("claude")?.text ?? "Checking…"}</small></span>
              <a class="btn quiet" href="#explain" data-sveltekit-replacestate>Open Settings</a>
            </div>
          </div>
        </section>
      {:else}
        <div class="head"><div><h2>Backup and Data</h2></div></div>

        <section class="group" id="backup">
          <h3>Backup</h3>
          <p class="lede">Contains the library, progress, settings and subtitles, but no videos.</p>
          <p class="lede">The backup also contains the API keys and the AniList token. Keep it in a safe place.</p>
          <div class="card">
            {#if restoring}
              <div class="row tall moved">
                <p><b>Backup of {madeOn.format(restoring.madeAt)}</b>, {plural(restoring.shows, "show")} and {plural(restoring.episodes, "episode")}</p>
                <span class="muted mono path">{restoring.path}</span>
                {#if restoreStep === "restart"}
                  <p>{inTauri ? "Restart Terebi to finish." : "Restart the dev server to finish."}</p>
                {:else}
                  <p>The current library{restoring.showsHere ? ` (${plural(restoring.showsHere, "show")})` : ""} is replaced, and Terebi restarts. Video files are not changed.</p>
                  <div class="actions">
                    <button type="button" class="btn" disabled={restoreStep === "unpacking"} onclick={restore}>{restoreStep === "unpacking" ? "Restoring…" : "Restore and Restart"}</button>
                    <button type="button" class="btn quiet" disabled={restoreStep === "unpacking"} onclick={() => (restoring = null)}>Cancel</button>
                  </div>
                {/if}
              </div>
            {:else}
              <div class="row">
                <button type="button" class="btn quiet" disabled={backingUp} onclick={backUp}>{backingUp ? "Creating Backup…" : "Create Backup…"}</button>
                <button type="button" class="btn quiet" onclick={chooseBackup}>Restore…</button>
              </div>
            {/if}
          </div>
        </section>

        <section class="group" id="tidepool">
          <h3>Tidepool</h3>
          <div class="card">
            <div class="row tall">
              <span class="what"><b>Viewing log</b><small>Viewing times and played lines, for the Tidepool log.</small></span>
              <span class="muted mono path">{status?.logPath}</span>
            </div>
          </div>
        </section>

        <MichiSettings />

        <section class="group" id="data">
          <h3>Data Folders</h3>
          <div class="card">
            <div class="row tall">
              <span class="what"><b>Library and subtitles</b></span>
              <span class="muted mono path">{status?.dataDir}</span>
            </div>
            <div class="row tall">
              <span class="what"><b>Converted episodes</b></span>
              <span class="muted mono path">{status?.mediaDir}</span>
            </div>
          </div>
        </section>
      {/if}
    </main>
  </div>
</div>
{/if}

<style>
  .set { position: absolute; inset: 0; overflow: auto; padding: 14px var(--side) 60px; }
  .phone { display: grid; grid-template-columns: minmax(0, 1fr); gap: 20px; align-content: start; }
  .phone :global(.top) { margin-bottom: 0; }
  .cols { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 24px 40px; max-width: 1180px; margin: 0 auto; }
  /* The list of pages stays put while a page scrolls beside it. */
  .side { flex: 1 1 220px; max-width: 260px; display: grid; gap: 14px; justify-items: start; position: sticky; top: 0; }
  .find { display: flex; align-items: center; gap: 9px; width: 100%; height: 48px; box-sizing: border-box; padding: 0 16px; border-radius: 24px; background: var(--surface); color: var(--ink-3); }
  .find:focus-within { outline: 2px solid var(--accent); }
  .find :global(svg) { width: 16px; height: 16px; flex: none; }
  .find input { flex: 1; min-width: 0; border: 0; outline: 0; background: transparent; font: 14px/1 var(--font-ui); color: var(--ink); }
  .pages { display: grid; gap: 2px; width: 100%; }
  .pages a { display: flex; align-items: center; gap: 10px; min-height: 38px; padding: 5px 12px; box-sizing: border-box; border-radius: 10px; font: 500 15px/1.25 var(--font-ui); color: var(--ink-2); text-decoration: none; }
  .pages a:hover { background: var(--surface); color: var(--ink); }
  .pages a[aria-current="page"] { background: var(--tint-bg); color: var(--tint-ink); font-weight: 600; }
  .pages small { display: block; font-size: 12px; font-weight: 400; color: var(--ink-3); }
  main { flex: 999 1 560px; min-width: 0; display: grid; gap: 28px; align-content: start; padding-top: 8px; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .head > div { flex: 1 1 320px; display: grid; gap: 6px; }
  a.btn { text-decoration: none; }
  h2 { font: 700 22px/1.2 var(--font-ui); }
  .group { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; scroll-margin-top: 14px; }
  h3 { font: 700 17px/1.3 var(--font-ui); }
  .head-row { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  .lede { color: var(--ink-2); font-size: 14px; max-width: 70ch; }
  .card { border: 1px solid transparent; border-radius: var(--card); background: var(--surface); }
  .card.alert { border-color: var(--warn-dot); }
  .card.alert.bad { border-color: var(--bad-dot); }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding: 13px 18px; margin: 0; }
  .row + .row { border-top: 1px solid var(--rule); }
  .row.top { align-items: flex-start; }
  .row.top > .dot { margin-top: 6px; }
  /* A row whose control is too wide to sit beside its name: a path, a key. */
  .row.tall { display: grid; gap: 9px; }
  a.row { color: inherit; text-decoration: none; }
  a.row:hover { background: var(--sunk); }
  a.row:first-child { border-radius: 13px 13px 0 0; }
  a.row:last-child { border-radius: 0 0 13px 13px; }
  a.row:only-child { border-radius: 13px; }
  .what { flex: 1 1 300px; display: grid; gap: 2px; min-width: 0; }
  .what b, .name { font-weight: 600; }
  .what small, .note { font-size: 13px; color: var(--ink-2); }
  .what small.good { color: var(--ok); }
  .what small.wrong { color: var(--bad); }
  .name { flex: 0 0 210px; }
  .detail { flex: 1 1 260px; min-width: 0; font-size: 13px; color: var(--ink-2); }
  .go { display: grid; color: var(--ink-3); transform: scaleX(-1); }
  .go :global(svg) { width: 16px; height: 16px; }
  .ctl { flex: 0 1 300px; min-width: 0; box-sizing: border-box; }
  /* On the phone, a list of choices stays at the end of its row, as in Mimizuku. */
  @media (max-width: 599px) { .row:has(> select.ctl) { flex-wrap: nowrap; } .row:has(> select.ctl) > .what { flex: 1 1 0; } .row > select.input.ctl { flex: 0 1 52%; } }
  label.row:has(> input[type="checkbox"]) { cursor: pointer; flex-wrap: nowrap; }
  .types { display: grid; gap: 8px; }
  .inline { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .inline .grow { min-width: 180px; }
  .beacon { margin-top: 8px; max-width: 520px; }
  .actions { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .muted { color: var(--ink-3); font-size: 13px; }
  .path { overflow-wrap: anywhere; }
  .dot { width: 8px; height: 8px; box-sizing: border-box; border-radius: 50%; background: var(--rule-2); flex: none; }
  .dot.ok { background: var(--ok-dot); }
  .dot.warn { background: var(--warn-dot); }
  .dot.bad { background: var(--bad-dot); }
  .dot.off { background: none; border: 1px solid var(--ink-3); }
  .moved { font-size: 13px; }
  .moved-list { display: grid; margin: 0; padding: 0; border-top: 1px solid var(--rule); }
  .moved-list li { list-style: none; display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 2px 12px; padding: 8px 2px; border-bottom: 1px solid var(--rule); }
  .moved-list .right { justify-self: end; font-variant-numeric: tabular-nums; }
  .moved-list .muted { grid-column: 1 / -1; }
  /* Fields and quiet buttons stand out from the card they are on. */
  .card :global(.input), .card :global(.btn.quiet), .card .seg { background-color: var(--sunk); }
  @media (max-width: 760px) {
    .side { position: static; max-width: none; }
    main { padding-top: 0; }
  }
</style>
