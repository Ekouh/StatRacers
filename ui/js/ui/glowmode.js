// Moving the soft light with the mouse or the arrow keys, right on the card.
import { el, icon } from "./dom.js";

const hold = (v) => Math.min(1, Math.max(0, v));
/** Finer than a printed dot, and short in the file. */
const neat = (v) => Math.round(hold(v) * 1000) / 1000;

/** Puts the light somewhere: shares of the card's width and height, so it fits every card. */
export const putGlow = (store, x, y) => store.change("move glow", (p) => { p.glowX = neat(x); p.glowY = neat(y); }, "glow-place");

export class GlowMode {
  constructor(stage, store, finish) {
    this.handle = el("i.light-handle", {}, icon("move"));
    this.root = el("div.lighting", { tabIndex: 0, role: "application", "aria-label": "Move the glow. Arrow keys move it, with Shift faster, Enter finishes." }, this.handle);
    stage.card.append(this.root);
    // pressed beside the handle, the light jumps there; on the handle it does not jump
    let by = null;
    const go = (e) => { const r = this.root.getBoundingClientRect(); putGlow(store, (e.clientX - r.left) / r.width + by[0], (e.clientY - r.top) / r.height + by[1]); };
    this.root.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      store.settle();
      const r = this.root.getBoundingClientRect(), { glowX, glowY } = store.profile;
      by = this.handle.contains(e.target) ? [glowX - (e.clientX - r.left) / r.width, glowY - (e.clientY - r.top) / r.height] : [0, 0];
      this.root.setPointerCapture(e.pointerId); this.root.classList.add("held");
      go(e);
    });
    this.root.addEventListener("pointermove", (e) => { if (by) go(e); });
    const end = () => { if (!by) return; by = null; this.root.classList.remove("held"); store.settle(); };
    this.root.addEventListener("pointerup", end); this.root.addEventListener("pointercancel", end);
    this.root.addEventListener("keydown", (e) => {
      const step = e.shiftKey ? 0.05 : 0.01, d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key], { glowX, glowY } = store.profile;
      if (d) { e.preventDefault(); e.stopPropagation(); putGlow(store, glowX + d[0], glowY + d[1]); }
      if (e.key === "Enter" || e.key === "Escape") { e.preventDefault(); e.stopPropagation(); finish(true); }
    });
    // a click beside the card finishes
    this.outside = (e) => { if (stage.root.contains(e.target) && !this.root.contains(e.target) && !e.target.closest(".views")) finish(false); };
    document.addEventListener("pointerdown", this.outside, true);
    this.unwatch = store.watch(() => { const { glowX, glowY } = store.profile; Object.assign(this.handle.style, { left: `${glowX * 100}%`, top: `${glowY * 100}%` }); });
    this.store = store;
  }
  focus() { this.root.focus({ preventScroll: true, focusVisible: false }); }
  end() { this.unwatch(); document.removeEventListener("pointerdown", this.outside, true); this.root.remove(); this.store.settle(); }
}
