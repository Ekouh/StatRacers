// How both sides of the Trading Card are laid out for printing. Without any choice here the PDF has two pages of card size.
import { bothSides } from "../card/export.js";
import { ask } from "../core/bridge.js";
import { button, Segmented, Switch } from "./controls.js";
import { el, write } from "./dom.js";
import { heading, Sheet } from "./games/parts.js";

/** In points, as in the program: the card, its bleed, the room for crop marks, the safe area. */
const CARD = [180, 252], BLEED = 9, MARKS = 24, SAFE = 9, SHEETS = { letter: [612, 792], a4: [595.276, 841.89] };
const PLAIN = { paper: "card", together: false, bleed: false, marks: false, flip: "long" };

export class PrintPage extends Sheet {
  constructor(store, art, actions) {
    super("Print options", actions);
    Object.assign(this, { store, art, print: { ...store.print } });
    const set = (k) => (v) => { this.print = { ...this.print, [k]: v }; this.#show(); this.#keep(); };
    this.paper = new Segmented("Paper", [{ value: "card", label: "Card size" }, { value: "letter", label: "Letter" }, { value: "a4", label: "A4" }], set("paper"));
    this.pages = new Segmented("Pages", [{ value: false, label: "Two pages" }, { value: true, label: "Both on one" }], set("together"));
    this.bleed = new Switch("Bleed", set("bleed"), "1/8 inch more border all around, for print shops that ask for it");
    this.marks = new Switch("Crop marks", set("marks"), "Fine lines that show where to cut");
    this.flip = new Segmented("When printing on both sides, turn the paper on its", [{ value: "long", label: "Long edge" }, { value: "short", label: "Short edge" }], set("flip"));
    this.flipBox = el("div.sheet-part", {}, heading("Printing on both sides", "The edge at which the paper is turned over. Choose the same one in your printer's window."), this.flip.root);
    this.view = el("canvas.preview", { role: "img", "aria-label": "Preview of the pages" }); this.text = el("p.help");
    this.plain = button("Back to simple", { icon: "reset", onclick: () => { this.print = { ...PLAIN }; this.#show(); this.#keep(); } });
    this.sheet.append(this.view, this.text, heading("Paper"), this.paper.root, heading("Front and back"), this.pages.root, this.flipBox, this.bleed.root, this.marks.root,
      el("p.help", {}, "The card is always 2.5 × 3.5 inches. In your printer's window choose “Actual size” or 100 %, never “Fit to page”. Many home printers cannot print up to the edge of the paper: use Letter or A4 with crop marks then."), el("div.buttons", {}, this.plain));
    this.foot(button("Export both sides", { kind: "primary", icon: "export", onclick: () => actions.exportPng(true) }));
    this.#show();
  }

  /** One after another, so that the last choice is the one that is kept. */
  #keep() {
    const { store, actions } = this, chosen = this.print;
    store.printing = (store.printing ?? Promise.resolve()).then(async () => { try { store.print = await ask("print-settings", chosen); } catch (e) { actions.say({ text: e.message, bad: true }); } });
  }

  #show() {
    const p = this.print;
    this.paper.set(p.paper); this.pages.set(p.together); this.bleed.set(p.bleed); this.marks.set(p.marks); this.flip.set(p.flip, p.together);
    this.flipBox.classList.toggle("dim", p.together);
    this.plain.disabled = Object.keys(PLAIN).every((k) => p[k] === PLAIN[k]);
    write(this.text, `${p.together ? "One page" : "Two pages: front, then back"}${p.paper === "card" ? "" : `, ${p.paper === "a4" ? "A4" : "Letter"} paper`}. The dashed line is the safe area, 1/8 inch inside the cut. It is not printed.`);
    this.#draw();
  }

  update() { this.#draw(); }

  /** The pages as they will be, small. The places are worked out as in `src/pdf.rs`. */
  #draw() {
    const { print: p, view } = this, room = p.marks ? MARKS : p.bleed ? BLEED : 0, more = p.bleed ? BLEED : 0, [w, h] = CARD;
    const page = SHEETS[p.paper] ?? [(p.together ? 2 * w + 2 * room : w) + 2 * room, h + 2 * room], y = (page[1] - h) / 2;
    const pages = p.together ? [[[0, (page[0] - 2 * w - 2 * room) / 2], [1, (page[0] - 2 * w - 2 * room) / 2 + w + 2 * room]]] : [[[0, (page[0] - w) / 2]], [[1, (page[0] - w) / 2]]];
    const gap = page[0] * 0.06, wide = pages.length * page[0] + (pages.length - 1) * gap, k = Math.min(720 / wide, 460 / page[1]), c = view.getContext("2d");
    Object.assign(view, { width: Math.round(wide * k), height: Math.round(page[1] * k) });
    const sides = bothSides(this.store, this.art, 0.8, p.bleed);
    c.scale(k, k); c.imageSmoothingQuality = "high";
    pages.forEach((places, n) => {
      const left = n * (page[0] + gap);
      c.fillStyle = "#fff"; c.fillRect(left, 0, ...page);
      for (const [side, x] of places) {
        const at = [left + x, y];
        c.save();
        if (side && p.flip === "short" && !p.together) { c.translate(at[0] + w / 2, at[1] + h / 2); c.rotate(Math.PI); c.translate(-at[0] - w / 2, -at[1] - h / 2); }
        c.drawImage(sides[side], at[0] - more, at[1] - more, w + 2 * more, h + 2 * more);
        c.restore();
        c.strokeStyle = "#f0ae52"; c.lineWidth = 1.2; c.setLineDash([5, 4]); c.strokeRect(at[0] + SAFE, at[1] + SAFE, w - 2 * SAFE, h - 2 * SAFE); c.setLineDash([]);
        if (!p.marks) continue;
        c.strokeStyle = "#000"; c.lineWidth = 0.6; c.beginPath();
        for (const [cx, dx] of [[at[0], -1], [at[0] + w, 1]]) for (const [cy, dy] of [[at[1], -1], [at[1] + h, 1]]) { c.moveTo(cx + dx * (BLEED + 1.5), cy); c.lineTo(cx + dx * (MARKS - 1.5), cy); c.moveTo(cx, cy + dy * (BLEED + 1.5)); c.lineTo(cx, cy + dy * (MARKS - 1.5)); }
        c.stroke();
      }
    });
  }
}
