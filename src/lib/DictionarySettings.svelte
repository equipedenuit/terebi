<script lang="ts">
  // Settings → Dictionaries, on the PC and on the phone: the dictionaries of
  // Terebi's own lookups, in the order the popup shows them, as in Mimizuku.
  // The files are on the PC: from the phone, a new one goes there, and every
  // change comes back with the next sync (dictionaries.rs, phone.rs).
  import { onMount } from "svelte";
  import { call, errorText, type Dictionaries } from "./api";
  import { bytes } from "./format";
  import Icon from "./Icon.svelte";
  import { app } from "./state.svelte";
  import { onPhone } from "./phone";

  type Row = Dictionaries["list"][number];
  /** How much of a file is sent at a time. */
  const PART = 1024 * 1024;

  let all = $state<Dictionaries | null>(null);
  let wrong = $state("");
  /** The Terebi on the PC is from before this list: it doesn't know the question. */
  let old = $state(false);
  /** What is being sent: its name, and how much of it went (0 to 1). */
  let sending = $state<{ name: string; part: number } | null>(null);
  /** Set while a change is being saved, so that an older answer doesn't undo it on the page. */
  let changing = 0;
  let input = $state<HTMLInputElement | null>(null);

  /** From the phone, the PC must answer for anything to change. */
  const away = $derived(onPhone && (old || !app.phone?.reachable));

  async function look() {
    const at = changing;
    const now = await call<Dictionaries>("dictionaries").catch((e) => {
      old = onPhone && errorText(e).includes('"dictionaries"');
      return null;
    });
    if (now) old = false;
    if (now && at === changing) all = now;
  }

  onMount(() => {
    look();
    const timer = setInterval(look, 2000);
    return () => clearInterval(timer);
  });

  const title = (d: Row) => d.name.replace(/\.zip$/i, "");

  function detail(d: Row): string {
    switch (d.state) {
      case "installed":
        return bytes(d.size);
      case "installing":
        return "Installing";
      case "failed":
        return "Could not be installed. Remove it and import it again.";
      case "pc":
        return "Only on the PC";
      default:
        return onPhone ? "Waiting for the next sync" : "Waiting to be installed";
    }
  }

  async function change(cmd: string, args: Record<string, unknown>) {
    const at = ++changing;
    wrong = "";
    try {
      const now = await call<Dictionaries>(cmd, args);
      if (at === changing) all = now;
    } catch (e) {
      wrong = errorText(e);
      changing++;
      await look();
    }
  }

  function move(i: number, by: number) {
    if (!all || !all.list[i + by]) return;
    const list = [...all.list];
    [list[i], list[i + by]] = [list[i + by], list[i]];
    all = { ...all, list };
    change("orderDictionaries", { names: list.map((d) => d.name) });
  }

  function remove(d: Row) {
    if (!confirm(`Remove ${title(d)}?\n\nIts file is deleted from the PC${onPhone ? ", and the dictionary from this phone" : " and the phone"}. It can be imported again from another copy of the file.`)) return;
    change("removeDictionary", { name: d.name });
  }

  /** A part of a file as base64. */
  function part(file: File, from: number): Promise<string> {
    return new Promise((done, failed) => {
      const reader = new FileReader();
      reader.onload = () => done((reader.result as string).replace(/^[^,]*,?/, ""));
      reader.onerror = () => failed(new Error("The file cannot be read."));
      reader.readAsDataURL(file.slice(from, from + PART));
    });
  }

  async function send(file: File) {
    sending = { name: file.name, part: 0 };
    for (let offset = 0; offset < Math.max(file.size, 1); offset += PART) {
      const data = await part(file, offset);
      for (let tries = 1; ; tries++) {
        try {
          await call("addDictionary", { name: file.name, offset, size: file.size, data });
          break;
        } catch (e) {
          // The phone may change networks on the way: the same part goes again.
          if (!onPhone || tries === 3 || app.phone?.reachable) throw e;
          await new Promise((r) => setTimeout(r, 2000 * tries));
        }
      }
      sending = { name: file.name, part: Math.min(1, (offset + PART) / file.size) };
    }
  }

  async function chosen() {
    const files = [...(input?.files ?? [])];
    wrong = "";
    for (const file of files) {
      try {
        await send(file);
      } catch (e) {
        wrong = `${file.name}: ${errorText(e)}`;
        break;
      }
    }
    sending = null;
    if (input) input.value = "";
    await look();
  }
</script>

{#if all?.own || (onPhone && app.phone?.pc)}
  <section class="group" id="dictionaries">
    <h3>Dictionaries</h3>
    {#if all?.list.length}
      <div class="card">
        {#each all.list as d, i (d.name)}
          <div class="row">
            <span class="what"><b>{title(d)}</b><small class:wrong={d.state === "failed"}>{detail(d)}</small></span>
            <span class="tools">
              <button type="button" class="round" aria-label="Move {title(d)} up" title="Move Up" disabled={away || i === 0} onclick={() => move(i, -1)}><Icon name="up" /></button>
              <button type="button" class="round" aria-label="Move {title(d)} down" title="Move Down" disabled={away || i === all.list.length - 1} onclick={() => move(i, 1)}><Icon name="down" /></button>
              <button type="button" class="round" aria-label="Remove {title(d)}" title="Remove Dictionary" disabled={away || !d.file} onclick={() => remove(d)}><Icon name="trash" /></button>
            </span>
          </div>
        {/each}
      </div>
    {/if}
    <p class="hint">
      {#if old}
        This needs a newer Terebi on the PC. Update it there first.
      {:else if away}
        The PC is not reachable. Dictionaries can be changed once it is connected.
      {:else}
        {all && !all.list.length ? "No dictionaries." : "Shown in this order."} Yomitan format (.zip).{onPhone ? " Changes also apply to the PC." : ""}
      {/if}
    </p>
    <div>
      <button type="button" class="btn quiet" disabled={away || !!sending} onclick={() => input?.click()}>Import Dictionary…</button>
      <input bind:this={input} type="file" accept=".zip,application/zip" multiple hidden onchange={chosen} />
    </div>
    {#if sending}
      <div class="sending" role="status">
        <p class="hint">{onPhone ? "Sending to the PC" : "Importing"}: {sending.name}</p>
        <span class="bar"><i style="width: {sending.part * 100}%"></i></span>
      </div>
    {/if}
    {#if wrong}<p class="hint wrong" role="alert">{wrong}</p>{/if}
  </section>
{/if}

<style>
  .group { display: grid; gap: 10px; scroll-margin-top: 14px; }
  h3 { font: 700 17px/1.3 var(--font-ui); }
  .card { border-radius: var(--card); background: var(--surface); }
  .row { display: flex; align-items: center; gap: 12px; padding: 11px 12px 11px 18px; }
  .row + .row { border-top: 1px solid var(--rule); }
  .what { flex: 1; min-width: 0; display: grid; gap: 2px; }
  .what b { font-weight: 600; overflow-wrap: anywhere; }
  .what small { font-size: 13px; color: var(--ink-2); }
  .tools { display: flex; gap: 6px; flex: none; }
  .tools .round { width: 36px; height: 36px; background: var(--sunk); }
  .tools .round:disabled { opacity: .42; cursor: default; }
  .tools :global(svg) { width: 18px; height: 18px; }
  .hint { font-size: 13px; color: var(--ink-2); overflow-wrap: anywhere; }
  .sending { display: grid; gap: 7px; }
  .what small.wrong, .hint.wrong { color: var(--bad); }
</style>
