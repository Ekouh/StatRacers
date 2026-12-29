// Moving and zooming the portrait or the logo with the mouse, right on the card.
import { el } from "./dom.js";

const hold = (v, a, b) => Math.min(b, Math.max(a, v));
/** The picture's window on each card, and the point its position counts from. */
const PLACES = {
  portrait: { info: { box: [0, 165, 505, 685], middle: [252.5, 480] }, trading: { box: [18, 18, 714, 742], middle: [375, 425] } },
  logo: { info: { box: [958, 8, 258, 138], middle: null } },
};

/** The windows a picture fills on the cards. The logo is fitted inside its own. */
const FRAMES = { portrait: [[505, 740], [750, 850]], logo: [[250, 125]] };

/** How far a picture can be moved to each side: until its edge meets its window on both cards, and never less than `least`. */
export function reach(what, picture, zoom, least) {
  const size = picture ? [picture.width, picture.height] : [1, 1], fit = what === "logo" ? Math.min : Math.max;
  return size.map((s, i) => Math.max(least, ...FRAMES[what].map((frame) => Math.ceil((s * fit(...frame.map((f, n) => f / size[n])) * zoom - frame[i]) / 2))));
}

export class PictureMode {
  constructor(stage, store, art, what, finish) {
    const { limits } = store.catalog, logo = what === "logo";
    Object.assign(this, { stage, store, art, what, zoom: logo ? "logoZoom" : "zoom", pan: logo ? "logoPan" : "pan", least: logo ? limits.logoPan : limits.pan, range: logo ? limits.logoZoom : limits.zoom });
    this.root = el("div.placing", { tabIndex: 0, role: "application", "aria-label": `Move the ${what === "logo" ? "team logo" : "portrait"}. Arrow keys move it, plus and minus zoom, Enter finishes.` });
    stage.card.append(this.root);
    let from = null;
    this.root.addEventListener("pointerdown", (e) => { if (e.button) return; from = [e.clientX, e.clientY]; this.root.setPointerCapture(e.pointerId); this.root.classList.add("held"); });
    this.root.addEventListener("pointermove", (e) => { if (!from) return; this.#move((e.clientX - from[0]) / this.k, (e.clientY - from[1]) / this.k); from = [e.clientX, e.clientY]; });
    const end = () => { if (!from) return; from = null; this.root.classList.remove("held"); store.settle(); };
    this.root.addEventListener("pointerup", end); this.root.addEventListener("pointercancel", end);
    this.root.addEventListener("wheel", (e) => { e.preventDefault(); this.#scale(e.deltaY < 0 ? 1.1 : 1 / 1.1, [e.offsetX / this.k + this.place_.box[0], e.offsetY / this.k + this.place_.box[1]]); }, { passive: false });
    this.root.addEventListener("keydown", (e) => {
      const step = e.shiftKey ? 20 : 4, d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
      if (d) { e.preventDefault(); e.stopPropagation(); this.#move(...d); }
      if (e.key === "+" || e.key === "=") this.#scale(1.1); if (e.key === "-") this.#scale(1 / 1.1);
      if (e.key === "Enter") { e.preventDefault(); finish(true); }
    });
    // a click beside the picture finishes
    this.outside = (e) => { if (stage.root.contains(e.target) && !this.root.contains(e.target) && !e.target.closest(".views")) finish(false); };
    setTimeout(() => document.addEventListener("pointerdown", this.outside, true));
    this.place();
    this.root.focus({ preventScroll: true, focusVisible: false });
  }

  place() {
    const { stage } = this, trading = stage.trading && !stage.solid;
    this.place_ = PLACES[this.what][trading ? "trading" : "info"] ?? PLACES[this.what].info;
    this.k = stage.scales[trading ? "trading" : "info"];
    const [x, y, w, h] = this.place_.box.map((v) => v * this.k);
    Object.assign(this.root.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` });
  }

  #reach(zoom) { return reach(this.what, this.art[this.what], zoom, this.least); }

  #move(dx, dy) {
    this.store.change(`move ${this.what}`, (p) => {
      const far = this.#reach(p[this.zoom]);
      // a picture that a file places further away does not jump back
      p[this.pan] = p[this.pan].map((v, i) => { const most = Math.max(far[i], Math.abs(v)); return hold(v + [dx, dy][i], -most, most); });
    }, `place-${this.what}`);
  }

  /** Zooms so that the point under the mouse stays where it is. */
  #scale(by, at) {
    this.store.change(`zoom ${this.what}`, (p) => {
      const was = p[this.zoom], { middle } = this.place_, now = p[this.zoom] = Math.round(hold(was * by, ...this.range) * 100) / 100, far = this.#reach(now);
      p[this.pan] = p[this.pan].map((v, i) => hold(at && middle ? v + (at[i] - middle[i] - v) * (1 - now / was) : v, -far[i], far[i]));
    }, `place-${this.what}`);
  }

  end() { document.removeEventListener("pointerdown", this.outside, true); this.root.remove(); this.store.settle(); }
}
