// What every page shares: the background work in the title bar, what's typed
// in its search, and whether the player (dark chrome) is up, full screen or
// the small player.
import { call, keepRunning, type Activity } from "./api";
import { onPhone, phonePlays, type PhoneState } from "./phone";

export const app = $state<{ activity: Activity | null; phone: PhoneState | null; phoneError: string; search: string; dark: boolean; fullscreen: boolean; compact: boolean }>({
  activity: null,
  phone: null,
  phoneError: "",
  search: "",
  dark: false,
  fullscreen: false,
  compact: false,
});

let timer: ReturnType<typeof setTimeout> | null = null;

export async function refreshActivity(): Promise<void> {
  try {
    app.activity = await call<Activity>("activity");
  } catch {
    app.activity = null;
  }
}

/** Keeps the title bar's activity current: often while work runs, rarely when idle. */
export function watchActivity(): () => void {
  let stopped = false;
  const loop = async () => {
    if (stopped) return;
    await refreshActivity();
    const busy = (app.activity?.tasks.length ?? 0) > 0 || !!app.activity?.downloading;
    timer = setTimeout(loop, busy ? 1200 : 4000);
  };
  loop();
  return () => {
    stopped = true;
    if (timer) clearTimeout(timer);
  };
}

/** On the phone: connects to the PC, or says in `app.phoneError` why not. */
export async function connectPhone(address: string | null = null): Promise<void> {
  try {
    app.phone = await call<PhoneState>("phoneConnect", { address });
    app.phoneError = "";
  } catch (e) {
    app.phoneError = e instanceof Error ? e.message : String(e);
    app.phone = await call<PhoneState>("phoneState").catch(() => app.phone);
  }
}

/** On the phone: tells the backend what the WebView plays, connects, and keeps what's being got current. */
export function watchPhone(): () => void {
  if (!onPhone) return () => {};
  let stopped = false;
  let later: ReturnType<typeof setTimeout>;
  phonePlays().then((plays) => call("phonePlays", { plays })).catch(() => {});
  let getting = false;
  let turns = 0;
  const loop = async () => {
    app.phone = await call<PhoneState>("phoneState").catch(() => app.phone);
    // Without a PC, it is looked for again now and then.
    if (app.phone && !app.phone.pc && ++turns % 4 === 0) await connectPhone();
    if (stopped) return;
    const now = !!app.phone?.reachable && (app.phone.getting.some((g) => g.state !== "failed") || !!app.phone.dictionary);
    // Android keeps Telly running meanwhile (GettingService.kt).
    if (now !== getting) keepRunning(now).catch(() => {});
    getting = now;
    later = setTimeout(loop, now ? 1200 : 4000);
  };
  connectPhone().then(loop);
  return () => {
    stopped = true;
    clearTimeout(later);
  };
}
