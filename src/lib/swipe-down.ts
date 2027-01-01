/** Closes a sheet swiped down, as Mimizuku's does (web/app.js, #sheet): change them together.
 *  The sheet follows the finger when what's under it is scrolled to its top. */
export function swipeDown(sheet: HTMLElement, onclose: (() => void) | undefined) {
  let close = onclose;
  let from: { x: number; y: number } | null = null;
  let dragging = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const reset = () => {
    from = null;
    dragging = false;
  };
  /** Whether something between the finger and the sheet, the popup's shadow DOM included, is scrolled down. */
  const scrolled = (e: TouchEvent) => {
    const path = e.composedPath();
    return path.slice(0, path.indexOf(sheet) + 1).some((el) => el instanceof Element && el.scrollTop > 0);
  };

  function start(e: TouchEvent) {
    reset();
    if (!close || timer || e.touches.length !== 1 || scrolled(e)) return;
    from = { x: e.touches[0].clientX, y: e.touches[0].clientY };
    sheet.style.transition = "";
  }
  function move(e: TouchEvent) {
    if (!from) return;
    const dy = e.touches[0].clientY - from.y;
    if (!dragging) {
      // Up scrolls the definitions, and sideways the dictionaries' tabs.
      if (dy < 0 || Math.abs(e.touches[0].clientX - from.x) > Math.abs(dy)) return reset();
      if (dy < 4) return;
      dragging = true;
    }
    if (e.cancelable) e.preventDefault();
    sheet.style.transform = `translateY(${Math.max(0, dy)}px)`;
  }
  function end(e: TouchEvent) {
    if (!from || !dragging) return reset();
    const dy = e.changedTouches[0].clientY - from.y;
    reset();
    if (e.type === "touchend" && dy > 90) {
      sheet.style.transition = "transform .18s ease-in";
      sheet.style.transform = "translateY(100%)";
      timer = setTimeout(() => close?.(), 180);
    } else {
      sheet.style.transition = "transform .2s cubic-bezier(.2,.8,.2,1)";
      sheet.style.transform = "";
    }
  }

  sheet.addEventListener("touchstart", start, { passive: true });
  sheet.addEventListener("touchmove", move, { passive: false });
  sheet.addEventListener("touchend", end);
  sheet.addEventListener("touchcancel", end);
  return {
    update: (next: (() => void) | undefined) => void (close = next),
    destroy() {
      clearTimeout(timer);
      sheet.removeEventListener("touchstart", start);
      sheet.removeEventListener("touchmove", move);
      sheet.removeEventListener("touchend", end);
      sheet.removeEventListener("touchcancel", end);
    },
  };
}
