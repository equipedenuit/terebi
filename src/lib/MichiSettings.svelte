<script lang="ts">
  // Settings → Michi, on the PC and on the phone: where what you watched is
  // sent, whether it is, and how that's going.
  import { onMount } from "svelte";
  import { call, errorText } from "./api";
  import { michiStatus, type MichiState } from "./michi";
  import { onPhone } from "./phone";

  let michi = $state<MichiState | null>(null);
  let address = $state("");
  /** What's wrong with what was typed, under its field, or with the switch or a button. */
  let wrong = $state<{ at: "address" | "on" | "test"; text: string } | null>(null);
  let testing = $state(false);
  /** What Test connection found, until something is changed. */
  let works = $state("");
  /** The change being saved: a button pressed straight after typing waits for it. */
  let saving: Promise<boolean> = Promise.resolve(true);

  const ready = $derived(!!michi?.address);
  const status = $derived(michi && michiStatus(michi));

  onMount(() => {
    call<MichiState>("michi")
      .then((m) => ((michi = m), (address = m.address)))
      .catch((e) => (wrong = { at: "on", text: errorText(e) }));
    const timer = setInterval(async () => (michi = await call<MichiState>("michi").catch(() => michi)), 2000);
    return () => clearInterval(timer);
  });

  function save(at: "address" | "on", change: { address?: string; on?: boolean }) {
    works = "";
    wrong = null;
    saving = call<MichiState>("setMichi", change).then(
      (m) => {
        michi = m;
        if (at === "address") address = m.address;
        return true;
      },
      (e) => {
        wrong = { at, text: errorText(e) };
        return false;
      },
    );
    return saving;
  }

  async function test() {
    if (!(await saving)) return;
    works = "";
    wrong = null;
    testing = true;
    try {
      works = (await call<{ text: string }>("testMichi")).text;
    } catch (e) {
      wrong = { at: "test", text: errorText(e) };
    }
    testing = false;
  }

  async function sendNow() {
    if (!(await saving)) return;
    works = "";
    wrong = null;
    try {
      michi = await call<MichiState>("sendToMichi");
    } catch (e) {
      wrong = { at: "test", text: errorText(e) };
    }
  }
</script>

{#snippet problem(at: string)}
  {#if wrong?.at === at}<small class="wrong" id="michi-{at}-wrong" role="alert">{wrong.text}</small>{/if}
{/snippet}

<section class="group" id="michi">
  <h3>Michi</h3>
  <p class="lede">Sends viewing times and card numbers from this {onPhone ? "phone" : "PC"} to a Michi server. The text of the lines is not sent.</p>
  <div class="card">
    <label class="row tall">
      <span class="what"><b>Address</b></span>
      <input class="input mono" type="url" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://michi.example.com" bind:value={address} aria-invalid={wrong?.at === "address"} aria-describedby={wrong?.at === "address" ? "michi-address-wrong" : undefined} onchange={() => save("address", { address })} />
      {@render problem("address")}
    </label>
    <label class="row switch" class:off={!ready}>
      <span class="what"><b>Send viewing data</b>{#if !ready}<small>Enter the address first.</small>{/if}{@render problem("on")}</span>
      <input type="checkbox" checked={michi?.on ?? false} disabled={!ready} onchange={async (e) => { const box = e.currentTarget; if (!(await save("on", { on: box.checked }))) box.checked = michi?.on ?? false; }} />
    </label>
    <div class="row">
      <span class="inline">
        <button type="button" class="btn quiet" disabled={!ready || testing} onclick={test}>{testing ? "Testing…" : "Test Connection"}</button>
        <button type="button" class="btn quiet" disabled={!michi?.on || michi.sending} onclick={sendNow}>Send Now</button>
      </span>
      <span class="what" role="status">{#if works}<small class="good">{works}</small>{/if}</span>
      {@render problem("test")}
    </div>
    {#if status}
      <div class="row status" role="status">
        {#if status.state === "wait"}<span class="spin"></span>{:else}<i class="dot {status.state}"></i>{/if}
        <span class="what">{status.text}</span>
      </div>
    {/if}
  </div>
</section>

<style>
  .group { display: grid; gap: 10px; scroll-margin-top: 14px; }
  h3 { font: 700 15px/1.3 var(--font-ui); }
  .lede { color: var(--ink-2); font-size: 14px; max-width: 70ch; }
  .card { border-radius: var(--card); background: var(--surface); }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding: 13px 18px; min-height: 44px; }
  .row + .row { border-top: 1px solid var(--rule); }
  .row.tall { display: grid; gap: 9px; }
  .switch { cursor: pointer; flex-wrap: nowrap; }
  .switch.off { cursor: default; }
  .switch input { width: 18px; height: 18px; margin: 0; accent-color: var(--accent); flex: none; }
  .status { flex-wrap: nowrap; align-items: baseline; }
  .what { flex: 1 1 240px; display: grid; gap: 2px; min-width: 0; overflow-wrap: anywhere; }
  .what:empty { display: none; }
  .what b { font-weight: 600; }
  small { font-size: 13px; color: var(--ink-2); }
  small.good { color: var(--ok); }
  small.wrong { color: var(--bad); }
  .inline { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .input, .btn { min-height: 44px; }
  .card .input, .card .btn { background: var(--sunk); }
  .input::placeholder { color: var(--ink-2); opacity: 1; }
  .input:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .input[aria-invalid="true"] { border-color: var(--bad); }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; }
  .dot.ok { background: var(--ok-dot); }
  .dot.warn { background: var(--warn-dot); }
  .dot.bad { background: var(--bad-dot); }
  .dot.off { border: 1px solid var(--ink-2); }
</style>
