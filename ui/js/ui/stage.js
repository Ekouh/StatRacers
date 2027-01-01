// The stage: shows the card, fades between the two cards, turns the Trading Card.
import { colour, css, faint } from "../core/colour.js";
import { drawInfo, H as INFO_H, W as INFO_W } from "../card/info.js";
import { Scene } from "../card/scene.js";
import { drawTrading, H as TRADING_H, W as TRADING_W } from "../card/trading.js";
import { button, Segmented } from "./controls.js";
import { calm, el, play } from "./dom.js";
import { Overlay } from "./overlay.js";

/** Half a turn; and how far the card stands turned when 3D is chosen, so the change shows at once. */
const HALF = Math.PI, SWEEP = 0.42, LIFT = -0.1, LIMIT = 0.7;
const smooth = (t) => t * t * (3 - 2 * t);
/** Below this scale the small + and - on the card are too tiny to hit, so a bigger pair appears on the row instead. */
const STEPS = 0.62;

export class Stage {
  #due = false; #busy = false; #turning = 0; #stale = [true, true]; #hinted = false;

  constructor(store, art, actions) {
    Object.assign(this, { store, art, actions, yaw: 0, pitch: 0, back: false, trading: store.view.trading, solid: false });
    this.canvas = el("canvas.flat");
    this.canvas3d = el("canvas.solid", { hidden: true, tabIndex: 0, role: "img", "aria-label": "Trading Card in 3D. Drag or use the arrow keys to turn it." });
    this.overlay = new Overlay(this, store, art, actions);
    this.card = el("div.card", {}, this.canvas, this.overlay.parts);
    this.kind = new Segmented("Card", [{ value: false, label: "Info Card", title: "Info Card (Ctrl+1)" }, { value: true, label: "Trading Card", title: "Trading Card (Ctrl+2)" }], (trading) => store.show({ trading }));
    this.depth = new Segmented("Trading Card view", [{ value: false, label: "2D" }, { value: true, label: "3D" }], (threeD) => store.show({ threeD }));
    this.flipper = button("Flip Sides", { icon: "flip", onclick: () => this.flip() });
    this.hint = el("p.hint", { hidden: true }, "Drag to turn the card, double-click to straighten it");
    this.root = el("section.stage", { "aria-label": "Card" }, el("div.light"), this.canvas3d, this.card, this.overlay.layer, this.hint,
      el("div.views.left", {}, this.depth.root, this.flipper), el("div.views.right", {}, this.kind.root));
    this.#listen();
    store.watch(() => this.update());
  }

  get pose() { return { trading: this.store.view.trading, threeD: this.store.view.trading && this.store.view.threeD, back: this.back, yaw: this.yaw, pitch: this.pitch }; }

  /** Puts the card where the layout says. */
  place({ stage, card, mode }) {
    Object.assign(this, { room: stage, box: card, strip: mode === "D" ? 44 : 0 });
    /** Screen pixels for one unit of the Info Card and of the Trading Card. */
    this.scales = { info: card.w / INFO_W, trading: card.h / TRADING_H };
    const h = stage.h - this.strip;
    this.#size(this.canvas3d, stage.w, h);
    this.canvas3d.style.height = `${h}px`;
    this.overlay.place(this.scales);
    this.#frame();
    this.redraw();
  }

  /** Both cards are equally tall; the Trading Card is a little narrower. */
  #frame() {
    const { box } = this, w = this.trading ? Math.round(TRADING_W * this.scales.trading) : box.w;
    for (const [n, v] of Object.entries({ left: box.x + Math.round((box.w - w) / 2), top: box.y, width: w, height: box.h })) this.card.style[n] = `${v}px`;
    this.#size(this.canvas, w, box.h);
  }

  #size(canvas, w, h) {
    const [a, b] = [w, h].map((v) => Math.round(v * window.devicePixelRatio));
    if (canvas.width !== a || canvas.height !== b) { canvas.width = a; canvas.height = b; }
  }

  update() {
    const { view, profile } = this.store, aura = colour(profile.glowColour || profile.primary);
    this.kind.set(view.trading);
    this.depth.set(view.threeD, !view.trading);
    this.flipper.disabled = !view.trading;
    const why = view.trading ? "" : "Only for the Trading Card";
    this.depth.root.title = why || "2D or 3D (Ctrl+3)"; this.flipper.title = why || "Flip Sides (Ctrl+4)";
    this.root.style.setProperty("--aura", css(faint(aura, 0.16 * (profile.glow / 50))));
    this.overlay.update();
    this.redraw();
    this.#follow();
  }

  redraw() {
    this.#stale = [true, true];
    if (this.#due) return;
    this.#due = true;
    requestAnimationFrame(() => { this.#due = false; this.#paint(); });
  }

  #paint() {
    if (!this.box) return;
    if (this.solid) return this.#paintSolid();
    const { canvas, art, store: { profile } } = this, c = canvas.getContext("2d", { alpha: false }), [w, h] = this.trading ? [TRADING_W, TRADING_H] : [INFO_W, INFO_H], k = canvas.width / w;
    c.setTransform(k, 0, 0, canvas.height / h, 0, 0);
    if (this.trading) drawTrading(c, profile, art, { back: this.back, scale: k, screen: true, games: this.store.onCard(true) });
    else drawInfo(c, profile, art, { screen: this.scales.info >= STEPS, hide: this.overlay.hidden, games: this.store.onCard(false) });
    this.card.dataset.painted = "";
  }

  #paintSolid() {
    const dots = window.devicePixelRatio, h = this.box.h * dots, now = Math.cos(this.yaw) < 0 ? 1 : 0;
    if (this.#stale[now]) {
      this.#stale[now] = false;
      const k = Math.min(2, (h * 1.15) / 1050), sheet = this.sheet ??= document.createElement("canvas");
      Object.assign(sheet, { width: Math.round(750 * k), height: Math.round(1050 * k) });
      const c = sheet.getContext("2d", { alpha: false });
      c.scale(sheet.width / 750, sheet.height / 1050);
      drawTrading(c, this.store.profile, this.art, { back: !!now, scale: k, screen: true, games: this.store.onCard(true) });
      this.scene.print(now, sheet);
    }
    this.scene.draw(this.yaw, this.pitch, h, [this.canvas3d.width - 16 * dots, this.canvas3d.height - 16 * dots]);
  }

  // ---- changing what is shown

  /** Brings what is on the stage in line with what was chosen, one change at a time. */
  async #follow() {
    if (this.#busy) return;
    const wanted = () => { const { trading, threeD } = this.store.view; return this.trading === trading && this.solid === (trading && threeD) ? null : { trading, threeD }; };
    if (!wanted()) return;
    this.#busy = true;
    try {
      for (let view; (view = wanted());) {
        this.overlay.close();
        if (this.trading !== view.trading) await this.#swap(view); else await this.#depth(view.threeD);
      }
    } finally { this.#busy = false; this.overlay.update(); this.actions.posed(); }
  }

  async #swap(view) {
    const out = this.solid ? this.canvas3d : this.card;
    this.root.classList.add("changing");
    await play(out, { opacity: [1, 0] }, 250);
    this.trading = view.trading;
    this.#frame();
    this.#showSolid(view.trading && view.threeD);
    if (this.solid) { this.yaw = (this.back ? HALF : 0) + SWEEP; this.pitch = LIFT; }
    this.overlay.update(); this.actions.posed();
    this.#paint();
    const into = this.solid ? this.canvas3d : this.card;
    out.getAnimations().forEach((a) => a.cancel());
    await play(into, { opacity: [0, 1] }, 250);
    into.getAnimations().forEach((a) => a.cancel());
    this.root.classList.remove("changing");
    if (this.solid) this.#explain();
  }

  #showSolid(on) {
    if (on && !this.scene) {
      try { this.scene = new Scene(this.canvas3d); this.scene.restored = () => this.redraw(); }
      catch (e) { this.actions.say({ text: e.message, bad: true }); this.store.view.threeD = false; on = false; }
    }
    this.solid = on;
    if (!on) this.hint.hidden = true;
    this.#stale = [true, true];
    this.canvas3d.hidden = !on; this.card.hidden = on;
  }

  async #depth(on) {
    if (on) {
      this.yaw = this.back ? HALF : 0; this.pitch = 0;
      this.#showSolid(true);
      if (!this.solid) return;
      this.#paint();
      this.#explain();
      await this.#turn(this.yaw + SWEEP, LIFT, 450);
    } else {
      await this.#turn(Math.round(this.yaw / HALF) * HALF, 0, 350);
      this.back = Math.cos(this.yaw) < 0;
      this.#showSolid(false);
      this.#paint();
    }
  }

  /** The other side. In 3D it ends facing you. */
  async flip() {
    if (!this.store.view.trading || this.#busy) return;
    this.#busy = true;
    try {
      this.overlay.close();
      if (this.solid) {
        const back = !this.back;
        // the nearest angle that shows the other side, always turning the same way
        let to = Math.ceil(this.yaw / HALF + 0.001) * HALF;
        if (Math.cos(to) < 0 !== back) to += HALF;
        this.back = back;
        this.actions.posed();
        await this.#turn(to, 0, 350);
      } else {
        const tilt = (a, b) => ({ transform: [`perspective(2400px) rotateY(${a}deg)`, `perspective(2400px) rotateY(${b}deg)`] });
        await play(this.card, tilt(0, 90), 175, "ease-in");
        this.back = !this.back;
        this.overlay.update(); this.#paint(); this.actions.posed();
        await play(this.card, tilt(-90, 0), 175, "ease-out");
        this.card.getAnimations().forEach((a) => a.cancel());
      }
    } finally { this.#busy = false; }
    this.#follow();
  }

  #turn(yaw, pitch, ms) {
    const [y, p, start, mine] = [this.yaw, this.pitch, performance.now(), ++this.#turning];
    return new Promise((done) => {
      const step = (now) => {
        if (mine !== this.#turning) return done();
        const t = calm() ? 1 : Math.min(1, Math.max(0, now - start) / ms), e = smooth(t);
        this.yaw = y + (yaw - y) * e; this.pitch = p + (pitch - p) * e;
        this.#paint();
        if (t < 1) requestAnimationFrame(step); else done();
      };
      requestAnimationFrame(step);
    });
  }

  #explain() {
    if (this.#hinted) return;
    this.#hinted = true;
    this.hint.hidden = false;
    setTimeout(() => { this.hint.hidden = true; }, 4000);
  }

  #settle() {
    const back = Math.cos(this.yaw) < 0;
    if (back !== this.back) this.back = back;
    this.actions.posed();
  }

  #listen() {
    const c = this.canvas3d;
    let from = null;
    c.addEventListener("pointerdown", (e) => { if (e.button || this.#busy) return; c.setPointerCapture(e.pointerId); from = [e.clientX, e.clientY]; this.#turning++; c.classList.add("held"); this.hint.hidden = true; });
    c.addEventListener("pointermove", (e) => {
      if (!from) return;
      this.yaw += (e.clientX - from[0]) * 0.01;
      this.pitch = Math.min(LIMIT, Math.max(-LIMIT, this.pitch + (e.clientY - from[1]) * 0.006));
      from = [e.clientX, e.clientY];
      cancelAnimationFrame(this.moving);
      this.moving = requestAnimationFrame(() => this.#paint());
    });
    const end = () => { if (!from) return; from = null; c.classList.remove("held"); this.#settle(); };
    c.addEventListener("pointerup", end); c.addEventListener("pointercancel", end);
    const face = () => this.#turn(Math.round(this.yaw / HALF) * HALF, 0, 350).then(() => this.#settle());
    c.addEventListener("dblclick", face);
    c.addEventListener("keydown", (e) => {
      const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
      if (e.key === "Home") { e.preventDefault(); face(); }
      if (!step || this.#busy) return;
      e.preventDefault();
      this.#turn(this.yaw + (step[0] * Math.PI) / 12, Math.min(LIMIT, Math.max(-LIMIT, this.pitch + step[1] * 0.15)), 160).then(() => this.#settle());
    });
  }
}
