// What belongs to the driver and not to one game: all games together, what the cards show, and more about the person.
import { band, byGames, sourceWords, takenOver } from "../../core/nine.js";
import { ALL, day, gameOf, hasValue, HOW, onCard, total, words } from "../../core/games.js";
import { button, Segmented, Switch, Twice } from "../controls.js";
import { el, icon, write } from "../dom.js";
import { symbol } from "../page.js";
import { adder, chips, heading, redraw, row, Sheet, showPicture, source, textBox } from "./parts.js";

/** Days inside a sentence from the program, written like everywhere else. */
const dated = (text) => text.replace(/\b\d{4}-\d\d-\d\d\b/g, (d) => day(d));

const MANY = 6;

/** How sure a statistic is that follows from the games, from 0 to 100, in words. */
const trust = (n) => (n >= 80 ? "High confidence" : n >= 40 ? "Medium confidence" : "Low confidence");

/** All games together: the nine driver statistics, and the totals they follow from. Every number can be opened to see how it came about. */
export class PortfolioPage extends Sheet {
  #opened = new Set();
  constructor(store, actions) {
    super("All games together", actions);
    this.store = store;
    this.follow = new Switch("My games set the driver statistics", (on) => store.follow(on), "Where your games say something about them. Off: you set all nine yourself.");
    this.update();
  }

  /** A line that opens; what is inside is only made when it does. `id` keeps it open while the page is drawn again. */
  #line(id, { name, note, value, pic, more }) {
    const inside = el("div.more"), head = el("button.about", { type: "button", onclick: () => { if (this.#opened.has(id)) this.#opened.delete(id); else this.#opened.add(id); show(); } }, pic, el("span.words", {}, el("b", {}, name), note && el("small", {}, note)), el("b.total", {}, value), icon("down"));
    const show = () => { const on = this.#opened.has(id); if (on && !inside.firstChild) inside.append(...more().filter(Boolean)); inside.hidden = !on; head.setAttribute("aria-expanded", on); };
    show();
    return el("div.entry.sum", { "data-sum": id }, head, inside);
  }

  /** The nine as they stand on the card, each with the reason for its value. */
  #nine(t) {
    const { store, actions } = this, on = store.racer.nine?.mode === "games";
    this.follow.set(on);
    const line = (r, i) => {
      const stat = store.catalog.stats[i], v = store.profile.level[i], mine = byGames(store, i);
      // the games that could say something, if there were more to go on
      const could = store.racer.games.filter((g) => !r.parts.some((p) => p.game === g.key)).map((g) => [g, t.shares[g.key]?.[i]]).filter(([, s]) => s?.way === "needs");
      const about = [band(store, v), v != null && sourceWords(store, i), mine && trust(r.confidence)].filter(Boolean).join(" · ");
      return this.#line(`nine-${i}`, { pic: symbol(stat.icon), name: r.name, value: v == null ? "–" : String(v), note: mine || r.value == null ? about : `${about} · Your games say ${r.value}`, more: () => [
        el("p.help", {}, stat.means), el("p.help", {}, r.why),
        ...r.parts.map((p) => el(p.game ? "button.part" : "div.part", { type: p.game ? "button" : null, title: p.game ? "Open this game" : null, onclick: p.game && (() => actions.game(p.game)) }, el("span", {}, p.title, el("small", {}, dated(p.text))), el("b", {}, String(Math.round(p.value))))),
        could.length > 0 && el("div.left", {}, el("small", {}, "Needs more information"), could.map(([g, s]) => el("button.part", { type: "button", title: "Open this game", onclick: () => actions.game(g.key) }, el("span", {}, store.registry.title(g), el("small", {}, s.text))))),
        takenOver(store, i) && button("Let my games set it", { kind: "small-text", onclick: () => store.giveBack(i) }), mine && button("Set it myself", { kind: "small-text", onclick: () => store.takeOver(i) }),
      ] });
    };
    return [heading("Driver statistics", "The nine on your card"), this.follow.root, el("div.entries", {}, t.ratings.map(line)), el("p.help", {}, "StatRacers' own scale from 0 to 100. No game or service gives such numbers.")];
  }

  /** What cannot be right or was not read clearly. Each leads to its game. */
  #questions(t) {
    if (!t.questions.length) return [];
    const some = this.all ? t.questions : t.questions.slice(0, MANY), more = t.questions.length - some.length;
    return [heading("Please check", "These can change your totals"), el("div.ways", {}, some.map((q) => row(q.text, q.title, () => this.actions.game(q.game, q.entry)))), more > 0 && button(`Show ${more} more`, { kind: "small-text", onclick: () => { this.all = true; this.shown = null; this.update(); } })].filter(Boolean);
  }

  update() {
    const { store, actions } = this, { racer, registry, totals: p } = store, drawn = JSON.stringify([store.profile.level, store.profile.name]);
    // the program is still working it out, and tells when it is ready
    if (!p || (p === this.shown && drawn === this.drawn)) return;
    this.shown = p; this.drawn = drawn;
    const game = (x) => `${x.title}${racer.games.filter((g) => registry.title(g) === x.title).length > 1 ? ` (${x.platform})` : ""}`, said = (x) => words(x.reading.value, x.kind, x.reading.unit);
    /** One game's share: its value, its own name for it, its source, and how sure that is. */
    const part = (s) => (x) => {
      const r = x.reading, seen = ["picture", "ai"].includes(r.source.kind) && r.file, own = r.unit && s.unit && r.unit !== s.unit && s.kind !== "percent" ? ` = ${words(Math.round(x.adds * 10) / 10, s.kind, s.unit)}` : "";
      return el("div.shares", {}, el("button.part", { type: "button", title: "Open this game", onclick: () => actions.game(x.game, x.entry) }, el("span", {}, game(x), x.from && el("small", {}, dated(x.from)), !x.from && r.said && el("small", {}, `“${r.said}”`), el("small", {}, x.state === "typed" ? source(r) : `${source(r)}, ${HOW[x.state]}`)), el("b", {}, `${said(x)}${own}`)),
        seen && button("", { kind: "icon small", icon: "picture", name: `Show the picture from ${game(x)}`, onclick: () => showPicture(r.file, r.spot, actions.say) }));
    };
    const made = { add: (n) => `Added up from ${n} games`, best: (n) => `The best of ${n} games`, rate: (n) => `Worked out again from the totals of ${n} games` };
    const sum = (s) => this.#line(s.id, { name: s.name, value: total(s), note: s.parts.length > 1 ? made[s.how](s.parts.length) : `Only from ${game(s.parts[0])}`, more: () => [
      el("p.help", {}, s.means), s.work && el("p.help.work", {}, dated(s.work)), ...s.parts.map(part(s)),
      s.left.length > 0 && el("div.left", {}, el("small", {}, "Not counted"), s.left.map((l) => el("button.part", { type: "button", title: "Open this game", onclick: () => actions.game(l.game, l.entry) }, el("span", {}, game(l), el("small", {}, l.why)), l.reading?.value != null && el("b", {}, words(l.reading.value, l.kind, l.reading.unit))))),
    ] });
    /** Values that only mean something in their own game, one after another by game. */
    const list = (title, note, all) => (all.length ? [heading(title, note), el("div.parts-list", {}, [...new Set(all.map((x) => x.game))].map((key) => { const mine = all.filter((x) => x.game === key); return el("div", {}, el("button.of-game", { type: "button", title: "Open this game", onclick: () => actions.game(key) }, game(mine[0])), mine.map((x) => el("div.part", {}, el("span", {}, x.label), el("b", {}, said(x))))); }))] : []);
    const count = (k) => p[k].length, about = [racer.alias && ["Online name", racer.alias], racer.platforms.length && ["Plays on", racer.platforms.join(", ")], racer.disciplines.length && ["Favorite disciplines", racer.disciplines.join(", ")], ...racer.custom.map((l) => [l.label, l.text])].filter(Boolean);
    redraw(this.sheet, () => this.sheet.replaceChildren(...(about.length || racer.accomplishments.length ? [heading(store.profile.name || "The driver"), ...(about.length ? [el("div.about-driver", {}, about.map(([k, v]) => el("div.part", {}, el("span", {}, k || "Also"), el("b", {}, v))))] : []), ...(racer.accomplishments.length ? [el("ul.bullets", {}, racer.accomplishments.map((x) => el("li", {}, x)))] : [])] : []), ...(p.games ? [
      el("div.tally", {}, [[p.games, "Game", "Games"], [count("achievements"), "Named achievement", "Named achievements"], [count("records"), "Record", "Records"], [count("vehicles"), "Vehicle", "Vehicles"]].filter(([v]) => v).map(([v, one, more]) => el("div", {}, el("b", {}, String(v)), el("small", {}, v === 1 ? one : more)))),
      ...this.#questions(p),
      ...this.#nine(p),
      ...(p.sums.length ? [heading("Totals", "Only what means the same in every game. They follow by themselves when your games change."), el("div.entries", {}, p.sums.map(sum))] : [el("p.help", {}, "No totals yet. Import or enter wins, races, time played or distance in your games.")]),
      ...list("Ratings, ranks and levels", "Every game counts differently, so they stand side by side", p.ranks), ...list("Personal records", null, p.records), ...list("Achievements", null, p.achievements), ...list("Vehicles", null, p.vehicles), ...list("Other values", null, p.others),
    ] : [el("p.help", {}, "Your games and their values come together here."), button("Add a game", { kind: "add wide", icon: "plus", onclick: () => actions.addGame() })]),
      button("More about the driver", { onclick: () => actions.person() })));
  }
}

/** Which game statistics stand on the cards in place of the nine driver statistics. */
export class CardPage extends Sheet {
  constructor(store, actions) {
    super("Show on the cards", actions);
    this.store = store;
    // the card on the stage is the one that is set up here, so that every choice can be seen at once
    this.which = new Segmented("Card", [{ value: false, label: "Info Card" }, { value: true, label: "Trading Card" }], (trading) => store.show({ trading }));
    this.on = new Switch("Game statistics", (on) => store.changeGames(on ? "show game statistics" : "show driver statistics", (r) => { const s = r.card[this.side]; s.on = on; if (on && !s.picks.length) s.picks = r.card[this.other].picks.length ? structuredClone(r.card[this.other].picks) : (r.games.length > 1 && this.#sums.length > 2 ? this.#sums : this.#all(r)).slice(0, this.max); }), "In place of the nine driver statistics");
    this.chosen = el("div.entries"); this.rest = el("div"); this.count = heading("Chosen"); this.note = el("p.help");
    this.same = button("", { kind: "small-text", onclick: () => this.#picks("choose the same", (_, r) => { r.card[this.side].picks = structuredClone(r.card[this.other].picks); }) });
    this.none = el("p.help", {}, "There are no values yet. Add a game and enter a few first.");
    this.main = el("div.sheet-part", {}, this.which.root, this.on.root, this.note, this.count, el("div.buttons", {}, this.same), this.chosen, this.rest);
    this.sheet.append(el("p.help", {}, "Each card has its own choice. The nine driver statistics keep their values and come back when you switch this off."), this.none, this.main);
    this.update();
  }
  get max() { return this.store.registry.limits.picks; }
  get side() { return this.store.view.trading ? "trading" : "info"; }
  get other() { return this.store.view.trading ? "info" : "trading"; }
  get #sums() { return (this.store.totals?.sums ?? []).map((s) => ({ game: ALL, entry: s.id })); }
  #all(r) { return r.games.flatMap((g) => g.entries.filter(hasValue).map((e) => ({ game: g.key, entry: e.key }))); }
  #picks(label, f) { this.store.changeGames(label, (r) => { f(r.card[this.side].picks, r); if (!r.card[this.side].picks.length) r.card[this.side].on = false; }); }

  update() {
    const { racer, registry, view, totals } = this.store, { side, other } = this;
    if (racer === this.shown && side === this.drawn && totals === this.counted) return;
    this.shown = racer; this.drawn = side; this.counted = totals;
    const sums = this.#sums, all = [...sums, ...this.#all(racer)], { picks, on } = racer.card[side], others = racer.card[other].picks, same = (a) => (b) => a.game === b.game && a.entry === b.entry;
    this.none.hidden = !!all.length || !!picks.length; this.main.hidden = !this.none.hidden;
    this.which.set(!!view.trading); this.on.set(on);
    const tell = (p) => {
      if (p.game === ALL) { const s = totals?.sums.find((x) => x.id === p.entry); return { there: !!s, name: s?.name ?? registry.commons.get(p.entry)?.name ?? "No name", game: "All games", value: s ? total(s).replace(/%$/, "") : "No value" }; }
      const g = gameOf(racer, p.game), e = g?.entries.find((x) => x.key === p.entry), a = g && registry.about(g, e ?? { key: p.entry }), there = hasValue(e); return { there, name: a?.name || "No name", game: g ? registry.short(g) : "", value: there ? onCard(e.now.value, a.kind, e.now.unit) : e?.hidden ? "Hidden" : "No value" }; };
    write(this.count.lastChild, `Chosen: ${picks.length} of ${this.max}`);
    const seen = picks.filter((p) => tell(p).there).length;
    write(this.note, !on ? "" : !seen ? "None of the chosen values can be shown, so the card has the driver statistics." : seen < picks.length ? "Hidden and missing values are left out on the card." : view.trading ? "They are on the back of the Trading Card." : "");
    this.note.hidden = !this.note.textContent;
    write(this.same.lastChild, `Same as on the ${view.trading ? "Info Card" : "Trading Card"}`);
    this.same.parentNode.hidden = !others.length || JSON.stringify(others) === JSON.stringify(picks);
    const full = picks.length >= this.max;
    redraw(this.main, () => { this.chosen.replaceChildren(...picks.map((p, i) => {
      const t = tell(p), move = (by) => () => this.#picks("change the order", (list) => { [list[i], list[i + by]] = [list[i + by], list[i]]; });
      const b = (name, pic, onclick, off) => button("", { kind: "icon small", icon: pic, name: `${name} ${t.name}, ${t.game}`, disabled: off, onclick });
      return el(`div.picked${t.there ? "" : ".off"}`, {}, el("span.words", {}, el("b", {}, t.name), el("small", {}, t.game)), el("b", {}, t.value), b("Move up", "up", move(-1), !i), b("Move down", "down", move(1), i === picks.length - 1), b("Remove", "close", () => this.#picks("remove from the card", (list) => { list.splice(i, 1); }), false));
    }));
    this.rest.replaceChildren(...[{ key: ALL }, ...racer.games].flatMap((g) => {
      const more = all.filter((a) => a.game === g.key && !picks.some(same(a)));
      return more.length ? [g.key === ALL ? heading("All games together", "They change with your games") : heading(registry.title(g), g.platform), ...more.map((a) => { const t = tell(a); return el("button.part.pickable", { type: "button", disabled: full, onclick: () => this.#picks("add to the card", (list) => { list.push(a); }) }, icon("plus"), el("span", {}, t.name), el("b", {}, t.value)); })] : [];
    })); });
  }
}

/** Everything about the person that no single game knows. */
export class PersonPage extends Sheet {
  constructor(store, actions) {
    super("More about the driver", actions);
    this.store = store;
    const { registry } = store, { limits } = registry, say = actions.say, undo = this.undo = (again) => (again ? store.redo() : store.undo()), left = () => store.settle();
    this.alias = textBox("Gamertag or online name", limits.alias, { hint: "For example SpeedyLily", say, undo, left, set: (v) => store.changeGames("edit gamertag", (r) => { r.alias = v; }, "alias") });
    this.platforms = el("div"); this.disciplines = el("div"); this.wins = el("div.lines"); this.custom = el("div.lines");
    this.sheet.append(el("p.help", {}, "This is saved with the profile and seen in “All games together”. Name, team, picture and biography are in the Driver panel."),
      heading("Gamertag or online name"), this.alias.box, heading("Platforms"), this.platforms, heading("Favorite disciplines"), this.disciplines,
      heading("Accomplishments", "Whatever the game"), this.wins, adder(["Accomplishment"], [limits.line], ["For example Won a league with friends"], say, (t) => this.#add("accomplishments", t)),
      heading("Anything else"), this.custom, adder(["Title", "Text"], [limits.label, limits.line], ["For example Wheel", "Text"], say, (label, text) => this.#add("custom", { label, text })));
    this.max = limits.lines;
    this.update();
  }
  /** A line that was emptied goes away when it is left. */
  #left(what, i) {
    const { store } = this, line = store.racer[what][i];
    if (line !== undefined && !(typeof line === "string" ? line : line.label + line.text).trim()) store.changeGames("edit a line", (r) => { r[what].splice(i, 1); }, `${what}-${i}-0`);
    store.settle();
  }
  #add(list, item) {
    if (this.store.racer[list].length >= this.max) { this.actions.say({ text: `${this.max} lines at most.`, bad: true, brief: true }); return false; }
    this.store.changeGames("add a line", (r) => { r[list].push(item); });
  }

  update() {
    const { store, undo, actions: { say } } = this, { racer, registry } = store, { limits } = registry, toggle = (what) => (x) => store.changeGames(`change ${what}`, (r) => { r[what] = r[what].includes(x) ? r[what].filter((y) => y !== x) : [...r[what], x]; });
    this.alias.set(racer.alias);
    for (const what of ["platforms", "disciplines"]) {
      const now = racer[what].join("|");
      if (this[`${what}Now`] === now) continue;
      this[`${what}Now`] = now;
      redraw(this[what], () => this[what].replaceChildren(chips(what, [...new Set([...registry[what], ...racer[what]])], racer[what], toggle(what))));
    }
    // typing in a line changes that line and nothing else, so its box must stay
    const lines = (what, box, sizes, names, parts) => {
      const count = racer[what].length;
      if (box.childElementCount !== count) redraw(box, () => box.replaceChildren(...racer[what].map((_, i) => {
        const made = sizes.map((max, n) => textBox(names[n], max, { say, undo, left: () => this.#left(what, i), set: (v) => store.changeGames("edit a line", (r) => { parts[n].put(r[what], i, v); }, `${what}-${i}-${n}`) }));
        return Object.assign(el(`div.adder${sizes.length > 1 ? ".two" : ""}`, {}, made.map((m) => m.box), new Twice(`Remove line ${i + 1}`, () => store.changeGames("remove a line", (r) => { r[what].splice(i, 1); }), { pic: "close" }).root), { made });
      })));
      [...box.children].forEach((e, i) => e.made.forEach((m, n) => m.set(parts[n].get(racer[what][i]))));
    };
    lines("accomplishments", this.wins, [limits.line], ["Accomplishment"], [{ get: (x) => x, put: (list, i, v) => { list[i] = v; } }]);
    lines("custom", this.custom, [limits.label, limits.line], ["Title", "Text"], ["label", "text"].map((k) => ({ get: (x) => x[k], put: (list, i, v) => { list[i][k] = v; } })));
  }
}
