// The colour picker: a field for strength and brightness, a bar for the hue. It opens under the swatches.
import { css, fromHsv, hex, parse, toHsv } from "../core/colour.js";
import { button } from "./controls.js";
import { el } from "./dom.js";

const hold = (v) => Math.min(1, Math.max(0, v));

export class ColourPicker {
  /** `change(hex)` runs while choosing, `done()` after each drag, `closed()` when it goes away. */
  constructor({ change, done, closed }) {
    Object.assign(this, { change, done, closed });
    this.dot = el("i.dot"); this.mark = el("i.mark");
    this.field = el("div.field2d", { tabIndex: 0, role: "slider", "aria-label": "Strength and brightness. Use the arrow keys." }, this.dot);
    this.hues = el("div.hues", { tabIndex: 0, role: "slider", "aria-label": "Hue", "aria-valuemin": 0, "aria-valuemax": 360 }, this.mark);
    this.old = el("button.old", { type: "button", title: "Back to the color before", onclick: () => { this.set(this.first); this.change(this.first); this.done(); } });
    this.now = el("i.now");
    this.root = el("div.flyout", { role: "dialog", "aria-label": "Choose a color", hidden: true }, this.field, this.hues, el("div.compare", {}, this.old, this.now, button("Done", { onclick: () => this.close() })));
    this.#drag(this.field, (x, y) => { this.s = x; this.v = 1 - y; });
    this.#drag(this.hues, (x) => { this.h = Math.min(359.9, x * 360); });
    this.#arrows(this.field, (dx, dy, k) => { this.s = hold(this.s + dx * k); this.v = hold(this.v - dy * k); });
    this.#arrows(this.hues, (dx, dy, k) => { this.h = (this.h + (dx - dy) * k * 360 + 360) % 360; });
    this.root.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); this.close(true); } });
    // only a finished click closes it: closing moves everything below, and the click must still land where it was aimed
    let dragged = false;
    this.root.addEventListener("pointerdown", () => { dragged = true; });
    this.outside = (e) => { if (!dragged && !this.root.contains(e.target) && !this.anchor.contains(e.target)) this.close(); dragged = false; };
  }

  #drag(e, move) {
    let on = false;
    const at = (ev) => { const r = e.getBoundingClientRect(); move(hold((ev.clientX - r.left) / r.width), hold((ev.clientY - r.top) / r.height)); this.#picked(); };
    e.addEventListener("pointerdown", (ev) => { if (ev.button) return; on = true; e.setPointerCapture(ev.pointerId); at(ev); });
    e.addEventListener("pointermove", (ev) => { if (on) at(ev); });
    const end = () => { if (on) { on = false; this.done(); } };
    e.addEventListener("pointerup", end); e.addEventListener("pointercancel", end);
  }
  #arrows(e, move) {
    e.addEventListener("keydown", (ev) => {
      const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[ev.key];
      if (!d) return;
      ev.preventDefault(); move(...d, ev.shiftKey ? 0.1 : 0.01); this.#picked();
    });
    e.addEventListener("keyup", () => this.done());
  }

  #picked() { this.value = hex(fromHsv(this.h, this.s, this.v)); this.#draw(); this.change(this.value); }
  #draw() {
    this.field.style.setProperty("--hue", css(fromHsv(this.h, 1, 1)));
    Object.assign(this.dot.style, { left: `${this.s * 100}%`, top: `${(1 - this.v) * 100}%`, background: this.value });
    this.mark.style.left = `${this.h / 3.6}%`;
    this.now.style.background = this.value;
    this.hues.setAttribute("aria-valuenow", Math.round(this.h));
    this.field.setAttribute("aria-valuetext", this.value);
  }

  /** Follows a colour that was changed elsewhere, but keeps the hue of greys. */
  set(value) {
    const c = parse(value);
    if (!c || hex(c) === this.value) return;
    const [h, s, v] = toHsv(c);
    this.h = s ? h : this.h ?? 0; this.s = s; this.v = v; this.value = hex(c);
    this.#draw();
  }

  open(value, anchor) {
    this.anchor = anchor; this.value = null; this.h = 0;
    this.set(value);
    this.first = this.value; this.old.style.background = this.first;
    this.root.hidden = false;
    document.addEventListener("click", this.outside, true);
    this.field.focus({ preventScroll: true });
  }
  close(back) {
    if (this.root.hidden) return;
    this.root.hidden = true;
    document.removeEventListener("click", this.outside, true);
    if (back) this.anchor.focus();
    this.closed();
  }
}
