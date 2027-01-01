// The export block with its message line, and the questions that must be answered before anything else.
import { plan } from "../card/export.js";
import { button } from "./controls.js";
import { el, icon, write } from "./dom.js";

const STAYS = 15000, FLOATS = 7000, BRIEF = 4000;

export class Finish {
  #timer = 0;
  constructor(actions) {
    this.name = el("b"); this.size = el("small"); this.note = el("div.message", { role: "status", "aria-live": "polite", hidden: true, onpointerenter: () => clearTimeout(this.#timer), onpointerleave: () => this.#fadeLater() });
    this.export = button("Export PNG", { kind: "primary", icon: "export", title: "Export PNG (Ctrl+E)", onclick: () => actions.exportPng(false) });
    this.both = button("Export both sides", { title: "Front and back as one PDF for printing", onclick: () => actions.exportPng(true) });
    this.options = button("", { kind: "icon", icon: "options", name: "Print options", title: "Print options: paper, bleed, crop marks", onclick: () => actions.printOptions() });
    this.summary = el("div.summary", {}, this.name, this.size);
    this.root = el("section.finish", { "aria-label": "Export" }, el("div.words", {}, this.summary, this.note), el("div.buttons", {}, this.options, this.both, this.export));
  }
  /** Names what Export PNG will save. */
  show(pose) {
    const { name, size } = plan(pose);
    write(this.name, name); write(this.size, `${size[0]} × ${size[1]} pixels`);
    this.both.hidden = this.options.hidden = !pose.trading;
  }
  busy(on) {
    this.root.classList.toggle("busy", on);
    this.export.disabled = this.both.disabled = on;
    write(this.export.lastChild, on ? "Exporting…" : "Export PNG");
  }
  /** { text, bad, good, brief, action: { label, run } }. Errors stay until closed. */
  say({ text, bad, good, brief, action }) {
    clearTimeout(this.#timer);
    this.now = { bad, brief };
    this.note.className = `message${bad ? " bad" : good ? " good" : ""}${this.covered ? " over" : ""}`;
    this.note.replaceChildren(icon(bad ? "warning" : good ? "check" : "info"), el("span", {}, text), action ? button(action.label, { kind: "quiet", onclick: () => { this.quiet(); action.run(); } }) : "", button("", { kind: "icon small", icon: "close", name: "Close message", onclick: () => this.quiet() }));
    this.note.hidden = false;
    this.fit();
    this.#fadeLater();
  }
  /** A message takes the place of the card's name. In the narrow block one that needs more than a line floats above it instead, so that the buttons never move. While a list covers the block, every message lies at the foot of the list. */
  fit(covered = this.covered) {
    this.covered = covered;
    this.note.classList.toggle("over", !!covered);
    // the last button of a list can still be scrolled to above a message
    document.documentElement.classList.toggle("told", !!covered && !this.note.hidden);
    if (this.note.hidden) return;
    this.note.classList.remove("floats"); this.summary.hidden = true;
    const text = this.note.querySelector("span"), floats = this.root.classList.contains("stacked") && (covered || text.offsetHeight > 2 * parseFloat(getComputedStyle(text).fontSize));
    this.note.classList.toggle("floats", floats); this.summary.hidden = !floats;
  }
  #fadeLater() {
    if (this.note.hidden || (this.now.bad && !this.now.brief)) return;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => { this.note.classList.add("leaving"); this.#timer = setTimeout(() => this.quiet(), 1000); }, this.now.brief ? BRIEF : this.note.classList.contains("floats") ? FLOATS : STAYS);
  }
  quiet() { clearTimeout(this.#timer); this.note.hidden = true; this.summary.hidden = false; this.fit(); }
}

/** A question over the whole window. Resolves to the value of the button, or of one of the `choices`, rows of { label, note, value, on, pic }; Escape is the last button, or `escape`. It goes away unanswered when the promise `until` is done. */
export function question({ title, text = [], list, choices = [], buttons, note, small, until, escape = buttons.at(-1).value }) {
  return new Promise((answer) => {
    const close = (v) => { box.close(); box.remove(); answer(v); }, done = (v) => { question.asked = true; close(v); };
    const box = el("dialog.question", { "aria-labelledby": "question-title" }, el("h2", { id: "question-title" }, title), text.map((t) => el("p", {}, t)), list && el("ul", {}, list.map((t) => el("li", {}, t))),
      choices.length > 0 && el("div.ways.choices", {}, choices.map((c) => el(`button.row${c.on ? ".on" : ""}`, { type: "button", onclick: () => done(c.value) }, c.pic, el("span.words", {}, el("b", {}, c.label), c.note && el("span", {}, c.note)), icon(c.on ? "check" : "next")))),
      note && el("p.note", { role: "alert" }, note), buttons.length > 0 && el("div.buttons", {}, buttons.map((b, i) => button(b.label, { kind: i || choices.length ? "" : "primary", onclick: () => done(b.value) }))), small && el("small", {}, small));
    box.addEventListener("cancel", (e) => { e.preventDefault(); done(escape); });
    // one that went away by itself asked nobody anything
    const gone = () => close(null);
    until?.then(gone, gone);
    document.body.append(box);
    box.showModal();
    box.querySelector(".choices button, .buttons button").focus({ focusVisible: false });
  });
}
