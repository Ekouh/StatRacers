// Typing rules for every text box, in the panels and on the card.
import { insertText } from "../core/rules.js";
import { shake } from "./dom.js";

// ---- typed, but not taken over yet

let inUse = null;
const lines = new Set(), works = new Set();

/** A box whose text only counts when it is left says so here while it is in use. `take()` takes the text over; false: not understood. */
export function using(box) { inUse = box; }
export function leaving(box) { if (inUse === box) inUse = null; }
/** A line that still has to be added, as a function that adds it. */
export const waiting = { add: (put) => lines.add(put), drop: (put) => lines.delete(put) };
/** Keeps count of work that has not reached the card yet. */
export function working(work) { works.add(work); work.finally(() => works.delete(work)).catch(() => {}); return work; }

/** Takes over everything that is still being typed. To be awaited before the card is saved, exported or replaced. False when something was not understood. */
export async function typed() {
  const fine = (await inUse?.take()) !== false;
  for (const put of [...lines]) await put();
  const rest = await Promise.allSettled([...works]);
  return fine && !rest.some((r) => r.value === false);
}

const INSERTS = new Set(["insertText", "insertFromPaste", "insertFromDrop", "insertReplacementText", "insertLineBreak", "insertParagraph", "insertFromYank"]);

/**
 * Lets a box accept only what `rule` allows. Refused typing shakes the box and leaves the text alone;
 * accepted typing goes through the browser, so its own undo keeps working.
 * `changed(value)` runs after every change, `refused(why, rule)` when something was not accepted.
 */
export function limit(box, rule, { changed, refused, finish, undo }) {
  let own = false, before = box.value;
  const stop = (why) => { shake(box.closest(".field") ?? box); refused?.(why, rule); };

  box.addEventListener("focus", () => { before = box.value; });
  box.addEventListener("beforeinput", (e) => {
    if (own || e.isComposing || !INSERTS.has(e.inputType)) return;
    const add = e.data ?? e.dataTransfer?.getData("text/plain") ?? "\n";
    if (!rule.lines && add === "\n") { e.preventDefault(); return; }
    const { selectionStart: a, selectionEnd: b, value } = box, now = insertText(value, a, b, add, rule);
    if (now.refused) stop(now.refused);
    if (!now.refused && now.value === value.slice(0, a) + add + value.slice(b)) return;
    e.preventDefault();
    const kept = now.value.slice(a, now.at);
    if (now.value !== value && kept) { own = true; document.execCommand("insertText", false, kept); own = false; }
  });
  // text composed with an input method arrives as a whole, so it is checked afterwards; when refused, what it replaced comes back
  let old = null;
  box.addEventListener("compositionstart", () => { old = [box.value, box.selectionStart, box.selectionEnd]; });
  box.addEventListener("compositionend", (e) => {
    const now = insertText(...(old ?? [box.value, box.selectionStart, box.selectionEnd]), (e.data ?? "").normalize(rule.digits ? "NFKC" : "NFC"), rule);
    if (now.refused) stop(now.refused);
    if (now.value !== box.value) { box.value = now.value; box.setSelectionRange(now.at, now.at); }
    changed(box.value);
  });
  box.addEventListener("input", (e) => { if (!e.isComposing) changed(box.value); });
  box.addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    const key = e.key.toLowerCase();
    if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); finish?.(e); }
    // the box takes back its own typing first; after that, whole steps
    else if (e.ctrlKey && (key === "z" || key === "y")) {
      if (key === "z" && !e.shiftKey && box.value !== before) return e.stopPropagation();
      e.preventDefault(); e.stopPropagation();
      undo(key === "y" || e.shiftKey);
      before = box.value;
    }
  });
  return {
    /** Shows a value that came from elsewhere. */
    set(value) { if (box.value !== value) { box.value = value; if (document.activeElement !== box) before = value; } },
  };
}
