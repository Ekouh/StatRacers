// Everything on top of the card that is not part of it: places to click, hints, + and -, and the boxes typed in.
import { band, byGames, sourceWords, TOP } from "../core/nine.js";
import { colour, css } from "../core/colour.js";
import { cardTitle, fields, setCell, whyRefused } from "../core/rules.js";
import { BAR, BIO, gameLine, NUMBER_BOX } from "../card/info.js";
import { fitSize, Pen } from "../card/pen.js";
import { button, held } from "./controls.js";
import { el, write } from "./dom.js";
import { about, locked, Sign } from "./sign.js";
import { limit } from "./typing.js";

const READABLE = 14, STEPS = 0.62;
const RING = [1065, 326];

/** Parts of the Info Card: place on the 1224 x 1680 grid, hint while empty and where the hint starts. */
const INFO = [
  { id: "number", name: "Car number", box: [12, 20, 205, 112], hint: "No.", at: [27, 56], edit: { box: [35, 49, 124, 54], size: 46, centre: true } },
  { id: "name", name: "Name", box: [340, 30, 570, 66], hint: "Click to add name", at: [8, 33], edit: { box: [340, 32, 570, 60], size: 40 } },
  { id: "team", name: "Team", box: [435, 114, 460, 46], hint: "Click to add team", at: [8, 23], edit: { box: [440, 115, 450, 44], size: 27 } },
  { id: "logo", name: "Team logo", box: [958, 8, 258, 138], hint: "ADD LOGO" },
  { id: "portrait", name: "Portrait", box: [20, 175, 470, 660], hint: "ADD IMAGE" },
  { id: "nationality", name: "Nationality", box: [642, 212, 250, 62], hint: "Choose", at: [8, 47] },
  { id: "age", name: "Age", box: [642, 287, 250, 62], hint: "Add age", at: [8, 47], edit: { box: [645, 297, 110, 44], size: 27 } },
  { id: "car", field: "number", name: "Car number", box: [642, 362, 225, 62], hint: "Add number", at: [8, 47], edit: { box: [645, 372, 130, 44], size: 27 } },
  { id: "morale", name: "Morale", box: [943, 192, 244, 246] },
  ...Array.from({ length: 5 }, (_, i) => ({ id: `trait-${i}`, trait: i, name: `Trait ${i + 1}`, box: [39, 915 + 70 * i, 606, 63], hint: "+ Click to add a trait", at: [8, 31] })),
  { id: "biography", name: "Biography", box: [695, 912, 495, 358], hint: "Click to write a biography", at: [33, 30], edit: { box: [BIO.x - 6, BIO.y - 5, BIO.w + 12, BIO.h + 10], lines: true } },
  ...Array.from({ length: 3 }, (_, i) => ({ id: `career-${i}`, career: i, name: `Season ${i + 1}`, box: [36, 1375 + 44 * i, 1152, 40], hint: "+ Click to add a season", at: [8, 20] })),
  { id: "quote", name: "Quote", box: [60, 1522, 1100, 126], hint: "Click to add a quote", at: [8, 63], edit: { box: [112, 1528, 1000, 114], size: 24, lines: true, centre: true } },
];

/** Parts of the Trading Card, on the 750 x 1050 grid. They lead to the panel; nothing is typed here. */
const FRONT = [["number", 18, 18, 175, 122], ["logo", 540, 22, 190, 120], ["portrait", 24, 150, 702, 590], ["name", 34, 830, 682, 76], ["team", 34, 912, 682, 46], ["nationality", 34, 975, 440, 58], ["age", 560, 975, 156, 58]];
const BACK = [["name", 30, 26, 530, 56], ["number", 570, 26, 150, 56], ["morale", 420, 102, 296, 32], ["statistics", 34, 138, 682, 296], ["traits", 34, 484, 682, 166], ["biography", 34, 698, 682, 130], ["career", 34, 878, 682, 98], ["quote", 34, 984, 682, 48]];
const NAMES = { number: "Car number", logo: "Team logo", portrait: "Portrait", name: "Name", team: "Team", nationality: "Nationality", age: "Age", morale: "Morale", statistics: "Statistics", traits: "Traits", biography: "Biography", career: "Career history", quote: "Quote" };

const frame = (e, [x, y, w, h]) => { e.style.cssText += `left:${x}px;top:${y}px;width:${w}px;height:${h}px;`; return e; };

export class Overlay {
  hidden = new Set(); #open = null; #active = "number";

  constructor(stage, store, art, actions) {
    Object.assign(this, { stage, store, art, actions, k: 1, rules: fields(store.catalog.limits) });
    this.pen = new Pen(document.createElement("canvas").getContext("2d"), false, 0.7);
    this.spots = new Map();
    this.info = el("div.grid.info", {}, INFO.map((p) => this.#spot(p)), this.#statistics());
    this.front = el("div.grid.trading", {}, FRONT.map((p) => this.#link(p)));
    this.back = el("div.grid.trading", {}, BACK.map((p) => this.#link(p)));
    this.parts = el("div.parts", { onkeydown: (e) => this.#keys(e) }, this.info, this.front, this.back);
    this.layer = el("div.over");
    this.#big();
    this.#visit(this.#active);
  }

  // ---- places to click

  #spot(p) {
    const e = frame(el("button.spot", { type: "button", tabIndex: -1, "data-part": p.id, onclick: (ev) => this.#act(p, ev), onfocus: () => this.#visit(p.id) }), p.box);
    if (p.id === "number") e.innerHTML = `<svg viewBox="${p.box.join(" ")}" aria-hidden="true"><polygon points="${NUMBER_BOX.map((v) => v.join()).join(" ")}"/></svg>`;
    if (p.id === "portrait" || p.id === "logo") e.append(el("img", { src: `/assets/placeholders/${p.id === "logo" ? "watermark" : "helmet"}.png`, alt: "", draggable: false }));
    if (p.hint) e.append(el("span.ask", { style: p.at ? { left: `${p.at[0]}px`, top: `${p.at[1]}px` } : {} }, p.hint));
    if (p.id === "morale") this.#ring(e);
    this.spots.set(p.id, e);
    return e;
  }

  #link([id, ...box]) {
    return frame(el("button.spot", { type: "button", "data-part": id, "aria-label": `${NAMES[id]}, edit in the Driver panel`, onclick: () => this.#follow(id) }), box);
  }
  #follow(id) {
    if (id === "portrait" || id === "logo") return this.store.profile[id] ? this.actions.placePicture(id) : this.actions.choosePicture(id);
    if (id === "nationality") return this.actions.pickNationality();
    if (id === "traits") return this.actions.pickTraits(Math.min(this.store.profile.traits.length, 4));
    if (id === "statistics" && this.store.onCard(true)) return this.actions.onCards();
    this.actions.reveal(id, true);
  }

  #act(p, ev) {
    const { profile } = this.store;
    if (p.edit) return this.#type(p);
    if (p.trait !== undefined) return this.actions.pickTraits(Math.min(p.trait, profile.traits.length));
    if (p.career !== undefined) return this.#career(p.career, ev);
    if (p.id === "nationality") return this.actions.pickNationality();
    if (p.id === "morale") { if (!this.dragged) this.actions.reveal("morale", true); this.dragged = false; return; }
    if (profile[p.id]) this.actions.placePicture(p.id); else this.actions.choosePicture(p.id);
  }

  // ---- statistics and morale

  #level(i, v) { this.store.change(`change ${this.store.catalog.stats[i].name}`, (p) => { p.level[i] = v === null ? null : Math.min(TOP, Math.max(0, v)); }, `level-${i}`); }
  /** Whether a statistic can be moved by hand. If not, the reason is shown. */
  #free(i) { if (!byGames(this.store, i)) return true; locked(this.store, this.actions, i); return false; }

  /** Plus and minus go by 1, faster while they are held; Page Up and Page Down go by 10; Delete takes the rating away. */
  #press(e, i) {
    const way = this.games ? 0 : { "+": 1, "=": 1, "-": -1, PageUp: 10, PageDown: -10 }[e.key], gone = !this.games && e.key === "Delete", now = this.store.profile.level[i];
    if (!way && !gone) return;
    e.preventDefault();
    this.presses = e.repeat ? this.presses + 1 : 0;
    if ((e.repeat && byGames(this.store, i)) || !this.#free(i)) return;
    if (gone || (now === null && way < 0)) return this.#level(i, gone ? null : now);
    this.#level(i, (now ?? 0) + way * (Math.abs(way) > 1 || this.presses < 10 ? 1 : this.presses < 25 ? 2 : 5));
  }

  #statistics() {
    this.steps = []; this.bars = []; this.signs = [];
    return this.store.catalog.stats.map((stat, i) => {
      const y = 525 + 36.5 * i, now = () => this.store.profile.level[i] ?? 0, settle = () => this.store.settle();
      const row = frame(el("button.spot.stat", { type: "button", tabIndex: -1, "data-part": `stat-${i}`, onfocus: () => { this.#visit(`stat-${i}`); this.#lift(i); }, onclick: (e) => { if (this.games) this.actions.onCards(); else if (e.detail) this.actions.reveal("statistics"); },
        onkeydown: (e) => this.#press(e, i), onkeyup: settle, onblur: () => this.#drop(), onpointerenter: () => this.#lift(i), onpointerleave: () => this.#drop() }), [518, y - 17, 670, 34]);
      const bar = frame(el("i.bar", { onpointerenter: () => this.#lift(i), onpointerleave: () => this.#drop() }), [BAR.x - 2, y - 15, 0, 30]);
      this.bars.push(bar);
      this.#drag(bar, (x) => this.#level(i, Math.round(((x - BAR.x) / this.#bar) * TOP)), 0, () => this.#free(i));
      const step = (way, x) => held(frame(button("", { kind: "step", icon: way > 0 ? "plus" : "minus", name: `${stat.name} ${way > 0 ? "up" : "down"}`, tabIndex: -1 }), [x, y - 14, 29, 28]), (n) => this.#level(i, now() + way * n), settle);
      const pair = [step(-1, 1135), step(1, 1167)], sign = new Sign(this.store, this.actions, i, { kind: "step sign", tabIndex: -1 });
      this.steps.push(pair); this.signs.push(sign);
      frame(sign.turn, [1135, y - 14, 61, 28]);
      this.spots.set(`stat-${i}`, row);
      return [row, bar, ...pair, sign.turn];
    }).flat();
  }

  /** Where the games set a statistic, a sign of the same size stands in the place of + and -. */
  #pairs() {
    this.steps.forEach((pair, i) => {
      const off = this.k < STEPS || !!this.games, on = byGames(this.store, i), v = this.store.profile.level[i], sign = this.signs[i];
      sign.update();
      sign.turn.hidden = off || !on;
      pair.forEach((b, n) => { b.hidden = off || on; b.disabled = on || (n ? v === TOP : !v); });
    });
  }

  /** Follows the pointer along a part, in card units. `may` is asked before anything moves. */
  #drag(e, move, far = 0, may = () => true) {
    let start = null;
    const at = (ev) => { const r = this.info.getBoundingClientRect(), k = r.width / 1224; return [(ev.clientX - r.left) / k, (ev.clientY - r.top) / k]; };
    e.addEventListener("pointerdown", (ev) => { if (ev.button || !may()) return; start = [ev.clientX, ev.clientY]; this.dragged = false; e.setPointerCapture(ev.pointerId); if (!far) move(...at(ev)); });
    e.addEventListener("pointermove", (ev) => {
      if (!start || (!this.dragged && Math.hypot(ev.clientX - start[0], ev.clientY - start[1]) < far)) return;
      this.dragged = true; move(...at(ev));
    });
    const end = () => { if (start) { start = null; this.store.settle(); } };
    e.addEventListener("pointerup", end); e.addEventListener("pointercancel", end);
  }

  #ring(e) {
    e.title = "Drag around the ring, or click to type";
    this.#drag(e, (x, y) => {
      const [dx, dy] = [x - RING[0], y - RING[1]];
      if (Math.hypot(dx, dy) < 12) return;
      let v = Math.round((((Math.atan2(dx, -dy) / (2 * Math.PI)) + 1) % 1) * 100);
      // the ring does not jump from full to empty at the top
      const was = this.store.profile.morale;
      if (was > 75 && v < 25) v = 100; else if (was < 25 && v > 75) v = 0;
      this.store.change("change morale", (p) => { p.morale = v; }, "morale");
    }, 4);
  }

  get #bar() { return BAR.w[+(this.k >= STEPS)]; }

  /** On small cards a bigger pair of buttons appears on the row being pointed at. */
  #big() {
    const step = (way) => held(button("", { kind: "step", icon: way > 0 ? "plus" : "minus", name: way > 0 ? "Up" : "Down", tabIndex: -1 }), (n) => this.#level(this.lifted, (this.store.profile.level[this.lifted] ?? 0) + way * n), () => this.store.settle());
    this.liftSign = new Sign(this.store, this.actions, 0, { kind: "step sign", tabIndex: -1 });
    this.liftPair = [step(-1), step(1)];
    this.lift = el("div.lift", { hidden: true, onpointerenter: () => clearTimeout(this.falling), onpointerleave: () => this.#drop() }, this.liftPair[0], this.liftValue = el("b"), this.liftPair[1], this.liftSign.turn);
    this.layer.append(this.lift);
  }
  #lift(i) {
    if (this.k >= STEPS || this.stage.trading || this.games) return;
    clearTimeout(this.falling);
    this.lifted = i;
    this.#lifting();
    this.lift.hidden = false;
    // beside the bar, which stays free for dragging
    const { room, box } = this.stage, left = box.x + (BAR.x + this.#bar + 3) * this.k;
    this.lift.classList.toggle("narrow", left + 100 > room.w);
    this.lift.style.left = `${left}px`;
    this.lift.style.top = `${this.stage.box.y + (525 + 36.5 * i) * this.k - 17}px`;
  }

  /** What stands on the bigger pair: the rating, and + and - or the sign that the games set it. */
  #lifting() {
    const { store, lifted: i, liftPair, liftSign } = this, on = byGames(store, i), v = store.profile.level[i];
    write(this.liftValue, String(v ?? "–"));
    liftSign.i = i; liftSign.update(); liftSign.turn.hidden = !on;
    liftPair.forEach((b, n) => { b.hidden = on; b.disabled = n ? v === TOP : !v; });
  }

  /** The pointer has left the row; it may be on its way to the buttons. */
  #drop() { clearTimeout(this.falling); this.falling = setTimeout(() => { this.lift.hidden = true; }, 150); }

  // ---- typing on the card

  #screen([x, y, w, h]) { const { box } = this.stage, k = this.k; return [box.x + x * k, box.y + y * k, w * k, h * k]; }

  /** Puts a box over its part, never smaller than `least` and always inside the stage. */
  #settleBox(e, box, least) {
    const { room, strip } = this.stage, [x, y, w, h] = this.#screen(box), wide = Math.min(room.w - 16, Math.max(w, least[0])), high = Math.min(room.h - strip - 16, Math.max(h, least[1]));
    const hold = (v, max) => Math.max(8, Math.min(v, max - 8));
    Object.assign(e.style, { left: `${hold(x + (w - wide) / 2, room.w - wide)}px`, top: `${hold(y + (h - high) / 2, room.h - strip - high)}px`, width: `${wide}px`, height: `${high}px` });
  }

  #type(p) {
    const key = p.field ?? p.id, { edit } = p, { store, actions } = this, rule = this.rules[key];
    this.close();
    const e = el(`${edit.lines ? "textarea" : "input"}.oncard`, { value: store.profile[key], "aria-label": p.name, spellcheck: false, autocomplete: "off" });
    if (edit.centre) e.style.textAlign = "center";
    const fit = () => {
      const pen = this.pen, k = this.k, [, , w] = this.#screen(edit.box), text = e.value || " ";
      pen.style = store.profile.italic ? "italic" : "normal"; pen.c.letterSpacing = "0.7px";
      const wide = (z) => pen.width(text, z) + 14;
      const size = p.id === "biography" ? pen.bestSize(text, BIO.w, BIO.h, BIO.gap, BIO.max) * k : edit.lines ? edit.size * k : fitSize(edit.size * k, w, wide);
      const z = Math.max(READABLE, size);
      Object.assign(e.style, { fontSize: `${z}px`, fontStyle: pen.style });
      this.#settleBox(e, edit.box, edit.lines ? [z > size ? 320 : 0, 0] : [z > size ? wide(z) + 12 : 0, z * 1.7]);
      if (edit.lines && e.scrollHeight > e.clientHeight) this.#settleBox(e, edit.box, [z > size ? 320 : 0, e.scrollHeight + 6]);
    };
    const typing = limit(e, rule, {
      changed: (v) => { store.change(`edit ${p.name.toLowerCase()}`, (q) => { q[key] = v; }, key); fit(); },
      refused: (why, r) => actions.say({ text: whyRefused(why, r), bad: true, brief: true }),
      finish: () => this.close(true), undo: (again) => { again ? store.redo() : store.undo(); fit(); },
    });
    e.addEventListener("keydown", (ev) => { if (ev.key === "Escape") { ev.stopPropagation(); this.close(true); } });
    e.addEventListener("blur", () => this.close());
    this.#open = { e, spot: this.spots.get(p.id), refresh: () => { typing.set(store.profile[key]); fit(); } };
    this.hidden = new Set([key]);
    this.layer.append(e);
    fit();
    e.focus(); e.setSelectionRange(e.value.length, e.value.length);
    actions.reveal(key, false);
    this.stage.redraw();
  }

  #career(row, ev) {
    const { store, actions } = this, cols = [[42, "Season"], [186, "Team"], [556, "Championship"], [926, "Position"], [1066, "Points"]];
    this.close();
    const boxes = Array.from({ length: 3 }, (_, y) => cols.map(([, name], x) => {
      const e = el("input", { "aria-label": `Season ${y + 1}, ${name}`, value: store.profile.career[y]?.[x] ?? "", spellcheck: false, autocomplete: "off" });
      const typing = limit(e, this.rules.career(x), {
        changed: (v) => store.change("edit career history", (p) => setCell(p.career, y, x, v), `career-${y}-${x}`),
        refused: (why, r) => actions.say({ text: whyRefused(why, r), bad: true, brief: true }),
        // Enter goes on to the next box, like Tab, and closes the table after the last one
        finish: () => { const next = boxes.flat()[y * cols.length + x + 1]?.e; if (next) { next.focus(); next.select(); } else this.close(true); },
        undo: (again) => (again ? store.redo() : store.undo()),
      });
      return { e, set: () => typing.set(store.profile.career[y]?.[x] ?? "") };
    }));
    const done = button("Done", { onclick: () => this.close(true) });
    const e = el("div.oncard.table", { role: "group", "aria-label": "Career history", onkeydown: (k) => { if (k.key === "Escape") { k.stopPropagation(); this.close(true); } } },
      el("header", {}, el("b", {}, "Career history"), done), cols.map(([, n]) => el("small", {}, n)), boxes.flat().map((b) => b.e));
    const outside = (d) => { if (!e.contains(d.target)) this.close(); };
    e.addEventListener("focusout", (d) => { if (d.relatedTarget && !e.contains(d.relatedTarget)) this.close(); });
    document.addEventListener("pointerdown", outside, true);
    this.#open = { e, spot: this.spots.get(`career-${row}`), refresh: () => boxes.flat().forEach((b) => b.set()), end: () => document.removeEventListener("pointerdown", outside, true) };
    this.layer.append(e);
    this.#settleBox(e, [22, 1300, 1180, 210], [Math.max(440, 1180 * this.k), 0]);
    e.style.height = "";
    const over = e.getBoundingClientRect().bottom - (this.stage.root.getBoundingClientRect().bottom - this.stage.strip - 8);
    if (over > 0) e.style.top = `${parseFloat(e.style.top) - over}px`;
    // the box under the pointer gets the cursor; an empty season starts at its beginning
    const x = ev.detail && store.profile.career[row]?.some(Boolean) ? (ev.clientX - this.info.getBoundingClientRect().left) / this.k : 0;
    const col = Math.max(0, cols.findLastIndex(([left]) => x >= left)), first = boxes[row][col].e;
    first.focus(); first.select();
    actions.reveal("career", false);
  }

  /** Ends typing; the text stays. `back` returns the keyboard to the part. */
  close(back = false) {
    const now = this.#open;
    if (!now) return;
    this.#open = null;
    this.hidden = new Set();
    now.end?.();
    now.e.remove();
    this.store.settle();
    this.actions.reveal(null);
    if (back) now.spot.focus({ focusVisible: false });
    this.stage.redraw();
  }

  // ---- keyboard

  #visit(id) { this.spots.get(this.#active).tabIndex = -1; this.#active = id; this.spots.get(id).tabIndex = 0; }

  #keys(e) {
    if (this.stage.trading) return;
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const order = [...this.info.querySelectorAll("[data-part]:not([hidden])")].map((s) => s.dataset.part), next = order[(order.indexOf(this.#active) + by + order.length) % order.length];
    this.#visit(next);
    this.spots.get(next).focus();
  }

  // ---- keeping up

  place({ info: k, trading }) {
    this.k = k;
    this.info.style.scale = k;
    this.info.style.setProperty("--dot", `${1 / k}px`);
    for (const g of [this.front, this.back]) { g.style.scale = trading; g.style.setProperty("--dot", `${1 / trading}px`); }
    this.#pairs();
    for (const b of this.bars) b.style.width = `${this.#bar + 4}px`;
    this.lift.hidden = true;
    this.#open?.refresh();
  }

  update() {
    const { stage, store: { profile: p, catalog }, art } = this;
    this.info.hidden = stage.trading;
    // game statistics are not changed on the card, so there is nothing to press or drag
    this.games = this.store.onCard(false);
    this.#pairs();
    this.bars.forEach((b, i) => { const on = byGames(this.store, i); b.hidden = !!this.games; b.title = `${catalog.stats[i].name}: ${on ? sourceWords(this.store, i).toLowerCase() : "drag to set"}`; b.classList.toggle("fixed", on); });
    if (this.games) this.lift.hidden = true;
    if (stage.trading) this.lift.hidden = true;
    this.front.hidden = !stage.trading || stage.back;
    this.back.hidden = !stage.trading || !stage.back;
    this.info.style.setProperty("--main", css(colour(p.primary)));
    this.info.classList.toggle("slanted", p.italic);
    const seasons = p.career.slice(0, 3).map((r) => r.filter(Boolean).join(", "));
    const value = { car: p.number, morale: `${p.morale}%` };
    for (const s of INFO) {
      const v = value[s.id] ?? (s.trait !== undefined ? (p.traits[s.trait] ? cardTitle(p.traits[s.trait], true) : "") : s.career !== undefined ? seasons[s.career] : s.id === "portrait" || s.id === "logo" ? (art[s.id] ? "chosen" : "") : p[s.id]);
      const e = this.spots.get(s.id), first = s.trait !== undefined ? s.trait === p.traits.length : s.career !== undefined ? s.career === 0 && !seasons.some(Boolean) : true;
      e.classList.toggle("empty", !v && first && !this.hidden.has(s.field ?? s.id));
      e.setAttribute("aria-label", `${s.name}, ${v || "empty"}`);
    }
    catalog.stats.forEach((stat, i) => {
      const e = this.spots.get(`stat-${i}`), l = this.games?.lines[i];
      const v = p.level[i], on = byGames(this.store, i);
      e.setAttribute("aria-label", l ? `${l.name}, ${l.game}: ${l.value}` : `${stat.name}, ${v === null ? "no rating" : `${v} of ${TOP}, ${band(this.store, v)}`}. ${on ? `${sourceWords(this.store, i)}. Your games set it.` : "Plus and minus change it."}`);
      e.title = this.games ? "" : about(this.store, i);
      e.hidden = !!this.games && !l;
      const [y, high] = l ? gameLine(i, this.games.lines.length) : [525 + 36.5 * i, 36];
      e.style.top = `${y - high / 2 + 1}px`; e.style.height = `${high - 2}px`;
    });
    // the way in with the Tab key must not lead to a part that is gone
    if (this.spots.get(this.#active)?.hidden) this.#visit("number");
    if (!this.lift.hidden) this.#lifting();
    this.#open?.refresh();
  }

  /** Shows which part belongs to the field being edited in the panel. */
  link(id) {
    for (const g of [this.info, this.front, this.back]) for (const e of g.querySelectorAll("[data-part]")) e.classList.toggle("linked", !!id && (e.dataset.part === id || e.dataset.part.startsWith(`${id}-`)));
  }
}
