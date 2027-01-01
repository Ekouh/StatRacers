// The Design panel: colours, glow, background and lettering.
import { hex, parse } from "../core/colour.js";
import { glowAgain } from "../core/rules.js";
import { button, NumberBox, Slider, Switch, TextField } from "./controls.js";
import { el, icon, shake, write } from "./dom.js";
import { putGlow } from "./glowmode.js";
import { ColourPicker } from "./picker.js";
import { Panel, Section } from "./panels.js";

const COLOURS = [["primary", "Primary"], ["secondary", "Secondary"], ["glowColour", "Glow"]];
const LOOK = ["primary", "secondary", "glowColour", "glow", "glowX", "glowY", "background", "italic"];
/** Colour of the glow: its own, or the primary colour. */
const shownColour = (p, id) => (id === "glowColour" ? p.glowColour || p.primary : p[id]);

export class Design {
  #refresh = []; #lastGlow = 50;

  constructor(store, art, actions) {
    Object.assign(this, { store, art, actions });
    this.panel = new Panel("Design", [this.#colours(), this.#glow(), this.#background(), this.#lettering()], this.#reset());
    this.root = this.panel.root;
    store.watch((_, why) => { if (why === "replaced") this.picker.close(); for (const f of this.#refresh) f(store.profile); });
  }

  #settle = () => this.store.settle();
  #undo = (again) => (again ? this.store.redo() : this.store.undo());

  #colours() {
    const { store, actions } = this, dots = el("span.dots", { "aria-hidden": "true" });
    this.picker = new ColourPicker({ change: (v) => this.#set(this.picking, v), done: this.#settle, closed: () => { this.#settle(); this.picking = null; for (const f of this.#refresh) f(store.profile); } });
    const columns = COLOURS.map(([id, name]) => {
      const swatch = el("button.swatch", { type: "button", "aria-label": `${name} color`, "aria-haspopup": "dialog", title: `Choose the ${name.toLowerCase()} color`, onclick: () => {
        if (this.picking === id) return this.picker.close();
        this.picker.close(); this.picking = id; this.panel.touch(section); this.picker.open(shownColour(store.profile, id), swatch);
        for (const f of this.#refresh) f(store.profile);
      } }, id === "glowColour" && icon("link"));
      const text = new TextField(name, { max: 7, allowed: /[#0-9a-fA-F]/ }, {
        // the card keeps its last colour until the new one is complete
        changed: (v) => { if (/^#?[0-9a-f]{6}$/i.test(v.trim())) this.#set(id, hex(parse(v))); },
        refused: () => actions.say({ text: "Use 6 letters or numbers, like #FF7B00.", bad: true, brief: true }), undo: this.#undo, focus: () => {},
        blur: () => {
          const v = text.box.value.trim(), c = parse(v);
          if (c) this.#set(id, hex(c));
          else if (!v && id === "glowColour") this.#set(id, "");
          else { shake(text.root); actions.say({ text: "Use 6 letters or numbers, like #FF7B00.", bad: true, brief: true }); }
          this.#settle();
          text.box.value = shownColour(store.profile, id);
        },
      }, { kind: "hex" });
      this.#refresh.push((p) => {
        const c = parse(shownColour(p, id));
        swatch.style.setProperty("--colour", c ? hex(c) : "#A0A0A0");
        swatch.classList.toggle("on", this.picking === id);
        swatch.setAttribute("aria-expanded", this.picking === id);
        if (id === "glowColour") swatch.classList.toggle("linked", !p.glowColour);
        if (document.activeElement !== text.box) text.set(shownColour(p, id));
        if (this.picking === id) this.picker.set(shownColour(p, id));
      });
      dots.append(el("i"));
      return el("div.colour", {}, swatch, text.root);
    });
    this.#refresh.push((p) => [...dots.children].forEach((d, i) => d.style.setProperty("--colour", shownColour(p, COLOURS[i][0]))));
    const same = new Switch("Glow color same as primary", (on) => store.change("change glow color", (p) => { p.glowColour = on ? "" : p.primary; }));
    this.#refresh.push((p) => same.set(!p.glowColour));
    const section = new Section("Colors", { open: true, value: dots, body: el("div.colours", {}, columns, this.picker.root, same.root) });
    return section;
  }
  #set(id, value) { if (id) this.store.change("change color", (p) => { p[id] = value; }, `colour-${id}`); }

  #glow() {
    const { store, actions } = this, value = el("span");
    const set = (v) => store.change("change glow", (p) => { p.glow = v; }, "glow");
    const on = new Switch("Show glow", (yes) => { store.change(yes ? "turn glow on" : "turn glow off", (p) => { if (!yes) this.#lastGlow = p.glow; p.glow = yes ? glowAgain(this.#lastGlow) : 0; }); }, "Soft light behind the driver and the names");
    const slider = new Slider("Glow strength", 0, 100, set, this.#settle, { said: (v) => `${v} percent` }), number = new NumberBox("Glow strength, as a number", 0, 100, set, { suffix: "%", undo: this.#undo, wrong: () => actions.say({ text: "Use a number from 0 to 100.", bad: true, brief: true }) });
    number.box.addEventListener("blur", this.#settle);
    const line = el("div.line", {}, el("span", {}, "Strength"), slider.root, number.root);
    // the light can be dragged on the card; meanwhile two sliders show the same place
    const { defaults } = store, moved = (p) => p.glowX !== defaults.glowX || p.glowY !== defaults.glowY;
    const move = button("", { kind: "small-text", icon: "move", onclick: () => { if (!this.moving) this.panel.touch(section); actions.moveGlow(!this.moving); } });
    const word = el("span"), back = button("Reset position", { name: "Reset position of the glow", kind: "small-text", icon: "reset", title: "Back to where the glow stands on a new card", onclick: () => { store.change("reset glow position", (p) => { p.glowX = defaults.glowX; p.glowY = defaults.glowY; }); } });
    move.append(word);
    const place = (label, k, put) => {
      const change = (v) => put(store.profile, v / 100), s = new Slider(`Glow, ${label.toLowerCase()}`, 0, 100, change, this.#settle, { said: (v) => `${v} percent` }), n = new NumberBox(`Glow, ${label.toLowerCase()}, as a number`, 0, 100, change, { suffix: "%", undo: this.#undo });
      n.box.addEventListener("blur", this.#settle);
      this.#refresh.push((p) => { const v = Math.round(p[k] * 100); s.set(v); n.set(v); });
      return el("div.line", { hidden: true }, el("span", {}, label), s.root, n.root);
    };
    const places = [place("Left / right", "glowX", (p, v) => putGlow(store, v, p.glowY)), place("Up / down", "glowY", (p, v) => putGlow(store, p.glowX, v))];
    /** Called when moving begins and ends. */
    this.follow = (on) => { this.moving = on; write(word, on ? "Done" : "Move glow"); move.setAttribute("aria-pressed", on); move.classList.toggle("on", on); for (const e of places) e.hidden = !on; };
    this.follow(false);
    this.#refresh.push((p) => { move.disabled = !p.glow; move.title = p.glow ? "Drag the light to any place on the card" : "Switch the glow on first"; back.disabled = !moved(p); });
    this.#refresh.push((p) => { on.set(p.glow > 0); slider.set(p.glow); number.set(p.glow); write(value, p.glow ? `${p.glow}%` : "Off"); if (p.glow) this.#lastGlow = p.glow; });
    const section = new Section("Glow", { open: true, value, body: el("div", {}, on.root, line, el("div.line.glow-place", {}, el("span", {}, "Position"), el("div.buttons", {}, move, back)), places) });
    return section;
  }

  #background() {
    const { store, art } = this, all = store.catalog.backgrounds, value = el("span");
    const sheets = all.map(() => el("canvas", { width: 124, height: 156 }));
    const tile = (name, picture) => el("button.back-tile", { type: "button", role: "radio", onclick: () => store.change("change background", (p) => { p.background = name; }) }, picture, icon("check"), el("span", {}, name || "Plain"));
    const plain = el("i.plain"), tiles = [tile("", plain), ...all.map((b, i) => tile(b.name, sheets[i]))], names = ["", ...all.map((b) => b.name)];
    const grid = el("div.backs", { role: "radiogroup", "aria-label": "Background", onkeydown: (e) => {
      const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 5, ArrowUp: -5 }[e.key], at = tiles.indexOf(document.activeElement);
      if (!step || at < 0 || !tiles[at + step]) return;
      e.preventDefault(); tiles[at + step].focus(); tiles[at + step].click();
    } }, tiles);
    let tinted;
    this.#refresh.push((p) => {
      // a name the program does not know shows a plain background
      const now = Math.max(0, names.indexOf(p.background));
      write(value, names[now] || "Plain");
      tiles.forEach((t, i) => { t.setAttribute("aria-checked", i === now); t.tabIndex = i === now ? 0 : -1; });
      if (tinted !== p.secondary) { tinted = p.secondary; plain.style.background = shownColour(p, "secondary"); art.previews(sheets, p.secondary); }
    });
    return new Section("Background", { open: true, value, body: grid });
  }

  #lettering() {
    const { store } = this, value = el("span");
    const italic = new Switch("Italic Font", (on) => store.change("change lettering", (p) => { p.italic = on; }), "Slanted letters on both cards");
    this.#refresh.push((p) => { italic.set(p.italic); write(value, p.italic ? "Italic" : "Upright"); });
    return new Section("Lettering", { open: true, value, body: italic.root });
  }

  /** Below all sections, because it belongs to all of them. */
  #reset() {
    const { store, actions } = this, { defaults } = store;
    const reset = button("Reset look", { icon: "reset", title: "Back to the colors, glow, background and lettering StatRacers starts with", onclick: () => {
      store.change("reset look", (p) => { for (const k of LOOK) p[k] = defaults[k]; });
      actions.say({ text: "Back to the default look.", undo: true });
    } });
    this.#refresh.push((p) => { reset.disabled = LOOK.every((k) => p[k] === defaults[k]); });
    return el("div.reset", {}, reset);
  }
}
