<script lang="ts">
  import { app, connectPhone } from "./state.svelte";

  /** On the phone, while it has no PC: what stops it from finding one, and its address to type. */
  let address = $state("");
  let trying = $state(false);

  async function connect(e?: Event) {
    e?.preventDefault();
    trying = true;
    await connectPhone(address.trim() || null);
    trying = false;
  }
</script>

<section class="connect">
  {#if trying || !app.phoneError}
    <p class="wait"><span class="spin"></span>Connecting to the PC…</p>
  {:else}
    <h2>No Connection to the PC</h2>
    <p>{app.phoneError}</p>
    <form onsubmit={connect}>
      <input class="input grow" bind:value={address} inputmode="url" autocapitalize="off" autocomplete="off" spellcheck="false" placeholder="Tailscale name or address (optional)" aria-label="Tailscale name or address of the PC" />
      <button type="submit" class="btn">Connect</button>
    </form>
  {/if}
</section>

<style>
  .connect { display: grid; gap: 14px; max-width: 520px; padding: 22px 18px; border-radius: 16px; background: var(--surface); }
  h2 { font: 700 19px/1.25 var(--font-ui); }
  p { color: var(--ink-2); overflow-wrap: anywhere; }
  .wait { display: flex; align-items: center; gap: 10px; }
  form { display: flex; flex-wrap: wrap; gap: 10px; }
  form .input { flex: 1 1 220px; background-color: var(--sunk); }
</style>
