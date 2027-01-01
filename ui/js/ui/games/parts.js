// The pieces the pages about games are made of.
import { ask, picture } from "../../core/bridge.js";
import { came, day, fileName, gameOf, HOW, moment, origin, unpick, words } from "../../core/games.js";
import { plain } from "../../core/rules.js";
import { button } from "../controls.js";
import { el, icon, shake } from "../dom.js";
import { Page, symbol } from "../page.js";
import { leaving, limit, using, waiting, working } from "../typing.js";

export const ANY = /[\s\S]/;

/** A page whose contents scroll as a whole. `foot` stays in reach below them. */
export class Sheet extends Page {
  constructor(title, actions, up, done) {
    super(title, actions, up, done);
    this.sheet = el("div.sheet");
    this.body.append(this.sheet);
  }
  foot(...contents) { this.body.append(el("div.sheet-foot", {}, contents)); }
}

export const heading = (title, note) => el("div.heading", {}, el("h3", {}, title), note && el("small", {}, note));

/** A row that leads somewhere or does something: name, a line below it, and a sign at the end. */
export const row = (title, note, onclick, { end = "next", ...more } = {}) => el("button.row", { type: "button", onclick, ...more }, el("span.words", {}, el("b", {}, title), note && el("span", {}, note)), end && icon(end));

/** Lets the program change the games, as it does with every import. When something else changed meanwhile, it is asked again. */
export async function change(store, label, call, body) {
  for (;;) {
    const sent = store.racer, r = await ask(call, { ...body, racer: sent });
    if (store.racer !== sent) continue;
    store.changeGames(label, () => r.racer);
    return r;
  }
}

/** Takes a game away with everything that refers to it. */
export function removeGame(store, actions, key) {
  const g = gameOf(store.racer, key);
  if (!g) return;
  store.changeGames("remove a game", (r) => { r.games = r.games.filter((x) => x.key !== key); unpick(r, (p) => p.game === key); });
  actions.say({ text: `Removed ${store.registry.title(g)}.`, undo: true });
}

// ---- what a game brings to the nine driver statistics

const CLEAR = { direct: "Direct from the game", calculated: "Worked out from its data", screenshot: "From your screenshots", typed: "From values you typed", needs: "Needs more information", none: "Not possible with this game" };
const brought = (s) => `${s.name}${s.value == null ? "" : ` ${s.value}`}: ${s.text}`;

/** The nine as small symbols, always in the same places: lit when the game feeds one now, dim when something is missing, a dot when it cannot. Before the program has worked it out, only their place. */
export function strip(store, shares) {
  if (!shares) return el("span.nine", { "aria-hidden": "true" });
  const names = (test) => shares.filter(test).map((s) => s.name).join(", "), now = names((s) => s.value != null), more = names((s) => s.value == null && s.way !== "none");
  return el("span.nine", { role: "img", "aria-label": `${now ? `Feeds ${now}.` : "Feeds none of the driver statistics yet."}${more ? ` Possible with more information: ${more}.` : ""}` },
    shares.map((s, i) => { const e = s.value == null && s.way === "none" ? el("i.never") : symbol(store.catalog.stats[i].icon); if (s.value != null) e.classList.add("lit"); e.title = brought(s); return e; }));
}

/** The same as a list, grouped by how the game brings it. `typed(i)` says that a value follows from what the person typed. */
export function contributions(store, shares, typed = () => false) {
  const all = shares.map((s, i) => ({ ...s, pic: store.catalog.stats[i].icon, way: s.value != null && typed(i) ? "typed" : s.way }));
  return el("div.brings", {}, Object.entries(CLEAR).map(([way, title]) => {
    const these = all.filter((s) => s.way === way);
    // what is impossible for one reason is said once
    const alike = way === "none" && new Set(these.map((s) => s.text)).size === 1;
    return these.length > 0 && el("div", { "data-way": way }, el("h4", {}, title), alike ? el("p", {}, el("b", {}, these.map((s) => s.name).join(", ")), el("small", {}, these[0].text))
      : these.map((s) => el("p", {}, symbol(s.pic), el("span", {}, el("b", {}, s.name), el("small", {}, s.text)), s.value != null && el("b.is", {}, String(s.value)))));
  }));
}

/** Draws a part of a page again and keeps the keyboard where it was: on the same control, or on the one that took its place. */
export function redraw(box, draw) {
  const at = document.activeElement, inside = at !== box && box.contains(at), all = () => [...box.querySelectorAll("button, input, select")].filter((e) => !e.disabled && e.checkVisibility()), name = (e) => e.getAttribute("aria-label") ?? e.textContent;
  const i = inside ? all().indexOf(at) : -1, label = inside && name(at);
  draw();
  if (!inside) return;
  const now = all(), next = now.includes(at) ? at : now.find((e) => name(e) === label) ?? now[Math.min(i, now.length - 1)] ?? [...(box.closest(".page") ?? box.parentElement).querySelectorAll("button")].find((e) => !box.contains(e) && !e.disabled && e.checkVisibility());
  next?.focus({ preventScroll: true });
}

/** Several choices of which any number can be on. */
export function chips(name, all, on, toggle) {
  return el("div.chips", { role: "group", "aria-label": name }, all.map((x) => el(`button.chip${on.includes(x) ? ".on" : ""}`, { type: "button", "aria-pressed": on.includes(x), onclick: () => toggle(x) }, x)));
}

/** How a value of each kind is typed. */
const LIKE = { lap: "1:47.329", duration: "120 h 30 min", distance: "1,200 km", speed: "250 mph", money: "12,000", percent: "88%", place: "3rd", count: "42", number: "3.42", level: "50" };

/**
 * A box for one value of any kind. `about()` says what it is: { kind, unit, words, own }; `now()` is the reading that counts;
 * `set(value)` gets { kind, value, unit } or null when the box was emptied.
 */
export class ValueBox {
  constructor(name, { about, now, set, say, undo }) {
    Object.assign(this, { about, now, set, say });
    this.name = name;
    const grades = about().words;
    if (grades?.length) {
      this.root = this.box = el("select.val", { "aria-label": name, onchange: () => this.set(this.box.value ? { kind: "grade", value: this.box.value, unit: "" } : null) }, el("option", { value: "" }, ""), grades.map((g) => el("option", { value: g }, g)));
    } else {
      this.root = this.box = el("input.val", { type: "text", "aria-label": name, placeholder: LIKE[about().kind] ?? "", spellcheck: false, autocomplete: "off" });
      limit(this.box, { max: 48, allowed: ANY }, { changed: () => {}, refused: () => say({ text: "48 characters at most.", bad: true, brief: true }), finish: () => this.box.blur(), undo: (again) => { undo(again); this.box.value = this.#shown(); } });
      this.box.addEventListener("focus", () => { using(this); this.box.select(); });
      this.box.addEventListener("blur", () => { leaving(this); this.take(); });
      this.box.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); this.box.value = this.#shown(); this.box.blur(); } });
    }
    this.update();
  }
  #shown() { const r = this.now(); return r ? words(r.value, this.about().kind, r.unit) : ""; }
  update() { if (document.activeElement !== this.box || this.box.tagName === "SELECT") this.box.value = this.#shown(); }

  /** Takes over what was typed. Resolves to false when it is not understood; the box then shows the value from before. */
  take() {
    const text = this.box.value.trim();
    if (this.taking?.text !== text) { const now = this.taking = { text }; now.work = working(this.#take(text)).finally(() => { if (this.taking === now) this.taking = null; }); }
    return this.taking.work;
  }
  async #take(text) {
    const { kind, unit, words: grades, own } = this.about(), was = this.now();
    if (text === this.#shown()) return this.update();
    if (!text) return this.set(null);
    let r = {};
    if (!own || kind !== "text") r = await ask("value", { kind, text, unit: was?.unit || unit || "", words: grades ?? [] });
    // something of the person's own may become anything
    if (r.value === undefined && own) r = await ask("value", { text });
    if (r.value !== undefined) return this.set(r);
    if (document.activeElement === this.box) { this.box.value = this.#shown(); this.box.select(); } else this.update();
    shake(this.box);
    this.say({ text: `${this.name}: “${text}” was not understood.${LIKE[kind] ? ` Write it like ${LIKE[kind]}.` : ""}`, bad: true, brief: true });
    return false;
  }
}

/** One text that is changed in place. `set` runs with every letter, `left` when the box is left. */
export function textBox(name, max, { value = "", hint = "", set, left, undo, say, finish }) {
  const box = el("input.txt", { type: "text", "aria-label": name, placeholder: hint, value, spellcheck: false, autocomplete: "off" });
  const typing = limit(box, { max, allowed: ANY }, { changed: (v) => set?.(v), refused: () => say({ text: `${max} characters at most.`, bad: true, brief: true }), finish: finish ?? (() => box.blur()), undo: undo ?? (() => {}) });
  const use = { take: () => { left(); } };
  if (left) { box.addEventListener("focus", () => using(use)); box.addEventListener("blur", () => { leaving(use); left(); }); }
  box.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); box.blur(); } });
  return { box, set: (v) => typing.set(v) };
}

/** A line of one or two boxes that adds something new. Enter goes on to the next box and then adds. A line that was only filled in is added when the page is left. */
export function adder(names, sizes, hints, say, add) {
  const put = async () => {
    const v = parts.map((p) => p.box.value.trim());
    waiting.drop(put);
    if (!v[0]) return;
    for (const p of parts) p.box.value = "";
    // refused, because there is no room: what was typed comes back
    if ((await working(Promise.resolve(add(...v)))) === false) parts.forEach((p, i) => { p.box.value ||= v[i]; });
  };
  const go = () => { if (parts[0].box.value.trim()) put(); else shake(parts[0].box); parts[0].box.focus(); };
  const parts = names.map((n, i) => textBox(n, sizes[i], { hint: hints[i], say, set: () => (parts[0].box.value.trim() ? waiting.add(put) : waiting.drop(put)), finish: () => (parts[i + 1] ? parts[i + 1].box.focus() : go()) }));
  return el(`div.adder${names.length > 1 ? ".two" : ""}`, {}, parts.map((p) => p.box), button("", { kind: "icon small", icon: "plus", name: `Add ${names[0].toLowerCase()}`, onclick: go }));
}

// ---- screenshots

const pictures = new Map(), KEPT = 4;
let queue = Promise.resolve();
/** A picture of this PC. One is read at a time and only a few are kept, because a large screenshot takes much memory. */
export function sheetOf(path) {
  let p = pictures.get(path);
  if (p) { pictures.delete(path); pictures.set(path, p); return p; }
  p = queue.then(() => picture(path, true)).then(createImageBitmap);
  queue = p.catch(() => {});
  pictures.set(path, p);
  p.catch(() => pictures.delete(path));
  if (pictures.size > KEPT) { const [[old, sheet]] = pictures; pictures.delete(old); sheet.then((s) => setTimeout(() => s.close(), 1000), () => {}); }
  return p;
}

export const GONE = "The picture is not in its place any more, so it cannot be shown.";

/** The part of a screenshot a value was read from: its left, upper, right and lower edge as parts of the whole. Without a place, the whole picture small. */
export function crop(path, spot, onclick, gone) {
  const [x, y, x1, y1] = spot ?? [0, 0, 1, 1];
  const w = x1 - x, h = y1 - y;
  const c = el("canvas"), e = el("button.crop", { type: "button", title: "Show the whole picture", "aria-label": "Show the whole picture", onclick }, c);
  sheetOf(path).then((s) => {
    const high = Math.max(8, h * s.height), more = high * 0.35, left = Math.max(0, x * s.width - more * 1.6), top = Math.max(0, y * s.height - more), wide = Math.min(s.width - left, w * s.width + more * 3.2), tall = Math.min(s.height - top, high + 2 * more);
    const k = Math.min(3, 60 / tall);
    c.width = Math.max(1, Math.round(wide * k)); c.height = Math.max(1, Math.round(tall * k));
    const q = c.getContext("2d");
    q.imageSmoothingQuality = "high";
    q.drawImage(s, left, top, wide, tall, 0, 0, c.width, c.height);
  }).catch(() => (gone ? e.replaceWith(el("small.gone", {}, gone)) : e.remove()));
  return e;
}

/** Where a value comes from, in one line: what kind of source, which file, and when. */
export const source = (r) => [r.source.kind === "picture" && r.file ? fileName(r.file) : origin(r), r.source.kind === "ai" && r.file && fileName(r.file), moment(r.taken) || day(r.date)].filter(Boolean).join(" · ");

/**
 * One value of several that disagree: what it is, the place in the picture it was read from, its name there and its source.
 * With `use` it can be chosen, `on` marks the one that counts, `more` are further buttons.
 */
export function side(title, r, { kind, say, on = false, use, label = "Use this", more = [] }) {
  const seen = ["picture", "ai"].includes(r.source.kind) && r.file, text = words(r.value, kind, r.unit), show = () => showPicture(r.file, r.spot, say), how = came(r);
  return el(`div.side${on ? ".on" : ""}`, {}, el("small.which", {}, title), el("b.value", {}, text || "No value"), seen && crop(r.file, r.spot, show, GONE),
    r.said && el("small", {}, `Name there: “${r.said}”`), r.seen && plain(r.seen) !== plain(text) && el("small", {}, `Read there: “${r.seen}”`), r.was && el("small", {}, `Before you corrected it: “${r.was}”`),
    el("small", {}, source(r)), how !== "typed" && el("small", {}, `${HOW[how][0].toUpperCase()}${HOW[how].slice(1)}${r.sure && how === "detected" ? `, ${r.sure} of 100 certain` : ""}`),
    el("div.buttons", {}, use && button(label, { kind: "small-text", onclick: use }),
      r.source.kind !== "typed" && !seen && r.file && button("Show in folder", { kind: "small-text", onclick: () => ask("reveal", { path: r.file }) }),
      r.source.kind === "service" && button(`Open ${r.source.name}`, { kind: "small-text", icon: "link", title: "Opens in your browser", onclick: () => ask("service-site", { id: r.source.name }) }), more));
}

/** The whole screenshot over the window, with the place of one value marked. */
export async function showPicture(path, spot, say) {
  let s;
  try { s = await sheetOf(path); } catch (e) { return say({ text: `The picture could not be shown: ${e.message}`, bad: true, brief: true }); }
  const at = document.activeElement;
  const c = el("canvas", { width: s.width, height: s.height });
  c.getContext("2d").drawImage(s, 0, 0);
  const shut = () => { box.close(); box.remove(); if (at?.isConnected) at.focus({ preventScroll: true, focusVisible: false }); }, mark = spot && el("i.spotted", { style: { left: `${spot[0] * 100}%`, top: `${spot[1] * 100}%`, width: `${(spot[2] - spot[0]) * 100}%`, height: `${(spot[3] - spot[1]) * 100}%` } });
  const box = el("dialog.whole", { "aria-label": "Picture", onclick: (e) => { if (e.detail < 2) shut(); } }, el("div.frame", { style: { "aspect-ratio": `${s.width} / ${s.height}`, "--shape": s.width / s.height } }, c, mark), el("div.under", {}, el("span", {}, path), button("Show in folder", { onclick: (e) => { e.stopPropagation(); ask("reveal", { path }); } }), button("Close", { onclick: shut })));
  box.addEventListener("cancel", (e) => { e.preventDefault(); shut(); });
  document.body.append(box);
  box.showModal();
}
