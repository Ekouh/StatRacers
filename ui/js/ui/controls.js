// The controls everything else is built from. Each has `root` and, where it shows a value, `set(value)`.
import { announce, el, icon, write } from "./dom.js";
import { limit } from "./typing.js";

export function button(label, { name, kind = "", icon: pic, title, onclick, ...more } = {}) {
  return el(`button.button${kind && "." + kind.replaceAll(" ", ".")}`, { type: "button", onclick, title, "aria-label": name ?? (label ? null : title), ...more }, pic && icon(pic), label && el("span", {}, label));
}

/** How long a button waits for its second click, and how soon after the first one a second click is only a nervous finger. */
const WAITS = 3500, NERVOUS = 500;
let armed = null;
// a click anywhere else means: no
window.addEventListener("pointerdown", (e) => { if (armed && !armed.root.contains(e.target)) armed.rest(); }, true);

/**
 * A quiet button that removes or clears something with its second click. The first one turns it into a red X; without a
 * second click it goes back by itself. Only one at a time can be waiting.
 */
export class Twice {
  constructor(what, go, { pic = "remove", kind = "icon small", label = "", again = "Click again to remove", ...more } = {}) {
    Object.assign(this, { go, label, again });
    this.root = button("", { kind: `${kind} twice`, onclick: () => this.#click(), onblur: () => this.rest(), onkeydown: (e) => { if (e.repeat && e.key === "Enter") e.preventDefault(); else if (e.key === "Escape" && armed === this) { e.preventDefault(); e.stopPropagation(); this.rest(); } }, ...more });
    this.root.append(el("span.signs", {}, icon(pic), icon("close")), ...(label ? [this.text = el("span", {}, label)] : []));
    this.name(what);
  }
  /** What the second click does, such as "Remove Need for Speed Heat". */
  name(what) { this.what = what; this.#say(armed === this); }
  #say(on) { const t = on ? `${this.what}? Click again` : this.what; this.root.title = t; this.root.setAttribute("aria-label", t); if (this.text) write(this.text, on ? this.again : this.label); }
  #click() {
    if (armed !== this) {
      armed?.rest();
      armed = this;
      this.since = performance.now();
      this.timer = setTimeout(() => this.rest(), WAITS);
      this.root.classList.add("armed");
      this.#say(true);
      return announce(`${this.what}? Press again to confirm.`);
    }
    // hammering on it only makes it wait anew
    if (performance.now() - this.since < NERVOUS) { this.since = performance.now(); return; }
    this.rest();
    this.go();
  }
  rest() {
    if (armed !== this) return;
    armed = null;
    clearTimeout(this.timer);
    this.root.classList.remove("armed");
    this.#say(false);
  }
}

/** Two or more choices side by side; an amber pill slides to the chosen one. */
export class Segmented {
  constructor(name, options, choose) {
    this.values = options.map((o) => o.value);
    this.parts = options.map((o) => el("button", { type: "button", role: "radio", title: o.title, onclick: () => choose(o.value) }, o.label));
    this.root = el("div.segmented", { role: "radiogroup", "aria-label": name, style: { "--n": options.length } }, el("i.pill"), this.parts);
    this.root.addEventListener("keydown", (e) => {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (!step) return;
      e.preventDefault(); e.stopPropagation();
      const next = (this.values.indexOf(this.value) + step + this.values.length) % this.values.length;
      choose(this.values[next]);
      this.parts[next].focus();
    });
  }
  set(value, off = false) {
    this.value = value;
    const at = this.values.indexOf(value);
    this.root.style.setProperty("--at", at);
    this.root.classList.toggle("off", off);
    this.parts.forEach((p, i) => { p.setAttribute("aria-checked", i === at); p.tabIndex = i === at ? 0 : -1; p.disabled = off; });
  }
}

/** On or off; the whole row reacts. */
export class Switch {
  constructor(label, change, hint) {
    this.root = el("button.switch", { type: "button", role: "switch", onclick: () => change(!this.value) }, el("span.words", {}, el("span", {}, label), hint && el("small", {}, hint)), el("i.track", {}, el("i.knob")));
  }
  set(value) { this.value = value; this.root.setAttribute("aria-checked", value); }
}

export class Slider {
  /** `said(value)` is how a screen reader says it. */
  constructor(name, min, max, change, done, { step = 1, said = String } = {}) {
    Object.assign(this, { min, max, said });
    this.root = this.box = el("input.slider", { type: "range", min, max, step, "aria-label": name, oninput: () => { this.#fill(this.box.valueAsNumber); change(this.box.valueAsNumber); }, onchange: done });
  }
  #fill(v) { this.box.classList.remove("blank"); this.box.style.setProperty("--fill", (v - this.min) / (this.max - this.min)); this.box.setAttribute("aria-valuetext", this.said(v)); }
  range(min, max) { if (this.max !== max || this.min !== min) { Object.assign(this, { min, max }); Object.assign(this.box, { min, max }); } }
  /** Without a value (null) it rests at the start. */
  set(v) { if (this.box.valueAsNumber !== (v ?? this.min)) this.box.value = v ?? this.min; this.#fill(v ?? this.min); if (v == null) { this.box.classList.add("blank"); this.box.setAttribute("aria-valuetext", this.said(null)); } }
}

/** A number typed directly. What cannot be used is put right when the box is left. With `clear` the number may also be missing (null): an emptied box takes it away. */
export class NumberBox {
  constructor(name, min, max, change, { suffix = "", undo, wrong, clear } = {}) {
    Object.assign(this, { min, max, suffix });
    const digits = Math.max(String(min).length, String(max).length);
    this.box = el("input.number", { type: "text", inputMode: "numeric", placeholder: clear && "–", "aria-label": name, spellcheck: false, autocomplete: "off" });
    this.root = this.box;
    this.typing = limit(this.box, { max: digits + 1, allowed: min < 0 ? /[-0-9]/ : /[0-9]/ }, {
      changed: (t) => { const v = Number.parseInt(t, 10); if (v >= this.min && v <= this.max) { this.value = v; change(v); } else if (clear && !t && this.value !== null) { this.value = null; clear(); } },
      refused: wrong, finish: () => this.box.blur(), undo: (again) => undo?.(again),
    });
    this.box.addEventListener("focus", () => { this.box.value = this.#words(); this.box.select(); });
    this.box.addEventListener("blur", () => {
      const v = Number.parseInt(this.box.value, 10);
      if (Number.isFinite(v) && (v < this.min || v > this.max)) { wrong?.(this); change(this.#hold(v)); }
      this.show();
    });
    this.box.addEventListener("keydown", (e) => {
      const step = { ArrowUp: 1, ArrowDown: -1 }[e.key];
      if (step) { e.preventDefault(); if (this.value === null && step < 0) return; change(this.#hold((this.value ?? this.min) + step * (e.shiftKey ? 10 : 1))); this.box.value = this.#words(); this.box.select(); }
      if (e.key === "Escape") { e.stopPropagation(); this.box.blur(); }
    });
  }
  #hold(v) { return Math.min(this.max, Math.max(this.min, v)); }
  range(min, max) { Object.assign(this, { min, max }); }
  #words() { return this.value === null ? "" : String(this.value); }
  show() { this.box.value = this.value === null ? "" : `${this.value}${this.suffix}`; }
  set(v) {
    this.value = v;
    if (document.activeElement !== this.box) this.show();
    else if (v === null) this.box.value = "";
    else if (Number.parseInt(this.box.value, 10) !== v && this.box.value !== "" && this.box.value !== "-") this.box.value = String(v);
  }
}

/** A labelled text box with its limit. `on`: changed, done, refused, undo, focus, blur; with `clear`, a filled box gets a small X that empties it with its second click. */
export class TextField {
  constructor(label, rule, on, { lines = 0, hint = "", kind = "" } = {}) {
    this.rule = rule;
    this.box = el(lines ? "textarea" : "input", { rows: lines || null, type: lines ? null : "text", placeholder: hint, spellcheck: false, autocomplete: "off" });
    this.count = el("small.count", { "aria-hidden": "true" });
    // the keyboard empties a box by itself, so the X is no stop of its own
    this.clear = on.clear && new Twice(`Clear ${on.clears ?? label.toLowerCase()}`, () => { on.clear(); this.box.focus({ preventScroll: true }); }, { pic: "close", kind: "icon small clear", tabIndex: -1 });
    this.root = el(`label.field${lines ? ".tall" : ""}${kind && "." + kind}${on.clear ? ".clearable" : ""}`, {}, el("small.label", {}, label), this.box, this.count, this.clear?.root);
    this.typing = limit(this.box, rule, { changed: (v) => { this.#left(); on.changed(v); }, refused: on.refused, finish: () => this.box.blur(), undo: on.undo });
    this.box.addEventListener("focus", () => { this.#left(); on.focus?.(); });
    this.box.addEventListener("blur", () => { on.blur?.(); on.done?.(); });
    this.box.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); this.box.blur(); } });
  }
  #left() {
    const n = [...this.box.value].length;
    write(this.count, `${n}/${this.rule.max}`);
    this.count.classList.toggle("full", n >= this.rule.max);
  }
  set(v) { this.typing.set(v); this.root.classList.toggle("empty", !v); this.#left(); }
}

/** Calls `step(by)` at once and, while the button is held, again and again: first by 1, then in bigger strides. With Shift every stride is 10. */
export function held(e, step, done) {
  let timer = 0;
  const stop = () => { if (timer) { clearTimeout(timer); timer = 0; done?.(); } };
  e.addEventListener("pointerdown", (ev) => {
    if (ev.button || e.disabled) return;
    e.setPointerCapture(ev.pointerId);
    let n = 0;
    const by = () => (ev.shiftKey ? 10 : n > 24 ? 5 : n > 9 ? 2 : 1), again = () => { n++; step(by()); timer = setTimeout(again, 80); };
    step(by());
    timer = setTimeout(again, 400);
  });
  for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) e.addEventListener(end, stop);
  // the keyboard clicks without a pointer
  e.addEventListener("click", (ev) => { if (ev.detail === 0) { step(ev.shiftKey ? 10 : 1); done?.(); } });
  return e;
}
