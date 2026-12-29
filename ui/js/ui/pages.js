// Lists and tools that take the place of the Driver panel while they are open, so nothing ever covers the card.
import { reach } from "./picturemode.js";
import { cardTitle, findCountries, findTracks, findTraits, needsTrack, plain, traitKey, trackOf } from "../core/rules.js";
import { button, NumberBox, Slider } from "./controls.js";
import { calm, el, icon, marked } from "./dom.js";

class Page {
  constructor(title, actions) {
    this.actions = actions;
    this.back = button(title, { kind: "back", icon: "back", name: `Back from ${title}`, onclick: () => this.escape() });
    this.head = el("header", {}, this.back, button("Done", { onclick: () => actions.closePage() }));
    this.body = el("div.content");
    this.root = el("section.page", { "aria-label": title, onkeydown: (e) => { if (e.key === "Escape") { e.stopPropagation(); this.escape(); } } }, this.head, this.body);
  }
  escape() { this.actions.closePage(); }
  update() {}
  /** A search box. Down leads into the list, Enter takes the first match. */
  search(hint, changed, first) {
    const box = el("input", { type: "text", placeholder: hint, "aria-label": hint, spellcheck: false, autocomplete: "off", oninput: () => { clear.hidden = !box.value; changed(box.value); } });
    const clear = button("", { kind: "icon small", icon: "close", name: "Clear search", hidden: true, onclick: () => { box.value = ""; clear.hidden = true; changed(""); box.focus(); } });
    box.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); this.body.querySelector(".list button")?.focus(); }
      if (e.key === "Enter" && box.value.trim()) { e.preventDefault(); first(); }
    });
    this.box = box;
    return el("div.search", {}, icon("search"), box, clear);
  }
  /** Arrow keys walk through the list; Up from the first row goes back to the search box. */
  list() {
    return el("div.list", { onkeydown: (e) => {
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      const rows = [...e.currentTarget.querySelectorAll("button")], next = rows.indexOf(document.activeElement) + (e.key === "ArrowDown" ? 1 : -1);
      e.preventDefault();
      if (next < 0) this.box?.focus(); else rows[next]?.focus();
    } });
  }
  none(what, search) { return el("p.none", {}, `No ${what} match “${search.trim()}”.`, button("Clear search", { onclick: () => { this.box.value = ""; this.box.dispatchEvent(new Event("input")); this.box.focus(); } })); }
}

export class NationalityPage extends Page {
  constructor(store, art, actions) {
    super("Nationality", actions);
    this.store = store;
    this.rows = this.list();
    this.body.append(this.search("Find a country", (s) => this.#fill(s), () => this.found[0] && this.#choose(this.found[0].name)), this.rows);
    this.#fill("");
    this.focus = () => { this.box.focus(); this.rows.querySelector(".on")?.scrollIntoView({ block: "center" }); };
  }
  #choose(name) { this.store.change("change nationality", (p) => { p.nationality = name; }); this.actions.closePage(); }
  #fill(search) {
    const now = this.store.profile.nationality;
    this.found = findCountries(this.store.catalog.countries, search);
    const row = (name, picture, label) => el(`button.row.country${now === name ? ".on" : ""}`, { type: "button", "aria-pressed": now === name, onclick: () => this.#choose(name) }, picture, el("span", {}, label), now === name && icon("check"));
    this.rows.replaceChildren(...(search.trim() ? [] : [row("", el("i.noflag"), "No nationality")]), ...this.found.map((c) => row(c.name, el("img", { src: `/assets/flags/${c.flag}`, alt: "", loading: "lazy" }), marked(c.name, search, plain))));
    if (!this.found.length) this.rows.replaceChildren(this.none("countries", search));
    this.rows.scrollTop = 0;
  }
}

export class TraitPage extends Page {
  constructor(store, art, actions, slot) {
    super("Traits", actions);
    Object.assign(this, { store, art, slot, find: "", group: null, replacing: slot < store.profile.traits.length });
    this.slots = el("div.slots", { role: "group", "aria-label": "Places on the card" });
    this.chosen = el("div.chosen");
    this.chips = el("div.chips", { role: "group", "aria-label": "Kinds of traits" });
    this.rows = this.list();
    this.main = [this.slots, this.chosen, this.search(`Search ${store.catalog.traits.length} traits, for example fuel`, (s) => { this.find = s; this.group = null; this.#fill(); }, () => this.rows.querySelector("button.row:not(.on)")?.click()), this.chips, this.rows];
    this.mainBox = this.box;
    this.body.append(...this.main);
    this.update();
    this.focus = () => this.box.focus();
  }

  update() {
    const { traits } = this.store.profile, max = this.store.catalog.maxTraits;
    this.slot = Math.min(this.slot, traits.length, max - 1);
    this.slots.replaceChildren(...Array.from({ length: max }, (_, i) => {
      const t = traits[i], pic = t && this.store.catalog.traits.find((x) => x.name === traitKey(t))?.icon;
      return el(`button.slot${i === this.slot ? ".on" : ""}`, { type: "button", disabled: i > traits.length, "aria-pressed": i === this.slot, title: t ? cardTitle(t, true) : "Empty place", "aria-label": t ? cardTitle(t, true) : `Empty place ${i + 1}`, onclick: () => { this.slot = i; this.replacing = i < traits.length; this.update(); } }, pic ? symbol(pic) : icon("plus"));
    }), el("span.of", {}, `${traits.length} of ${max}`));
    const t = traits[this.slot];
    this.chosen.replaceChildren(...(t ? [el("b", {}, cardTitle(t, true)), el("div.buttons", {}, needsTrack(traitKey(t)) && button("Change track", { icon: "pin", onclick: () => this.#where(traitKey(t)) }), button("Remove", { icon: "remove", onclick: () => this.actions.removeTrait(this.slot) }))] : [el("span", {}, "Choose a trait for the empty place.")]));
    if (!this.placing) this.#fill();
  }

  #fill() {
    const { catalog, profile } = this.store, used = new Set(profile.traits.map(traitKey)), hits = findTraits(catalog.traits, this.find), here = traitKey(profile.traits[this.slot] ?? "");
    const chip = (g, n) => el(`button.chip${this.group === g ? ".on" : ""}`, { type: "button", "aria-pressed": this.group === g, disabled: !n, onclick: () => { this.group = g; this.#fill(); } }, g ?? "All", el("small", {}, String(n)));
    this.chips.replaceChildren(chip(null, hits.length), ...catalog.traitGroups.map((g) => chip(g, hits.filter((t) => t.group === g).length)));
    const shown = hits.filter((t) => !this.group || t.group === this.group), s = plain(this.find.trim());
    const top = this.rows.scrollTop;
    this.rows.replaceChildren(...shown.map((t) => {
      const on = used.has(t.name), m = (x) => marked(x, this.find, plain), title = cardTitle(t.name, false);
      // the driver's own words, or the group, are only shown when that is where the match is
      const hit = (...texts) => texts.some((x) => plain(x).includes(s)), seen = hit(title, t.brief, t.effect), last = seen ? t.effect : hit(t.text) ? t.text : `${t.group}: ${t.effect}`;
      return el(`button.row.trait${on ? ".on" : ""}`, { type: "button", "aria-pressed": on, onclick: () => this.#take(t.name, on, t.name === here) }, symbol(t.icon),
        el("span.words", {}, el("b", {}, m(title)), el("span", {}, m(t.brief)), el("small", {}, m(last))), on ? icon("check") : needsTrack(t.name) && el("em", {}, "Pick a track", icon("next")));
    }));
    if (!shown.length) this.rows.replaceChildren(this.none("traits", this.find));
    this.rows.scrollTop = this.find === this.last ? top : 0;
    this.last = this.find;
  }

  #take(name, on) {
    if (on) return this.actions.removeTrait(this.store.profile.traits.findIndex((t) => traitKey(t) === name));
    if (needsTrack(name)) return this.#where(name);
    this.#put(name);
  }

  #put(value) {
    const { traits } = this.store.profile, slot = this.slot, { replacing } = this;
    this.store.change(replacing ? "replace trait" : "add trait", (p) => { if (slot < p.traits.length) p.traits[slot] = value; else p.traits.push(value); });
    // replacing is one choice; filling goes on until all places are taken
    if (replacing || this.store.profile.traits.length >= this.store.catalog.maxTraits) return this.actions.closePage();
    this.slot = traits.length;
    this.#leave();
  }

  // ---- where it happened

  #where(name) {
    this.placing = name;
    const { tracks } = this.store.catalog, flags = this.art.flags, now = trackOf(this.store.profile.traits[this.slot] ?? "");
    const list = this.list(), pick = (track) => { this.placing = null; this.#put(`${name} @ ${track}`); };
    const row = (track, country, s = "") => el(`button.row.country${track === now ? ".on" : ""}`, { type: "button", onclick: () => pick(track) }, el("img", { src: `/assets/flags/${flags.get(country)}`, alt: "" }), el("span", {}, marked(track, s, plain), el("small", {}, marked(country, s, plain))), track === now && icon("check"));
    const all = () => { list.className = "list tiles"; list.replaceChildren(...tracks.map((c) => el("button.tile", { type: "button", onclick: () => (c.tracks.length === 1 ? pick(c.tracks[0]) : one(c)) }, el("img", { src: `/assets/flags/${flags.get(c.country)}`, alt: "" }), el("span", {}, c.country, el("small", {}, c.tracks.length === 1 ? c.tracks[0] : `${c.tracks.length} tracks`))))); };
    const one = (c) => { list.className = "list"; list.replaceChildren(button("All countries", { kind: "back", icon: "back", onclick: () => { all(); list.querySelector("button").focus(); } }), ...c.tracks.map((t) => row(t, c.country))); list.scrollTop = 0; list.querySelectorAll("button")[1].focus(); };
    const found = (s) => { if (!s.trim()) return all(); const hits = findTracks(tracks, s); list.className = "list"; list.replaceChildren(...(hits.length ? hits.map((h) => row(h.track, h.country, s)) : [this.none("tracks", s)])); };
    const search = this.search("Find a track or country", found, () => list.querySelector("button.row")?.click());
    this.body.replaceChildren(el("div.where", {}, el("b", {}, "Where?"), el("small", {}, cardTitle(name, false))), search, list);
    all();
    this.box.focus();
  }
  #leave() { this.placing = null; this.box = this.mainBox; if (this.body.firstChild !== this.main[0]) this.body.replaceChildren(...this.main); this.update(); this.box.focus({ preventScroll: true }); this.box.select(); }
  escape() { if (this.placing) this.#leave(); else this.actions.closePage(); }
}

/** Zoom and place of the portrait or the logo, next to dragging it on the card. */
export class PicturePage extends Page {
  constructor(store, art, actions, what) {
    super(what === "logo" ? "Team logo" : "Portrait", actions);
    const { limits } = store.catalog, logo = what === "logo", zoom = logo ? "logoZoom" : "zoom", pan = logo ? "logoPan" : "pan", [least, most] = logo ? limits.logoZoom : limits.zoom;
    const undo = (again) => (again ? store.redo() : store.undo()), settle = () => store.settle();
    const far = (p) => reach(what, art[what], p[zoom], logo ? limits.logoPan : limits.pan);
    const line = (label, min, max, get, set, suffix, axis) => {
      const change = (v) => store.change(`move ${what}`, (p) => set(p, v), `${what}-${label}`);
      const s = new Slider(`${label} of the ${what}`, min, max, change, settle), n = new NumberBox(`${label} of the ${what}, as a number`, min, max, change, { suffix, undo });
      n.box.addEventListener("blur", settle);
      this.lines.push(() => {
        const v = Math.round(get(store.profile));
        if (axis !== undefined) { const most = Math.max(far(store.profile)[axis], Math.abs(v)); s.range(-most, most); n.range(-most, most); }
        s.set(v); n.set(v);
      });
      return el("div.line", {}, el("span", {}, label), s.root, n.root);
    };
    this.lines = [];
    this.body.append(
      el("p.help", {}, "Drag the picture on the card to move it. The mouse wheel makes it bigger or smaller."),
      line("Zoom", least * 100, most * 100, (p) => p[zoom] * 100, (p, v) => { p[zoom] = v / 100; const most = far(p); p[pan] = p[pan].map((at, i) => Math.min(most[i], Math.max(-most[i], at))); }, "%"),
      line("Left / right", -limits.pan, limits.pan, (p) => p[pan][0], (p, v) => { p[pan][0] = v; }, "", 0),
      line("Up / down", -limits.pan, limits.pan, (p) => p[pan][1], (p, v) => { p[pan][1] = v; }, "", 1),
      el("div.buttons", {},
        button("Reset position", { icon: "reset", onclick: () => store.change(`reset ${what} position`, (p) => { p[zoom] = 1; p[pan] = [0, 0]; }) }),
        button("Replace picture", { icon: "picture", onclick: () => actions.choosePicture(what) }),
        button("Remove picture", { icon: "remove", onclick: () => actions.removePicture(what) })),
      el("p.help", {}, logo ? "The Trading Card shows the whole logo at its own size." : "Zoom and position also apply to the Trading Card."));
    this.focus = () => this.back.focus({ focusVisible: false });
    this.update();
  }
  update() { for (const f of this.lines) f(); }
}

/** A trait or statistic symbol in the colour of the text around it. */
export const symbol = (file) => el("i.symbol", { style: { "--symbol": `url("/assets/icons/${file}")` } });

/** Slides a page in or out. */
export const slide = (e, on) => e.animate({ opacity: on ? [0, 1] : [1, 0], translate: on ? ["24px 0", "0 0"] : ["0 0", "24px 0"] }, { duration: calm() ? 1 : 180, easing: "cubic-bezier(.2,0,0,1)" }).finished.catch(() => {});
