// The controls everything else is built from. Each has `root` and, where it shows a value, `set(value)`.
import { el, icon, write } from "./dom.js";
import { limit } from "./typing.js";

export function button(label, { name, kind = "", icon: pic, title, onclick, ...more } = {}) {
  return el(`button.button${kind && "." + kind.replaceAll(" ", ".")}`, { type: "button", onclick, title, "aria-label": name ?? (label ? null : title), ...more }, pic && icon(pic), label && el("span", {}, label));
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
  #fill(v) { this.box.style.setProperty("--fill", (v - this.min) / (this.max - this.min)); this.box.setAttribute("aria-valuetext", this.said(v)); }
  range(min, max) { if (this.max !== max || this.min !== min) { Object.assign(this, { min, max }); Object.assign(this.box, { min, max }); } }
  set(v) { if (this.box.valueAsNumber !== v) this.box.value = v; this.#fill(v); }
}

/** A number typed directly. What cannot be used is put right when the box is left. */
export class NumberBox {
  constructor(name, min, max, change, { suffix = "", undo, wrong } = {}) {
    Object.assign(this, { min, max, suffix });
    const digits = Math.max(String(min).length, String(max).length);
    this.box = el("input.number", { type: "text", inputMode: "numeric", "aria-label": name, spellcheck: false, autocomplete: "off" });
    this.root = this.box;
    this.typing = limit(this.box, { max: digits + 1, allowed: min < 0 ? /[-0-9]/ : /[0-9]/ }, {
      changed: (t) => { const v = Number.parseInt(t, 10); if (v >= this.min && v <= this.max) { this.value = v; change(v); } },
      refused: wrong, finish: () => this.box.blur(), undo: (again) => undo?.(again),
    });
    this.box.addEventListener("focus", () => { this.box.value = String(this.value); this.box.select(); });
    this.box.addEventListener("blur", () => {
      const v = Number.parseInt(this.box.value, 10);
      if (Number.isFinite(v) && (v < this.min || v > this.max)) { wrong?.(this); change(this.#hold(v)); }
      this.show();
    });
    this.box.addEventListener("keydown", (e) => {
      const step = { ArrowUp: 1, ArrowDown: -1 }[e.key];
      if (step) { e.preventDefault(); change(this.#hold(this.value + step)); this.box.value = String(this.value); this.box.select(); }
      if (e.key === "Escape") { e.stopPropagation(); this.box.blur(); }
    });
  }
  #hold(v) { return Math.min(this.max, Math.max(this.min, v)); }
  range(min, max) { Object.assign(this, { min, max }); }
  show() { this.box.value = `${this.value}${this.suffix}`; }
  set(v) {
    this.value = v;
    if (document.activeElement !== this.box) this.show();
    else if (Number.parseInt(this.box.value, 10) !== v && this.box.value !== "" && this.box.value !== "-") this.box.value = String(v);
  }
}

/** A labelled text box with its limit. `on`: changed, done, refused, undo, focus, blur. */
export class TextField {
  constructor(label, rule, on, { lines = 0, hint = "", kind = "" } = {}) {
    this.rule = rule;
    this.box = el(lines ? "textarea" : "input", { rows: lines || null, type: lines ? null : "text", placeholder: hint, spellcheck: false, autocomplete: "off" });
    this.count = el("small.count", { "aria-hidden": "true" });
    this.root = el(`label.field${lines ? ".tall" : ""}${kind && "." + kind}`, {}, el("small.label", {}, label), this.box, this.count);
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

/** Calls `step` at once and, while the button is held, again and again. */
export function held(e, step, done) {
  let timer = 0;
  const stop = () => { if (timer) { clearTimeout(timer); timer = 0; done?.(); } };
  e.addEventListener("pointerdown", (ev) => {
    if (ev.button || e.disabled) return;
    e.setPointerCapture(ev.pointerId);
    step();
    const again = () => { step(); timer = setTimeout(again, 80); };
    timer = setTimeout(again, 400);
  });
  for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) e.addEventListener(end, stop);
  // the keyboard clicks without a pointer
  e.addEventListener("click", (ev) => { if (ev.detail === 0) { step(); done?.(); } });
  return e;
}
