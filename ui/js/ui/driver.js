// The Driver panel: every detail of the person on the card, in the order of the card.
import { levelInk } from "../core/colour.js";
import { briefOf, cardTitle, clearSeason, fields, setCell, traitKey, whyRefused } from "../core/rules.js";
import { button, held, NumberBox, Slider, TextField } from "./controls.js";
import { el, icon, write } from "./dom.js";
import { symbol } from "./pages.js";
import { Panel, Section } from "./panels.js";

const PICTURES = { portrait: "Portrait", logo: "Team logo" };

/** What a closed section shows when nothing was entered. */
const EMPTY = "Empty", NONE = "None yet";

export class Driver {
  #refresh = []; #targets = new Map();

  constructor(store, art, actions) {
    Object.assign(this, { store, art, actions, rules: fields(store.catalog.limits) });
    this.sections = { details: this.#details(), statistics: this.#statistics(), traits: this.#traits(), biography: this.#words("biography", "Biography", 7), quote: this.#words("quote", "Quote", 3), career: this.#career() };
    this.panel = new Panel("Driver", Object.values(this.sections));
    this.root = this.panel.root;
    store.watch((_, why) => this.update(why));
  }

  update() { for (const f of this.#refresh) f(this.store.profile); }

  /** Opens the section of a field; `focus` also puts the cursor there. */
  reveal(id, focus) {
    for (const [, t] of this.#targets) t.e.classList.remove("linked");
    const t = this.#targets.get(id);
    if (!t) return;
    this.panel.show(t.section());
    t.e.classList.add("linked");
    if (focus) { t.e.classList.remove("linked"); (t.focus ?? t.e).focus({ preventScroll: true }); }
  }

  #undo = (again) => (again ? this.store.redo() : this.store.undo());
  #target(id, section, e, focus) { this.#targets.set(id, { section: () => this.sections[section], e, focus }); return e; }

  #field(id, label, section, options) {
    const { store, actions } = this;
    const f = new TextField(label, this.rules[id], {
      changed: (v) => store.change(`edit ${label.toLowerCase()}`, (p) => { p[id] = v; }, id),
      done: () => store.settle(), refused: (why, rule) => actions.say({ text: whyRefused(why, rule), bad: true, brief: true }), undo: this.#undo,
      focus: () => actions.link(id), blur: () => actions.link(null),
    }, options);
    this.#refresh.push((p) => f.set(p[id]));
    this.#target(id, section, f.root, f.box);
    return f.root;
  }

  #details() {
    const { store, art, actions } = this;
    const flag = el("img", { alt: "" }), country = el("span"), nation = el("button.field.pick", { type: "button", onclick: () => actions.pickNationality() }, el("small.label", {}, "Nationality"), el("span.text", {}, flag, country), icon("next"));
    this.#target("nationality", "details", nation);
    this.#refresh.push((p) => {
      const file = art.flags.get(p.nationality), src = file ? `/assets/flags/${file}` : "";
      if (flag.getAttribute("src") !== src) { if (src) flag.src = src; else flag.removeAttribute("src"); }
      flag.hidden = !file;
      write(country, p.nationality || "Choose");
      nation.classList.toggle("empty", !p.nationality);
    });

    const morale = (v) => store.change("change morale", (p) => { p.morale = v; }, "morale"), settle = () => store.settle();
    const slider = new Slider("Morale", 0, 100, morale, settle, { said: (v) => `${v} percent` }), number = new NumberBox("Morale, as a number", 0, 100, morale, { suffix: "%", undo: this.#undo, wrong: () => actions.say({ text: "Use a number from 0 to 100.", bad: true, brief: true }) });
    number.box.addEventListener("blur", settle);
    this.#refresh.push((p) => { slider.set(p.morale); number.set(p.morale); });

    const tile = (what) => {
      const pic = el("span.thumb"), text = el("b"), note = el("small");
      const e = el("button.tile.picture", { type: "button", "data-drop": what, onclick: () => (art[what] ? actions.placePicture(what) : actions.choosePicture(what)) }, pic, el("span", {}, text, note));
      this.#target(what, "details", e);
      let shown;
      this.#refresh.push((p) => {
        const now = art[what], lost = !!p[what] && !now && art.lost.has(what);
        if (shown !== (now ?? lost)) {
          shown = now ?? lost;
          pic.replaceChildren(now ? this.#thumb(now) : icon(lost ? "warning" : "plus"));
        }
        e.classList.toggle("lost", lost);
        write(text, PICTURES[what]);
        write(note, now ? "Move, zoom or replace" : lost ? "Picture not found" : "Add a picture");
      });
      return e;
    };
    return new Section("Driver details", { open: true, value: this.#value((p) => [p.name, p.number].filter(Boolean).join(", ") || EMPTY), body: el("div.details", {},
      this.#field("number", "Number", "details", { kind: "short" }), this.#field("name", "Name", "details"), this.#field("team", "Team", "details"), nation, this.#field("age", "Age", "details", { kind: "short" }),
      this.#target("morale", "details", el("div.line.morale", {}, el("span", {}, "Morale"), slider.root, number.root), slider.box), el("div.pair", {}, tile("portrait"), tile("logo"))) });
  }

  #thumb({ picture, width, height }) {
    const k = Math.min(1, 96 / Math.max(width, height)), c = el("canvas", { width: Math.max(1, Math.round(width * k)), height: Math.max(1, Math.round(height * k)) }), q = c.getContext("2d");
    q.imageSmoothingQuality = "high";
    q.drawImage(picture, 0, 0, c.width, c.height);
    return c;
  }

  #value(text) {
    const e = el("span");
    this.#refresh.push((p) => { const now = text(p); write(e, now); e.classList.toggle("nothing", now === EMPTY || now === NONE); });
    return e;
  }

  #statistics() {
    const { store, actions } = this, settle = () => store.settle(), wrong = () => actions.say({ text: "Use a number from 0 to 20.", bad: true, brief: true });
    const rows = store.catalog.stats.map((stat, i) => {
      const set = (v) => store.change(`change ${stat.name}`, (p) => { p.level[i] = Math.min(20, Math.max(0, v)); }, `level-${i}`), by = (n) => () => set(store.profile.level[i] + n);
      const slider = new Slider(stat.name, 0, 20, set, settle, { said: (v) => `${v} of 20` }), number = new NumberBox(`${stat.name}, as a number`, 0, 20, set, { undo: this.#undo, wrong });
      number.box.addEventListener("blur", settle);
      const less = held(button("", { kind: "icon small", icon: "minus", name: `${stat.name} down` }), by(-1), settle), more = held(button("", { kind: "icon small", icon: "plus", name: `${stat.name} up` }), by(1), settle);
      this.#refresh.push((p) => { const v = p.level[i]; slider.set(v); number.set(v); slider.box.style.setProperty("--ink", levelInk(v / 20)); less.disabled = v === 0; more.disabled = v === 20; });
      return el("div.stat", {}, symbol(stat.icon), el("span", {}, stat.name), slider.root, less, number.root, more);
    });
    const bars = el("span.bars", { "aria-hidden": "true" }, store.catalog.stats.map(() => el("i")));
    this.#refresh.push((p) => [...bars.children].forEach((b, i) => { b.style.setProperty("--v", p.level[i] / 20); b.style.setProperty("--ink", levelInk(p.level[i] / 20)); }));
    const body = el("div.stats", {}, rows);
    this.#target("statistics", "statistics", body, rows[0].querySelector("input"));
    return new Section("Statistics", { open: true, value: bars, body });
  }

  #traits() {
    const { store, actions } = this, max = store.catalog.maxTraits, list = el("div.traits"), small = el("span.symbols"), known = new Map(store.catalog.traits.map((t) => [t.name, t]));
    let shown;
    this.#refresh.push((p) => {
      const now = JSON.stringify(p.traits);
      if (now === shown) return;
      shown = now;
      const t = (name) => known.get(traitKey(name));
      small.replaceChildren(...(p.traits.length ? p.traits.map((x) => symbol(t(x)?.icon)) : [el("span.nothing", {}, NONE)]));
      const rows = p.traits.map((x, i) => el("div.chosen-trait", {}, el("button.row.trait", { type: "button", title: t(x)?.effect, onclick: () => actions.pickTraits(i) }, symbol(t(x)?.icon), el("span.words", {}, el("b", {}, cardTitle(x, true)), el("span", {}, briefOf(x, t(x))))),
        button("", { kind: "icon small", icon: "close", name: `Remove ${cardTitle(x, true)}`, onclick: () => actions.removeTrait(i) })));
      if (p.traits.length < max) rows.push(button("Add a trait", { kind: "add", icon: "plus", onclick: () => actions.pickTraits(p.traits.length) }), el("p.help", {}, `${p.traits.length} of ${max} chosen`));
      list.replaceChildren(...rows);
    });
    this.#target("traits", "traits", list);
    return new Section("Traits", { open: true, value: small, body: list });
  }

  #words(id, title, lines) {
    return new Section(title, { value: this.#value((p) => p[id].replace(/\s+/g, " ") || EMPTY), body: el("div", {}, this.#field(id, title, id, { lines, kind: "bare" }), id === "biography" && el("p.help", {}, "Enter finishes. Shift + Enter starts a new line.")) });
  }

  #career() {
    const { store, actions } = this, { careerRows } = store.catalog, names = ["Season", "Team", "Championship", "Position", "Points"];
    const count = (p) => p.career.filter((r) => r.some(Boolean)).length;
    const rows = Array.from({ length: careerRows }, (_, y) => {
      const boxes = names.map((name, x) => {
        const f = new TextField(name, this.rules.career(x), {
          changed: (v) => store.change("edit career history", (p) => setCell(p.career, y, x, v), `career-${y}-${x}`),
          done: () => store.settle(), refused: (why, rule) => actions.say({ text: whyRefused(why, rule), bad: true, brief: true }), undo: this.#undo,
          focus: () => actions.link(`career-${y}`), blur: () => actions.link(null),
        });
        this.#refresh.push((p) => f.set(p.career[y]?.[x] ?? ""));
        return f.root;
      });
      const clear = button("Clear", { kind: "quiet", name: `Clear season ${y + 1}`, onclick: () => store.change("clear season", (p) => clearSeason(p.career, y)) });
      this.#refresh.push((p) => { clear.disabled = !p.career[y]?.some(Boolean); });
      const e = el("fieldset.season", {}, el("legend", {}, `Season ${y + 1}`), clear, boxes);
      if (!y) this.#target("career", "career", e, boxes[0].querySelector("input"));
      return e;
    });
    const more = el("p.help", { hidden: true });
    this.#refresh.push((p) => { const n = p.career.length - careerRows; more.hidden = n <= 0; write(more, `${n} more in this profile. The card shows the first ${careerRows}; the rest is kept.`); });
    return new Section("Career history", { value: this.#value((p) => { const n = count(p); return n ? `${n} season${n > 1 ? "s" : ""}` : NONE; }), body: el("div.career", {}, rows, more) });
  }
}
