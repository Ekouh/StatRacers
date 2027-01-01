// The last faults of the interface, for a bug report. They only leave this list when the person puts them into a report.
// Names, paths and files are taken out before a line is kept, and once more before it is shown.

const KEPT = 6, LONGEST = 280;
const lines = [];
let words = () => [];

/** `known()` gives every text of the person that could stand in a message; see `personal`. */
export const hide = (known) => { words = known; };

/** Entries of a games file that only name things of the program. */
const PLAIN = new Set(["game", "entry", "mode", "kind", "group", "platform", "platforms", "disciplines", "unit", "date", "key", "source"]);

/** Everything the person has typed or chosen, longest first. Of names also the single words. */
export function personal({ profile, racer, file }, more = []) {
  const found = new Set();
  const take = (v, name) => {
    if (typeof v === "string") { if (!PLAIN.has(name) || v.startsWith("own-")) found.add(v.trim()); }
    else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) take(x, Array.isArray(v) ? name : k);
  };
  take(profile); take(racer);
  for (const n of [profile.name, profile.team, racer.alias, ...more]) for (const w of [n, ...(n ?? "").split(/\s+/)]) if (w) found.add(w);
  if (file) found.add(file.split(/[\\/]/).pop().replace(/\.\w+$/, ""));
  return [...found].filter((w) => w.length > 2 && !/^[\d.,:%-]+$/.test(w)).sort((a, b) => b.length - a.length);
}

/** A message without anything that says who the person is or how their folders are called. Rather too much goes than too little. */
export function cleaned(text, known = words()) {
  let s = String(text).replaceAll(location.origin, "").replace(/"[^"\n]*("|$)/gm, '"…"').replace(/“[^”\n]*(”|$)/gm, "“…”")
    .replace(/\bfile:\S*/gi, "(path)").replace(/\bhttps?:\/\/\S+/gi, "(address)")
    // a path may hold spaces, so it reaches to the end of its line
    .replace(/((?<![a-z])[a-z]:[\\/]|\\\\|\bUsers[\\/])[^\n]*/gi, "(path)")
    .replace(/[^\n:(]*\.(txt|json|png|jpe?g|webp|gif|bmp|pdf|csv|tsv|xml|exe)\b/gi, "(file)");
  const low = (t) => t.toLowerCase();
  for (const w of known) for (let at = low(s).indexOf(low(w)); at >= 0; at = low(s).indexOf(low(w), at + 1)) s = `${s.slice(0, at)}…${s.slice(at + w.length)}`;
  s = s.replace(/\s+/g, " ").trim();
  return s.length > LONGEST ? `${s.slice(0, LONGEST)}…` : s;
}

function keep(e) {
  let text;
  try { text = cleaned(e instanceof Error ? (e.stack ?? `${e.name}: ${e.message}`).split("\n").slice(0, 4).join("\n") : e); } catch { text = "A fault that could not be described."; }
  const last = lines.at(-1);
  if (last?.text === text) { last.times++; return; }
  lines.push({ text, times: 1 });
  if (lines.length > KEPT) lines.shift();
}

/** The last faults, newest last. */
export const faults = () => lines.map(({ text, times }) => `${cleaned(text)}${times > 1 ? ` (${times} times)` : ""}`);

const loud = console.error;
console.error = (...all) => { for (const a of all) keep(a); loud.apply(console, all); };
window.addEventListener("error", (e) => keep(e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => keep(e.reason));
