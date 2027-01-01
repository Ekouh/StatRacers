// Adding a game, and the page of one game: every statistic can be typed, corrected, hidden and traced to its source.
import { day, entryOf, fileName, freeKey, gameOf, isDoubtful, moment, origin, state, STATES, type, unpick, words } from "../../core/games.js";
import { plain } from "../../core/rules.js";
import { ask } from "../../core/bridge.js";
import { button, Switch, Twice } from "../controls.js";
import { el, icon, marked, write } from "../dom.js";
import { Page } from "../page.js";
import { asked, bring } from "./adding.js";
import { bySeries, kinds } from "./groups.js";
import { gameGuide } from "./howto.js";
import { adder, change, chips, contributions, crop, heading, redraw, removeGame, row, Sheet, showPicture, side, textBox, ValueBox } from "./parts.js";

export class AddGamePage extends Page {
  constructor(store, actions) {
    super("Add a game", actions);
    Object.assign(this, { store, find: "", group: null, open: new Set() });
    const { registry } = store;
    this.groups = el("div.chips", { role: "group", "aria-label": "Kinds of games" });
    this.rows = this.list();
    this.body.append(this.search("Find your game", (s) => { this.find = s; this.#fill(); }, () => this.rows.querySelector("button.row[data-game], button.row:not([data-series])")?.click()), this.groups, this.rows);
    // the first letters find a game too: gt7, fh5, tdu
    const roman = { II: 2, III: 3, IV: 4 }, first = (name) => name.split(/[^\p{L}\p{N}]+/u).filter(Boolean).map((w) => (/^\d+$/.test(w) ? w : roman[w] ?? w[0])).join("");
    this.known = registry.list.map((g) => ({ g, find: plain(`${g.name} ${g.short}`), first: plain(first(g.name)) }));
    this.#fill();
    this.focus = () => this.box.focus();
  }

  #fill() {
    const s = plain(this.find.trim()), { classes } = this.store.registry, asked = s.split(/\s+/).filter(Boolean);
    let hits = this.known.filter(({ find, first }) => asked.every((w) => find.includes(w)) || (asked.length === 1 && s.length > 1 && first.startsWith(s))).map(({ g }) => g);
    // written with other signs, as on the box: "F1® 23", "Need for Speed: Heat"
    if (!hits.length && s) hits = this.known.filter(({ g }) => [g.name, g.short].some((n) => bare(n).includes(bare(s)))).map(({ g }) => g);
    if (this.group && !hits.some((g) => g.class === this.group)) this.group = null;
    this.groups.replaceChildren(...kinds(classes, hits, this.group, (c) => { this.group = c; this.#fill(); }));
    const shown = hits.filter((g) => !this.group || g.class === this.group), own = [...this.find.trim()].slice(0, this.store.registry.limits.label).join("").trim();
    // the driver's games, and games in the list under exactly this name
    const mine = new Set(this.store.racer.games.map((g) => g.game).filter(Boolean)), listed = this.known.some(({ g }) => [g.name, g.short].some((n) => n && bare(n) === bare(own)));
    const row_ = (g) => { const on = mine.has(g.id); return el(`button.row${on ? ".added" : ""}`, { type: "button", "data-game": g.id, title: on ? "Already one of your games. Opens it." : null, onclick: () => this.#pick(g) }, el("span.words", {}, el("b", {}, marked(g.name, this.find, plain)), el("span", {}, `${g.year} · ${g.platforms.join(", ")}`)), on ? el("em", {}, "Added", icon("check")) : icon("plus")); };
    const all = (name) => this.known.filter(({ g }) => g.series === name).length;
    const note = (name, games) => { const n = all(name), has = games.filter((g) => mine.has(g.id)).length, count = games.length < n ? `${games.length} of ${n} games` : `${games.length} games`; return has ? `${count} · ${has} added` : count; };
    // a search opens what it finds
    const list = bySeries(shown, { row: row_, open: (name) => !!s || this.open.has(name), turn: (name, on) => (on ? this.open.add(name) : this.open.delete(name)), note, years: !s, find: this.find });
    this.rows.replaceChildren(...list,
      own && !listed ? row(`Add “${own}”`, "A game of your own. You choose what it shows.", () => this.#pick({ id: "", name: own }), { end: "plus" }) : own ? "" : el("p.help", {}, "Your game is not here? Type its name to add it."));
    this.rows.scrollTop = 0;
  }

  /** A game is there once. Choosing it again leads to it. Before a new one is added, the popup says how to get its numbers and asks what is missing. */
  async #pick(g) {
    const { store, actions } = this, { registry } = store;
    if (this.#there(g.id, g.name)) return;
    if (store.racer.games.length >= registry.limits.games) return actions.say({ text: `${registry.limits.games} games at most.`, bad: true, brief: true });
    const to = await gameGuide(store, { game: g.id, name: g.name }, { add: true, say: actions.say });
    if (!to || this.closed) return;
    // a name that was changed in the popup can be one of the list
    const listed = !g.id && this.known.find((k) => [k.g.name, k.g.short].some((n) => n && bare(n) === bare(to.name)))?.g;
    if (listed) return this.#pick(listed);
    // nobody but the person knows anything about a game of their own
    if (!g.id) return this.#add({ ...g, name: to.name }, to.platform);
    const found = await bring(store, actions, { game: g.id, title: g.name, platform: to.platform });
    if (!found || this.closed) return;
    if (found.kind === "key") return actions.accounts(() => actions.addGame(), found.id);
    if (found.kind === "values") return this.#take(g, to.platform, found);
    const from = asked(found.services), nothing = found.kind === "empty";
    // what lies on this PC can still be read
    if (nothing && !found.local) return actions.say({ text: `No importable data was found for ${g.name} at ${from}, so it was not added.`, action: { label: "Add it anyway", run: () => this.#add(g, to.platform) } });
    this.#add(g, to.platform);
    if (found.kind === "anyway") return;
    actions.fresh.watch(this.added);
    actions.say({ text: nothing ? `${from} has nothing about ${g.name}, but its files are on this PC. Import values reads them.` : `Now import or type the first value of ${g.name}. Without any it does not stay on the list.` });
  }

  /** The game comes into the list together with what the accounts said about it, in one step. */
  async #take(g, platform, { hauls, troubles }) {
    const { store, actions } = this, short = troubles.map((t) => ` ${t.name}: ${t.text}`).join("");
    try {
      await store.counting;
      if (this.#there(g.id, g.name)) return;
      const r = await change(store, "add a game", "refresh-take", { hauls: hauls.map((haul) => ({ add: { game: g.id, platform }, haul })), levels: store.profile.level }), key = store.racer.games.find((x) => x.game === g.id)?.key;
      if (!key) return actions.say({ text: `No importable data was found for ${g.name}, so it was not added.` });
      const n = r.games.reduce((sum, x) => sum + x.taken, 0), look = r.games.reduce((sum, x) => sum + x.look, 0);
      actions.game(key);
      actions.say({ text: `Added ${g.name} with ${n} ${n === 1 ? "value" : "values"} from ${[...new Set(hauls.map((h) => h.source.name))].join(" and ")}.${look ? " One of them says something else: Import values shows it." : ""}${short}${r.began ? " Your games now set the driver statistics on the card." : ""}`, good: true, undo: true });
    } catch (e) { actions.say({ text: `${g.name} was not added: ${e.message}`, bad: true }); }
  }

  #there(id, name) {
    const g = twin(this.store.racer.games, id, name);
    if (!g) return false;
    this.actions.game(g.key);
    this.actions.say({ text: `${this.store.registry.title(g)} is already one of your games.`, brief: true });
    return true;
  }

  #add(g, platform) {
    const { store } = this, { games } = store.racer;
    if (this.#there(g.id, g.name)) return;
    const base = g.id || "own-game";
    let key = base;
    for (let n = 2; games.some((x) => x.key === key); n++) key = `${base}-${n}`;
    store.changeGames("add a game", (r) => { r.games.push({ key, game: g.id, name: g.id ? "" : g.name, platform, favourite: false, note: "", entries: [] }); });
    this.added = key;
    this.actions.game(key);
  }
}

/** The same game, if the driver has it. Its id decides; a game of the person's own is known by its name. */
const twin = (games, id, name) => games.find((x) => (id ? x.game === id : !x.game && bare(x.name) === bare(name)));
/** A name without capitals, accents, spaces and signs: "NEED FOR SPEED  HEAT" is the game that is in the list. */
const bare = (t) => plain(t).replace(/[^\p{L}\p{N}]+/gu, "") || plain(t).trim();

/** One value with its name. Opening it shows where the value comes from and what other sources said. */
class EntryRow {
  constructor(page, key) {
    Object.assign(this, { page, key });
    const { store, actions } = page, about = () => { const e = this.entry ?? { key }, a = store.registry.about(page.game, e); return { ...a, own: !a.stat }; };
    this.about = about;
    this.name = el("b"); this.line = el("small"); this.sign = el("i.sign");
    this.head = el("button.about", { type: "button", "aria-expanded": false, onclick: () => this.#toggle() }, this.sign, el("span.words", {}, this.name, this.line));
    this.value = new ValueBox(about().name, { about, now: () => this.entry?.now, set: (r) => this.#set(r), say: actions.say, undo: page.undo });
    this.more = el("div.more", { hidden: true });
    this.root = el("div.entry", { "data-entry": key }, this.head, this.value.root, this.more);
    this.update();
  }
  get entry() { return this.page.game?.entries.find((e) => e.key === this.key); }

  #set(r) {
    this.page.edit(`change ${this.about().name}`, (g) => {
      const e = entryOf(g, this.key), own = !this.about().stat;
      if (r) { type(e, r.value, r.unit); if (own) e.kind = r.kind; }
      else if (own) { if (e.now) e.now = { ...e.now, value: null, unit: "" }; }
      else { delete e.now; if (!e.others?.length && !e.hidden) g.entries.splice(g.entries.indexOf(e), 1); }
    });
  }
  #edit(label, f) { this.page.edit(label, (g) => { const e = g.entries.find((x) => x.key === this.key); if (e) f(e, g); }); }

  /** Opens it and brings it into view, for a question about it. */
  show() { if (!this.open) this.#toggle(); this.root.scrollIntoView({ block: "center" }); this.head.focus({ preventScroll: true }); }

  #toggle() { this.open = !this.open; this.head.setAttribute("aria-expanded", this.open); this.more.hidden = !this.open; this.root.classList.toggle("open", this.open); this.#fill(); }

  update() {
    const e = this.entry, { name, stat } = this.about(), s = state(e, this.page.store.registry.has(this.page.game, stat));
    write(this.name, name || "No name");
    this.value.box.setAttribute("aria-label", name);
    this.value.name = name;
    this.sign.className = `sign ${s}`;
    this.root.classList.toggle("is-hidden", s === "hidden");
    const vague = isDoubtful(e?.now) && !e.hidden;
    // a newer value that was left out is said here; older ones are only history
    const from = e?.now ? [origin(e.now), day(e.now.date)].filter(Boolean).join(", ") : "", others = e?.others?.length ?? 0, other = e?.now && !e.hidden && e.others?.find((o) => o.declined && o.value !== null && o.value !== e.now.value && (o.date ?? "") >= (e.now.date ?? ""));
    write(this.line, [vague ? "Not read clearly, so it does not count yet" : s === "verified" ? "" : s === "missing" && e.now.source?.kind === "typed" ? "No value yet" : STATES[s], s === "missing" && e.now.source?.kind === "typed" ? "" : from, other ? `Another source says ${words(other.value, this.about().kind, other.unit)}` : others ? `${others} other value${others > 1 ? "s" : ""}` : ""].filter(Boolean).join(" · "));
    this.value.update();
    if (this.open) this.#fill();
  }

  #fill() {
    const e = this.entry, { name, kind, stat } = this.about(), own = !stat, { actions } = this.page, r = e?.now, now = JSON.stringify([{ ...e, label: "" }, stat?.note]);
    // the name is being typed in here, so it is no reason to draw everything again
    if (own && e) this.naming?.set(e.label);
    if (!this.open || now === this.filled) return;
    this.filled = now;
    const again = (label, onclick) => button(label, { kind: "small-text", onclick }), { say } = actions, { store, key: game } = this.page, others = e?.others ?? [];
    // a typed value alone needs no proof
    const proof = r && (r.source.kind !== "typed" || others.length > 0);
    redraw(this.more, () => this.more.replaceChildren(...[
      own && e && this.#namer(e),
      own && r && (e.group ?? "statistic") === "statistic" && this.#meaning(e, name),
      stat?.note && el("p.help", {}, stat.note),
      r?.note && el("p.help", {}, r.note),
      el("div.buttons", {},
        r && !r.checked && r.value !== null && again("It is right", () => this.#edit(`confirm ${name}`, (x) => { x.now.checked = true; })),
        e && again(e.hidden ? "Show again" : "Hide", () => this.#edit(e.hidden ? `show ${name}` : `hide ${name}`, (x) => { x.hidden = !x.hidden; })),
        !e && again("Hide", () => this.page.edit(`hide ${name}`, (g) => { entryOf(g, this.key).hidden = true; })),
        e && own && new Twice(`Remove ${name}`, () => this.#remove(name), { kind: "small-text", label: "Remove" }).root),
      proof && el("div.sides", {}, side(r.value === null ? "Last import" : "Counts now", r, { kind, say, on: true }),
        others.map((o, i) => side(o.declined ? "Not used" : "Another value", o, { kind, say, use: o.value !== null && (() => this.#choose(i, name, store, game)),
          more: [new Twice(`Delete ${words(o.value, kind, o.unit) || "this source"}`, () => this.#edit(`delete a value of ${name}`, (x) => { x.others.splice(i, 1); })).root] }))),
    ].filter(Boolean)));
  }

  async #choose(n, name, store, game) { try { await change(store, `choose ${name}`, "choose", { game, entry: this.key, n }); } catch (e) { this.page.actions.say({ text: e.message, bad: true }); } }

  /** The name of something of the person's own. Without a name nobody would know what it is, so an empty one goes back to what it was. */
  #namer(e) {
    const { store, actions, undo } = this.page, put = (v) => this.page.edit("rename", (g) => { const x = g.entries.find((y) => y.key === this.key); if (x) x.label = v; }, `label-${this.key}`);
    let last = e.label;
    this.naming = textBox("Name", store.registry.limits.stat, { value: e.label, say: actions.say, undo, set: put, left: () => { const now = this.entry?.label; if (now?.trim()) last = now; else if (this.entry) put(last); store.settle(); } });
    return el("label.named", {}, el("small", {}, "Name"), this.naming.box);
  }

  /** A name that was not understood at first can be put right here, for good. */
  #meaning(e, name) {
    const { store, key: game, actions } = this.page, g = this.page.game, { registry } = store, option = (s) => el("option", { value: s.id }, s.name);
    const box = el("select.what", { "aria-label": `What is ${name}?`, onchange: async () => {
      try {
        const r = await change(store, `count ${name} as another statistic`, "assign", { game, entry: this.key, stat: box.value });
        actions.say({ text: `“${name}” counts as ${r.name} now.${r.learned ? " This name is remembered." : ""}`, good: true, undo: true });
      } catch (x) { box.value = ""; actions.say({ text: x.message, bad: true }); }
    } }, el("option", { value: "" }, "Only in this game"), el("optgroup", { label: "This game" }, (registry.rules(g)?.statistics ?? []).map(option)), el("optgroup", { label: "Known from other games" }, registry.extra(g).filter((s) => !s.made).map(option)));
    return el("label.named", {}, el("small", {}, "What is it?"), box);
  }

  #remove(name) {
    const { page, key } = this;
    page.store.changeGames(`remove ${name}`, (r) => { const g = gameOf(r, page.key); g.entries = g.entries.filter((x) => x.key !== key); unpick(r, (p) => p.game === page.key && p.entry === key); });
    page.actions.say({ text: `Removed ${name}.`, undo: true });
  }
}

/** What a person can add to a game that is in no list. Each kind is only shown as a list of its own once there is something in it. */
const GROUPS = [
  { id: "statistic", one: "Statistic", title: "Only in this game", note: "Not added up with other games", hints: ["Drift score", "Value"] },
  { id: "record", one: "Personal record", title: "Personal records", hints: ["Suzuka, GT3", "1:59.3"] },
  { id: "achievement", one: "Achievement", title: "Achievements", hints: ["League champion", "Optional"] },
  { id: "vehicle", one: "Vehicle", title: "Vehicles", hints: ["Mazda RX-7", "Optional"] },
];

export class GamePage extends Sheet {
  /** `at` is the entry a question is about; it is opened at once. */
  constructor(store, actions, key, at = "") {
    super(store.registry.title(gameOf(store.racer, key)), actions);
    Object.assign(this, { store, key, rows: new Map(), lists: new Map() });
    this.undo = (again) => (again ? store.redo() : store.undo());
    const { registry } = store, rules = registry.rules(this.game);
    this.where = el("div");
    this.star = new Switch("Favorite game", (on) => this.edit("change favorite", (g) => { g.favourite = on; }));
    this.check = el("div.sheet-part", { hidden: true }); this.nine = el("div.sheet-part", { hidden: true }); this.places = el("div.sheet-part", { hidden: true }); this.names = el("div.sheet-part", { hidden: true });
    this.sheet.append(this.where, button("Import values…", { icon: "open", kind: "wide", title: "From screenshots, files or a linked account", onclick: () => actions.importing(key) }),
      button("How to get the numbers", { icon: "info", kind: "wide", title: "Where they are in this game, and how to take a picture of them", onclick: () => actions.guide(key) }), this.check, this.nine);
    if (rules) {
      // what this platform does not have is only listed when there is a value from before
      const list = (title, note, stats) => { if (!stats.length) return; const box = el("div.entries"), head = heading(title, note); this.lists.set(title, { box, head, keys: (game) => stats.filter((s) => registry.has(game, s) || game.entries.some((e) => e.key === s.id)).map((s) => s.id) }); this.sheet.append(head, box); };
      const [sure, also] = [rules.statistics.filter((s) => s.checked), rules.statistics.filter((s) => !s.checked)];
      list("Statistics", "This game shows them", sure);
      list(sure.length ? "More to keep" : "Statistics", rules.own ? "The most common ones. Add your own below." : sure.length ? "If your version shows them, or if you count them yourself" : "Not checked yet which of these this game shows", also);
      // what an import found although the list of this game does not name it
      const more = (id, title, note, fits) => { const box = el("div.entries"), head = heading(title, note); this.lists.set(id, { box, head, keys: (game) => registry.extra(game).filter((s) => fits(s) && game.entries.some((e) => e.key === s.id)).map((s) => s.id) }); this.sheet.append(head, box); };
      more("extra", "Also found", "Known from other games, and counted with them", (s) => !s.made);
      more("made", "Compared with the others", "Worked out from your race results", (s) => s.made);
    }
    for (const g of GROUPS) {
      const box = el("div.entries"), head = heading(g.title, g.note);
      this.lists.set(g.id, { box, head, keys: (game) => game.entries.filter((e) => (e.group ?? "statistic") === g.id && !registry.stat(game, e.key)).map((e) => e.key) });
      this.sheet.append(head, box);
    }
    this.sheet.append(heading("Add something that is not listed"), this.#adding(), this.places, this.names);
    this.note = textBox("Note", registry.limits.note, { hint: "Anything else about this game", say: actions.say, undo: this.undo, set: (v) => this.edit("change note", (g) => { g.note = v; }, `note-${key}`), left: () => store.settle() });
    this.alone = new Switch("Counts as a career of its own", (on) => this.edit(on ? "count this career too" : "count this game once", (g) => { g.separate = on; }), "This game is in your list more than once. Without this, only the better value of each statistic counts.");
    this.sheet.append(heading("Note"), this.note.box, this.star.root, this.alone.root,
      ...(rules?.limits.length ? [heading("Good to know"), el("div.known", {}, rules.limits.map((l) => el("p.help", {}, l)))] : []),
      el("div.buttons", {}, new Twice(`Remove ${store.registry.title(this.game)}`, () => { actions.closePage(); removeGame(store, actions, key); }, { kind: "", label: "Remove this game" }).root));
    this.update();
    this.#taught("taught");
    if (at) requestAnimationFrame(() => this.rows.get(at)?.show());
  }
  get game() { return gameOf(this.store.racer, this.key); }
  edit(label, f, key) { this.store.changeGames(label, (r) => { const g = gameOf(r, this.key); if (g) f(g); }, key); }

  /** One line for anything the lists do not have: what it is, its name and its value. */
  #adding() {
    const { limits } = this.store.registry, { say } = this.actions, kind = el("select.what", { "aria-label": "What do you want to add?" }, GROUPS.map((g) => el("option", { value: g.id }, g.one))), group = () => GROUPS.find((g) => g.id === kind.value);
    const line = adder(["Name", "Value"], [limits.stat, limits.text], GROUPS[0].hints, say, (label, text) => this.#own(kind.value, label, text)), boxes = [...line.querySelectorAll("input")];
    line.querySelector("button").setAttribute("aria-label", "Add it");
    kind.addEventListener("change", () => group().hints.forEach((h, i) => { boxes[i].placeholder = h; }));
    return el("div.adding", {}, kind, line);
  }

  async #own(group, label, text) {
    if (this.game.entries.length >= this.store.registry.limits.entries) { this.actions.say({ text: "This game is full.", bad: true, brief: true }); return false; }
    const r = text ? await ask("value", { text }) : { kind: "text", value: null, unit: "" };
    this.edit(`add ${label}`, (g) => {
      // what is added here belongs to this game alone, whatever it is called
      const e = { key: freeKey(g), group, label, kind: r.kind, ...(group === "statistic" && { apart: true }) };
      type(e, r.value, r.unit);
      g.entries.push(e);
    });
  }

  // ---- what needs a look, and where everything came from

  /** Values that disagree or cannot be right. Choosing one opens it with all its sources side by side. */
  #questions() {
    const all = (this.store.totals?.questions ?? []).filter((q) => q.game === this.key), now = JSON.stringify(all);
    if (now === this.asked) return;
    this.asked = now;
    this.check.hidden = !all.length;
    redraw(this.check, () => this.check.replaceChildren(heading("Please check", "Open one to compare its sources"), el("div.ways", {}, all.map((q) => (q.entry ? row(q.text, null, () => this.rows.get(q.entry)?.show()) : el("p.help", {}, q.text))))));
  }

  /** What this game brings to the nine driver statistics, and how. */
  #brings() {
    const { store, key } = this, t = store.totals, shares = t?.shares[key], typed = (i) => t.ratings[i].parts.find((p) => p.game === key)?.source === "typed", now = JSON.stringify([shares, shares?.map((_, i) => typed(i))]);
    if (!shares || now === this.brought) return;
    this.brought = now;
    this.nine.hidden = false;
    this.nine.replaceChildren(heading("Driver statistics", "What this game says about the nine on your card"), contributions(store, shares, typed));
  }

  /** Every picture, file and service with what it brought. One can be taken away with all its values. */
  #sources() {
    const { store, key, actions } = this, all = store.totals?.places[key] ?? [], now = JSON.stringify(all);
    if (now === this.sourced) return;
    this.sourced = now;
    this.places.hidden = !all.length;
    const line = (p) => {
      const seen = ["picture", "ai"].includes(p.source.kind) && p.file, name = p.file && p.source.kind !== "game" ? fileName(p.file) : origin(p), n = `${p.values} value${p.values === 1 ? "" : "s"}`;
      const drop = async () => { try { await change(store, "remove a source", "drop-source", { game: key, place: p.id }); actions.say({ text: `Removed ${name} and what came from it. Earlier values count again.`, undo: true }); } catch (e) { actions.say({ text: e.message, bad: true }); } };
      return el("div.place", {}, seen ? crop(p.file, null, () => showPicture(p.file, null, actions.say), "Not found") : el("span.crop.none", {}, icon(p.source.kind === "service" ? "link" : "open")),
        el("span.words", {}, el("b", {}, name), el("small", {}, [p.file && p.source.kind !== "game" && origin(p) !== name && origin(p), moment(p.taken) || day(p.date)].filter(Boolean).join(" · ")), el("small", {}, p.counts === p.values ? `${n}, all count` : `${n}, ${p.counts || "none"} count${p.counts === 1 ? "s" : ""}`)),
        new Twice(`Remove ${name} and what came from it`, drop).root);
    };
    redraw(this.places, () => this.places.replaceChildren(heading("Sources", "What the values of this game come from"), el("div.places", {}, all.map(line))));
  }

  /** Names the person has explained in a review. They can be forgotten again. */
  async #taught(call, key) {
    const { game } = this;
    if (!game) return;
    let r;
    try { r = await ask(call, { game: game.game, name: this.store.registry.title(game), key }); } catch (e) { return this.actions.say({ text: e.message, bad: true }); }
    this.names.hidden = !r.names.length;
    redraw(this.names, () => this.names.replaceChildren(heading("Names you explained", "Used for every import into this game"), el("div.places", {}, r.names.map((n) => el("div.place.name", {}, el("span.words", {}, el("b", {}, `“${n.said}”`), el("small", {}, n.means ? `means ${n.means}` : "is none of the listed statistics")), new Twice(`Forget “${n.said}”`, () => this.#taught("forget-name", n.key)).root)))));
  }

  /** Two entries for the same game on the same platform would be a riddle. */
  #move(platform) {
    const { game, store, actions } = this;
    // files from before 2.2.0 can have a game once for each platform
    if (twin(store.racer.games.filter((g) => g !== game && g.platform === platform), game.game, game.name)) return actions.say({ text: `${store.registry.title(game)} on ${platform} is already here.`, bad: true, brief: true });
    this.edit("change platform", (g) => { g.platform = platform; });
  }

  update() {
    const { game, store: { registry } } = this;
    if (!game) return void queueMicrotask(() => { if (this.root.isConnected) this.actions.closePage(); });
    const platforms = [...new Set([...(registry.rules(game)?.platforms ?? registry.platforms), game.platform].filter(Boolean))], where = JSON.stringify([platforms, game.platform]);
    if (this.placed !== where) {
      this.placed = where;
      redraw(this.where, () => this.where.replaceChildren(platforms.length > 1 ? chips("Platform", platforms, [game.platform], (p) => this.#move(p)) : el("p.help", {}, game.platform)));
    }
    this.star.set(game.favourite);
    this.alone.root.hidden = !game.game || this.store.racer.games.filter((g) => g.game === game.game).length < 2;
    this.alone.set(!!game.separate);
    this.#questions(); this.#brings(); this.#sources();
    if (document.activeElement !== this.note.box) this.note.set(game.note ?? "");
    for (const [, l] of this.lists) {
      const keys = l.keys(game), now = keys.join("|");
      for (const k of keys) if (!this.rows.has(k)) this.rows.set(k, new EntryRow(this, k)); else this.rows.get(k).update();
      if (l.now === now) continue;
      l.now = now;
      l.head.hidden = !keys.length;
      const at = document.activeElement;
      l.box.replaceChildren(...keys.map((k) => this.rows.get(k).root));
      if (l.box.contains(at)) at.focus({ preventScroll: true });
    }
    for (const k of this.rows.keys()) if (![...this.lists.values()].some((l) => l.keys(game).includes(k))) this.rows.delete(k);
  }

  drop(paths) { return this.actions.importing(this.key).drop(paths); }
  dropText = ["Drop screenshots of this game to read them", "Tables and result files work too"];
}
