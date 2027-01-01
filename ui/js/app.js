// Starts StatRacers: builds the window from its parts and connects them.
import { Gallery } from "./card/gallery.js";
import { Graphics } from "./card/pen.js";
import "./core/log.js";
import { ask, listen, picture } from "./core/bridge.js";
import { cardGames, Registry } from "./core/games.js";
import { cardTitle } from "./core/rules.js";
import { Store } from "./core/store.js";
import { showCredits } from "./ui/credits.js";
import { button, Segmented } from "./ui/controls.js";
import { Design } from "./ui/design.js";
import { el, write } from "./ui/dom.js";
import { Driver } from "./ui/driver.js";
import { Files } from "./ui/files.js";
import { footer } from "./ui/foot.js";
import { gamePages } from "./ui/games/index.js";
import { accountMarks } from "./ui/games/marks.js";
import { Guide } from "./ui/guide.js";
import { arrange } from "./ui/layout.js";
import { GlowMode } from "./ui/glowmode.js";
import { Finish, question } from "./ui/messages.js";
import { slide } from "./ui/page.js";
import { NationalityPage, PicturePage, TraitPage } from "./ui/pages.js";
import { PictureMode } from "./ui/picturemode.js";
import { PrintPage } from "./ui/print.js";
import { guard, reportBug } from "./ui/report.js";
import { Stage } from "./ui/stage.js";
import { typed } from "./ui/typing.js";
import { Updates } from "./ui/updates.js";

const NAMES = { portrait: "portrait", logo: "team logo" };
/** What only one side of the Trading Card shows. */
const SIDES = { front: ["team", "nationality", "age", "portrait", "zoom", "pan", "logo"], back: ["morale", "level", "traits", "biography", "career", "quote", "games"] };

class App {
  constructor(start) {
    const store = this.store = new Store(start, (now) => ask("sync", now), (racer) => ask("portfolio", { racer }));
    Object.assign(store, { catalog: start.catalog, defaults: start.defaults, registry: new Registry(start.games), print: start.print });
    /** The game statistics that stand on a card in place of the driver statistics, or null. */
    store.onCard = (trading) => cardGames(store.registry, store.racer, trading, store.totals);
    this.art = new Gallery(start.catalog, picture, () => { this.stage?.redraw(); });
    this.start = start;
    this.updates = new Updates(start, {
      say: (m) => this.say(m), leave: (go) => this.files.restart(go),
      reading: () => !!document.querySelector("dialog[open]:not(.update)") || !!this.page,
      working: () => !!document.querySelector("dialog[open]:not(.update)") || !!this.page?.touched || !!this.actions.linked?.run || this.files.working,
    });
    guard(store);
  }

  async run() {
    const { store, art } = this;
    await art.ready();
    const actions = this.actions = {
      say: (m) => this.say(m), reveal: (id, focus) => this.reveal(id, focus), link: (id) => this.stage.overlay.link(id), posed: () => this.posed(),
      pickNationality: () => this.openPage(new NationalityPage(store, art, actions)), pickTraits: (slot) => this.openPage(new TraitPage(store, art, actions, slot)),
      placePicture: (what) => this.placePicture(what), choosePicture: (what) => this.choosePicture(what), removePicture: (what) => this.removePicture(what),
      removeTrait: (i) => this.removeTrait(i), moveGlow: (on) => this.moveGlow(on), closePage: () => this.closePage(), exportPng: (both) => this.exportPng(both),
      openPage: (page) => this.openPage(page), printOptions: () => this.openPage(new PrintPage(store, art, actions)), openProfile: (path) => this.files.open(path),
    };
    Object.assign(actions, gamePages(store, actions, this.start.program));
    this.stage = new Stage(store, art, actions);
    this.driver = new Driver(store, art, actions);
    this.design = new Design(store, art, actions);
    this.finish = new Finish(actions);
    // after a fault of the graphics card the page starts again, with the card that the program holds
    const graphics = new Graphics(() => store.flush().finally(() => location.reload()));
    this.files = new Files(store, art, this.stage, actions.say, graphics, { mayLeave: () => this.page?.mayLeave() ?? true, close: () => this.closePage(false) });
    this.tab = "driver";
    this.tabs = new Segmented("Settings", [{ value: "driver", label: "Driver" }, { value: "design", label: "Design" }], (v) => this.showTab(v));
    this.tabs.root.classList.add("tabs");
    document.body.replaceChildren(this.#bar(), this.stage.root, this.tabs.root, this.driver.root, this.design.root, this.finish.root, this.#foot(), this.#dropZone());
    this.showTab("driver");
    this.finish.show(this.stage.pose);
    this.#watchPictures();
    this.#watchSides();
    store.watch((_, why) => { if (this.glowing && (why === "replaced" || !store.profile.glow)) this.moveGlow(false); });
    window.addEventListener("resize", () => this.layout());
    const sharp = () => matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener("change", () => { this.layout(); sharp(); }, { once: true });
    sharp();
    this.layout();
    this.#keys();
    listen({ close: () => { this.guide?.close(); this.files.close(); }, drop: (e) => this.drop(e), drag: (e) => { this.#dropWords(); document.body.classList.toggle("dropping", e.on); } });
    // the window waits for the card and the totals, so that nothing moves under the mouse afterwards, but not for a computer that does not answer
    const card = async () => { if (this.start.waiting) await this.files.openFirst(this.start.waiting); await Promise.all([art.settled(store.profile), store.counting, actions.linked.load().catch(() => {})]); }, there = card();
    await Promise.race([there, new Promise((late) => setTimeout(late, 900))]);
    requestAnimationFrame(() => { document.body.dataset.ready = ""; ask("window", { action: "show" }); there.catch(() => {}).then(() => this.#greet()); });
    if (this.start.again) this.say({ text: "StatRacers had to restart its window. Your card is still here." });
  }

  // ---- the frame around everything

  #bar() {
    const { store } = this, say = (action, label) => { if (label) this.say({ text: `${action}: ${label}.`, brief: true }); };
    const undo = button("", { kind: "icon", icon: "undo", name: "Undo", onclick: () => this.undo() }), redo = button("", { kind: "icon", icon: "redo", name: "Redo", onclick: () => this.redo() });
    // while imported values are checked, a step back would change the game behind them
    const step = (word, go) => { if (this.page?.holds) return this.say({ text: this.page.holds, brief: true }); this.stage.overlay.close(); say(word, go()); };
    this.undo = () => step("Undone", () => store.undo());
    this.redo = () => step("Redone", () => store.redo());
    const name = el("span.driver-name"), state = el("span.state", { role: "status" }), words = el("span");
    state.append(el("i"), words);
    const save = button("Save", { icon: "save", title: "Save profile (Ctrl+S)", onclick: () => this.files.saveNow(false) }), as = button("Save as…", { title: "Save profile under another name (Ctrl+Shift+S)", onclick: () => this.files.saveNow(true) });
    store.watch(() => {
      write(name, store.profile.name || "New driver");
      const [text, kind] = store.dirty ? [store.file ? "Changes not saved" : "Not saved", "changed"] : store.file ? ["Saved", "saved"] : ["New card", ""];
      write(words, text); state.className = `state ${kind}`; state.title = store.file ?? "";
      for (const [b, what, action, keys] of [[undo, store.undoes, "Undo", "Ctrl+Z"], [redo, store.redoes, "Redo", "Ctrl+Y"]]) { b.disabled = !what; b.title = what ? `${action}: ${what} (${keys})` : `${action} (${keys})`; }
    });
    return this.bar = el("header.bar", {}, el("div.brand", {}, el("img", { src: "/assets/brand/StatRacers_transparent.ico", alt: "" }), el("div", {}, el("b", {}, "STATRACERS"), accountMarks(store, this.actions))), el("div.crumb", {}, name, state), el("div.tools", {}, undo, redo, el("i.gap"),
      button("New", { icon: "new", title: "New card (Ctrl+N)", onclick: () => this.files.newCard() }), button("Open", { icon: "open", title: "Open profile (Ctrl+O)", onclick: () => this.files.open() }), save, as));
  }

  #foot() {
    const { store, updates, start: { version } } = this;
    return this.foot = footer(version, updates, { credits: () => showCredits(updates), updates: () => updates.open(), guide: () => this.showGuide(), report: () => reportBug({ store, version, stage: this.stage }) });
  }

  // ---- the first moments, and help

  /** The tutorial at the first start of each version, then the look for a newer one. A file that asked something goes first; then the tutorial comes at the next start. */
  async #greet() {
    const { again, program } = this.start, busy = () => !!document.querySelector("dialog[open]") || !this.finish.note.hidden;
    if (program.guide && !again && !question.asked && !document.querySelector("dialog[open]")) {
      ask("guide-seen").catch(() => {});
      await new Promise((closed) => this.showGuide(program.guide, closed));
    }
    if (again) return this.updates.resume();
    if (program.updated) this.say({ text: `StatRacers was updated from ${program.updated} to ${this.start.version}.`, good: true });
    this.updates.start(busy);
  }

  /** A message that was there before is told again afterwards, because nobody could read it behind the tutorial. */
  showGuide(kind = "welcome", closed) {
    if (document.querySelector("dialog[open]")) return closed?.();
    const told = this.finish.note.hidden ? null : this.told;
    this.guide = new Guide(this.store, this.art, this.start.version, kind, () => { this.guide = null; if (told) this.say(told); closed?.(); });
  }

  #dropZone() { this.zone = el("div.dropzone", { "aria-hidden": "true" }, el("p"), el("p")); this.#dropWords(); return this.zone; }
  /** What dropping a file does depends on the page that is open. */
  #dropWords() { (this.page?.dropText ?? ["Drop a picture for the portrait, or on the team logo", "Drop a profile to open it"]).forEach((t, i) => write(this.zone.children[i], t)); }

  layout() {
    const plan = this.plan = arrange(window.innerWidth, window.innerHeight), root = document.documentElement;
    root.style.fontSize = `${10 * plan.u}px`;
    root.dataset.layout = plan.mode;
    root.classList.toggle("roomy", plan.mode === "A");
    const put = (e, b) => { e.hidden = !b; if (b) Object.assign(e.style, { left: `${b.x}px`, top: `${b.y}px`, width: `${b.w}px`, height: `${b.h}px` }); };
    Object.assign(this.bar.style, { height: `${plan.top}px`, paddingInline: `${plan.margin}px` });
    Object.assign(this.foot.style, { height: `${plan.foot}px`, paddingInline: `${plan.margin}px` });
    put(this.stage.root, plan.stage); put(this.tabs.root, plan.tabs); put(this.finish.root, plan.finish);
    put(this.driver.root, plan.two || this.tab === "driver" ? plan.driver : null);
    put(this.design.root, plan.two || this.tab === "design" ? plan.design : null);
    this.finish.root.classList.toggle("stacked", plan.mode !== "A");
    this.finish.fit(!!this.page && !plan.two);
    if (this.page) put(this.page.root, plan.page);
    this.finish.root.classList.toggle("above-foot", !!this.page?.root.querySelector(".sheet-foot"));
    this.stage.place(plan);
    this.mode?.place();
  }

  showTab(tab) { if (this.glowing && tab !== "design" && !this.plan.two) this.moveGlow(false); this.tab = tab; this.tabs.set(tab); if (this.plan) this.layout(); }

  reveal(id, focus) {
    // values that are being checked stay on screen; the card can be edited beside them
    if (id && this.page?.touched) return;
    if (id && !this.plan.two && this.tab !== "driver") this.showTab("driver");
    if (id && this.page) this.closePage(false);
    this.driver.reveal(id, focus);
  }

  /** Shows a message, or with nothing takes the last one away. */
  say(m) { this.told = m; if (!m) return this.finish.quiet(); this.finish.say(m.undo ? { ...m, action: { label: "Undo", run: () => this.undo() } } : m); }

  // ---- pages in the Driver panel

  /** A game without any data only stays while someone is busy with it. Asked once the change of pages is complete. */
  #turned() { queueMicrotask(() => this.actions.fresh.left(this.page)); }

  openPage(page) { if (this.page) this.page.leave(() => this.#show(page)); else this.#show(page); }

  #show(page) {
    const { page: from, before } = this;
    this.closePage(false);
    this.moveGlow(false);
    if (!this.finish.now?.bad) this.finish.quiet();
    this.stage.overlay.close();
    // from page to page: where the first one was opened from is where Done leads
    this.before = from ? before : document.activeElement;
    this.page = page;
    document.body.append(page.root);
    this.layout();
    this.driver.root.inert = true;
    this.unwatch = this.store.watch(() => page.update());
    slide(page.root, true);
    page.focus();
    this.#turned();
  }

  closePage(back = true) {
    const { page } = this;
    if (!page) return;
    this.page = null;
    page.closed = true;
    typed();
    this.finish.fit(false);
    this.unwatch();
    this.mode?.end(); this.mode = null;
    if (back && this.back) this.store.show(this.back);
    this.back = null;
    this.driver.root.inert = false;
    this.store.settle();
    slide(page.root, false).then(() => page.root.remove());
    page.root.inert = true;
    this.#turned();
    if (back && this.before?.isConnected) this.before.focus({ preventScroll: true, focusVisible: false });
  }

  removeTrait(i) {
    const t = this.store.profile.traits[i];
    if (!t) return;
    this.store.change("remove trait", (p) => { p.traits.splice(i, 1); });
    this.say({ text: `Removed ${cardTitle(t, true)}.`, undo: true });
  }

  /** The stage shows something else: another card, side or angle. */
  posed() {
    const { stage, mode } = this;
    this.finish.show(stage.pose);
    if (this.glowing) { if (stage.solid && this.store.view.threeD) this.moveGlow(false); else if (!stage.solid && document.activeElement === document.body) this.glowing.focus(); }
    // the frame follows its picture to the other card; when the picture cannot be placed there, the page has no use
    if (stage.solid || (stage.trading && (stage.back || mode?.what === "logo"))) { if (mode) this.closePage(false); } else mode?.place();
  }

  // ---- pictures

  #watchPictures() {
    const { store, art } = this, told = new WeakSet();
    const follow = async () => {
      for (const f of await art.show(store.profile)) {
        if (told.has(f)) continue;
        told.add(f);
        // missing pictures of an opened profile are in its list of problems already
        if (store.notes.some((n) => n.includes(f.path))) continue;
        this.say({ text: `The ${NAMES[f.what]} could not be shown: ${f.reason}`, bad: true, action: { label: "Choose another", run: () => this.choosePicture(f.what) } });
      }
      this.driver.update(); this.stage.overlay.update(); this.mode?.place();
      if (this.page instanceof PrintPage) this.page.update();
    };
    store.watch(follow);
  }

  /** Says once when a change happens on the side of the Trading Card that is turned away. */
  #watchSides() {
    const { store, stage } = this, keys = [...SIDES.front, ...SIDES.back], now = () => Object.fromEntries(keys.map((k) => [k, JSON.stringify(k === "games" ? store.onCard(true) : store.profile[k])]));
    let before = now(), told = false;
    store.watch((_, why) => {
      const after = now(), changed = keys.filter((k) => after[k] !== before[k]);
      before = after;
      if (why !== "edit" || !store.view.trading) { told &&= why === "edit"; return; }
      const away = stage.back ? "front" : "back";
      if (told || !changed.length || !changed.every((k) => SIDES[away].includes(k))) return;
      told = true;
      this.say({ text: `This is on the ${away}.`, action: { label: "Flip Sides", run: () => stage.flip() } });
    });
  }

  async choosePicture(what) {
    this.stage.overlay.close();
    try { const { path } = await ask("pick-picture"); if (path) this.usePicture(what, path); } catch (e) { this.say({ text: e.message, bad: true }); }
  }

  /** Puts a picture on the card. A file that is no picture leaves the one before it in place. */
  async usePicture(what, path) {
    try { await this.art.offer(what, path); }
    catch (e) { return this.say({ text: `The ${NAMES[what]} was not changed: ${e.message}`, bad: true, action: { label: "Choose another", run: () => this.choosePicture(what) } }); }
    const { store } = this, before = store.profile[what];
    store.notes = [];
    store.change(`choose ${NAMES[what]}`, (p) => { p[what] = path; });
    if (before === path) store.show({});
  }

  removePicture(what) {
    this.closePage();
    this.store.change(`remove ${NAMES[what]}`, (p) => { p[what] = ""; });
    this.say({ text: `Removed the ${NAMES[what]}.`, undo: true });
  }

  /** Moving and zooming a picture on the card, with the same settings in the panel. */
  placePicture(what) { if (this.page) this.page.leave(() => this.#place(what)); else this.#place(what); }

  #place(what) {
    const { trading, threeD } = this.store.view, away = trading && (threeD || what === "logo" || this.stage.back);
    this.openPage(new PicturePage(this.store, this.art, this.actions, what));
    if (away) { this.back = { trading }; this.store.show({ trading: false }); }
    this.mode = new PictureMode(this.stage, this.store, this.art, what, (back) => this.closePage(back));
  }

  /** Moving the soft light on the card. The turned card lies flat meanwhile. `back`: the way it was before comes back. */
  moveGlow(on, back = true) {
    if (on === !!this.glowing) return;
    const { store } = this;
    this.design.follow(on);
    if (!on) {
      this.glowing.end(); this.glowing = null;
      if (this.layFlat && back) store.show({ threeD: true });
      this.layFlat = false;
      return;
    }
    if (this.page) this.closePage(false);
    this.stage.overlay.close();
    this.layFlat = store.view.trading && store.view.threeD;
    this.glowing = new GlowMode(this.stage, store, () => this.moveGlow(false));
    if (this.layFlat) store.show({ threeD: false });
    this.glowing.focus();
    this.say({ text: "Drag the light on the card, or use the arrow keys.", brief: true });
  }

  async exportPng(both) {
    if (!(both && this.page instanceof PrintPage) && !this.page?.touched) this.closePage(false);
    this.finish.quiet();
    await this.files.export(both, (on) => this.finish.busy(on));
    this.finish.show(this.stage.pose);
  }

  drop({ paths, x, y }) {
    document.body.classList.remove("dropping");
    this.guide?.close();
    if (document.querySelector("dialog[open]") || !paths.length) return;
    const [path] = paths;
    if (/\.txt$/i.test(path)) return this.files.open(path);
    if (this.page?.drop?.(paths)) return;
    const on = document.elementsFromPoint(x, y).some((e) => e.dataset?.part === "logo" || e.dataset?.drop === "logo");
    this.usePicture(on ? "logo" : "portrait", path);
  }

  // ---- keyboard

  #keys() {
    const { store, files } = this;
    const calls = {
      n: () => files.newCard(), o: () => files.open(), s: (e) => files.saveNow(e.shiftKey), e: () => this.exportPng(false), z: (e) => (e.shiftKey ? this.redo() : this.undo()), y: () => this.redo(),
      1: () => store.show({ trading: false }), 2: () => store.show({ trading: true }), 3: () => store.view.trading && store.show({ threeD: !store.view.threeD }), 4: () => this.stage.flip(),
      f: () => this.actions.pickTraits(Math.min(store.profile.traits.length, store.catalog.maxTraits - 1)),
    };
    window.addEventListener("keydown", (e) => {
      if (document.querySelector("dialog[open]")) return;
      // without preventDefault the same press would close the question that it opens
      if (e.key === "Escape") { if (this.glowing) return this.moveGlow(false); if (this.page) { e.preventDefault(); this.page.leave(() => this.closePage()); } return; }
      if (e.key === "F6") { e.preventDefault(); return this.#region(e.shiftKey ? -1 : 1); }
      const call = e.ctrlKey && !e.altKey && calls[e.key.toLowerCase()];
      if (call) { e.preventDefault(); if (!e.repeat || /[zy]/i.test(e.key)) call(e); }
    });
    // the program is not a web page: no page menu, no zoom, no dragged pictures
    window.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, textarea")) e.preventDefault(); });
    window.addEventListener("wheel", (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
    window.addEventListener("dragstart", (e) => e.preventDefault());
  }

  #region(by) {
    const all = [this.bar, this.stage.root, this.page?.root ?? this.driver.root, this.design.root, this.finish.root].filter((e) => !e.hidden), at = all.findIndex((e) => e.contains(document.activeElement));
    for (let i = 1; i <= all.length; i++) {
      const first = [...all[(at + by * i + all.length * 2) % all.length].querySelectorAll("button, input, textarea, [tabindex]")].find((e) => !e.disabled && e.tabIndex >= 0 && e.checkVisibility() && !e.closest("[inert]"));
      if (first) return first.focus();
    }
  }
}

ask("start").then((start) => new App(start).run()).catch((e) => {
  document.body.textContent = `StatRacers could not start: ${e.message}`;
  ask("window", { action: "show" });
  throw e;
});
