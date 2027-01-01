// The card being edited, its history, and keeping the program up to date.

import { byGames } from "./nine.js";

const LONGEST = 100, PAUSE = 120;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export class Store {
  #sent = null; #watchers = new Set(); #past = []; #future = []; #open = null; #timer = 0; #sending = Promise.resolve(); #counted = null; #set = null; #own = new Map();
  /** All games together, as the program worked them out from `racer`: totals, the nine driver statistics with their reasons, sources. Null until the first answer. */
  totals = null;
  /** Ends when `totals` and the nine statistics fit to the games. Saving and exporting wait for it. */
  counting = Promise.resolve();

  /**
   * `send({ profile, view, racer })` tells the program what is on screen; it answers { dirty }. `racer` only comes along when it changed.
   * `count(racer)` answers with all games together.
   */
  constructor(shown, send, count) {
    Object.assign(this, { send, count });
    this.#take(shown);
    this.#follow(false);
  }

  /** `notes` are the problems that were found when the profile was opened. */
  #take({ profile, view, racer, file, dirty, notes = [] }) { Object.assign(this, { profile, view, racer, file, dirty, notes }); this.#sent = racer; this.#own.clear(); }
  #tell(why) { for (const f of this.#watchers) f(this, why); }

  /** Calls `f(store, why)` after every change; why is "edit", "view", "saved" or "replaced". */
  watch(f) { this.#watchers.add(f); f(this, "replaced"); return () => this.#watchers.delete(f); }

  /** Changes the profile. Changes with the same `key` in a row, such as one drag, are one step to undo. */
  change(label, edit, key = null) {
    const before = structuredClone(this.profile), { racer } = this;
    edit(this.profile);
    // what the games set can only be changed after `takeOver`
    this.profile.level = this.profile.level.map((v, i) => (byGames(this, i) ? before.level[i] : v));
    if (same(before, this.profile)) return;
    this.racer = this.#kept(before.level, this.profile.level);
    this.#remember({ label, profile: before, racer }, key);
  }

  /** The same for the driver's games. They are never changed in place, so a step can simply keep the earlier ones. */
  changeGames(label, edit, key = null) {
    const racer = structuredClone(this.racer), before = this.racer;
    this.racer = edit(racer) ?? racer;
    // a game that stayed the same is kept once, however many steps can be undone
    this.racer.games = this.racer.games.map((g) => { const old = before.games.find((x) => x.key === g.key); return old && same(old, g) ? old : g; });
    // comparing everything as text is slow with many games, and each of them has just been compared
    const rest = (r) => ({ ...r, games: null }), as = before.games.length === this.racer.games.length && this.racer.games.every((g, i) => g === before.games[i]);
    if (as && same(rest(before), rest(this.racer))) this.racer = before;
    else this.#remember({ label, profile: structuredClone(this.profile), racer: before }, key);
  }

  // ---- the nine driver statistics and the games

  /** While the games set some of the nine, the person's own numbers for the others are kept beside the games too. */
  #kept(was, now) {
    const { racer } = this, { nine } = racer;
    if (nine?.mode !== "games" || same(was, now)) return racer;
    const own = nine.own.length === now.length ? [...nine.own] : [...was];
    now.forEach((v, i) => { if (v !== was[i]) own[i] = v; });
    return { ...racer, nine: { ...nine, own } };
  }

  /** From now on the person sets this one of the nine themselves; it starts where the games had put it. */
  takeOver(i) {
    const v = this.profile.level[i];
    this.#own.set(i, { from: v, own: this.racer.nine.own[i] ?? null });
    this.changeGames(`set ${this.catalog.stats[i].name} yourself`, (r) => { r.nine.own[i] = v; r.nine.fixed = [...new Set([...r.nine.fixed, i])].sort((a, b) => a - b); });
  }

  /** The games set it again. Who only looked, and did not move it, keeps the number of their own from before. */
  giveBack(i) {
    const had = this.#own.get(i);
    this.changeGames(`let the games set ${this.catalog.stats[i].name}`, (r) => { r.nine.fixed = r.nine.fixed.filter((n) => n !== i); if (had && had.from === r.nine.own[i]) r.nine.own[i] = had.own; });
  }

  /** Lets the games set the nine driver statistics, or brings the person's own numbers back exactly as they were. */
  follow(on) {
    const before = { profile: structuredClone(this.profile), racer: this.racer }, { own } = this.racer.nine ?? {};
    if (!on && own?.length) this.profile.level = [...own];
    this.racer = { ...this.racer, nine: { mode: on ? "games" : "hand", own: on ? [...this.profile.level] : [], fixed: [] } };
    this.#remember({ label: on ? "follow the games" : "use my own numbers", ...before }, null);
  }

  /** Takes all games away in one step, with what they show on the cards. The nine go back to the person's own numbers; the next game starts anew. */
  dropGames() {
    const before = { profile: structuredClone(this.profile), racer: this.racer }, { racer } = this, { nine } = racer, none = { on: false, picks: [] };
    if (nine?.mode === "games" && nine.own.length) this.profile.level = [...nine.own];
    this.racer = { ...racer, games: [], levels: undefined, card: { ...racer.card, info: none, trading: { ...none } }, nine: nine?.mode === "games" ? { mode: "", own: [], fixed: [] } : nine };
    this.#remember({ label: "remove all games", ...before }, null);
  }

  /** Works everything out again when the games have changed. `set`: the nine may change with it; opening a file changes nothing. */
  #follow(set) {
    const { racer } = this;
    if (racer === this.#counted) {
      // an undone step was remembered before the nine had followed the games: they still belong to these games
      if (set && this.#set === racer) this.profile = { ...this.profile, level: [...this.totals.levels] };
      return;
    }
    this.#counted = racer; this.#set = null;
    this.counting = (async () => {
      let t;
      // while someone types, the program is only asked after the last letter
      if (set && this.#open !== null) { await new Promise((go) => setTimeout(go, PAUSE)); if (this.racer !== racer) return this.counting; }
      try { t = await this.count(racer); } catch (e) { return void console.error(e); }
      // the games have changed again meanwhile: that answer is on its way
      if (this.racer !== racer) return this.counting;
      this.totals = t;
      if (set && t.levels) this.#set = racer;
      if (!set || !t.levels || same(t.levels, this.profile.level)) return this.#tell("view");
      this.profile = { ...this.profile, level: t.levels };
      this.#changed("edit");
    })();
  }

  #remember(step, key) {
    if (!key || this.#open !== key) {
      this.settle(step);
      this.#past.push(step);
      if (this.#past.length > LONGEST) this.#past.shift();
    }
    this.#open = key;
    this.#future = [];
    this.#changed("edit");
  }

  /** Ends the current step. One that changed nothing in the end is dropped. `now` is how things stood when it ended. */
  settle(now = this) {
    if (this.#open === null) return;
    this.#open = null;
    const last = this.#past.at(-1);
    if (last && same(last.profile, now.profile) && same(last.racer, now.racer)) { this.#past.pop(); this.#tell("view"); }
  }

  #step(from, to) {
    this.settle();
    const step = from.pop();
    if (!step) return null;
    to.push({ label: step.label, profile: this.profile, racer: this.racer });
    this.profile = step.profile; this.racer = step.racer;
    this.#changed("edit");
    return step.label;
  }
  undo() { return this.#step(this.#past, this.#future); }
  redo() { return this.#step(this.#future, this.#past); }
  get undoes() { return this.#past.at(-1)?.label ?? null; }
  get redoes() { return this.#future.at(-1)?.label ?? null; }

  /** Info Card or Trading Card, flat or 3D. Not part of the history. */
  show(view) { Object.assign(this.view, view); this.#changed("view"); }

  #changed(why) {
    this.#follow(true);
    this.#tell(why);
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.flush(), PAUSE);
  }

  /** What the program needs to know. */
  get shown() { return { profile: this.profile, view: this.view, racer: this.racer === this.#sent ? undefined : this.racer }; }

  /** Sends what is on screen now; resolves when the program has it. */
  flush() {
    clearTimeout(this.#timer);
    this.#sending = this.#sending.then(async () => {
      await this.counting;
      const { racer } = this, { dirty } = await this.send(this.shown);
      this.#sent = racer;
      if (dirty !== this.dirty) { this.dirty = dirty; this.#tell("saved"); }
    }).catch((e) => {
      console.error(e);
      // the program may not know the latest change: treating it as unsaved is the safe side
      if (!this.dirty) { this.dirty = true; this.#tell("saved"); }
    });
    return this.#sending;
  }

  /** Another card: a new one or an opened profile. */
  replace(shown) { clearTimeout(this.#timer); this.#past = []; this.#future = []; this.#open = null; this.totals = null; this.#take(shown); this.#follow(false); this.#tell("replaced"); }

  /** The card is now in `file`. What was typed while the file window was open stays. */
  saved({ file, dirty }) { Object.assign(this, { file, dirty }); this.#tell("saved"); this.flush(); }
}
