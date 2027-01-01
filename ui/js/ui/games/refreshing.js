// The linked accounts as the interface knows them: how each one stands, and the runs that ask them about every game: "Refresh
// data" about those that are there, "Import all racing games" about all the account has.
import { ask } from "../../core/bridge.js";
import { gameOf } from "../../core/games.js";

/** Longest wait, in seconds, that a run sits out by itself, and how often it does that for one service. */
const PATIENCE = 60, WAITS = 3;
/** Services that can be asked. */
export const LINKED = ["connected", "trouble", "offline"];

const many = (n, one, more) => `${n} ${n === 1 ? one : more}`;
const second = () => new Promise((go) => setTimeout(go, 1000));
/** Whether the same would happen with every other game. */
const final = (trouble, haul) => ["key", "wait"].includes(trouble?.kind) || (trouble?.kind === "offline" && !haul);

export class Accounts {
  /** What the program said last; null until its first answer. */
  now = null;
  /** The run that is going on: { all, from, at, of, text, sure }. `all`: new games are looked for. `sure`: too late to cancel. */
  run = null;
  /** What came of the last one: { text, added, skipped, looks, failed, missing, before }. `before`: the games as they were, if it changed them. */
  last = null;
  /** The accounts that are being asked something. */
  busy = new Set();
  #watchers = new Set();

  constructor(store) {
    this.store = store;
    let { file } = store;
    store.watch((_, why) => {
      // another driver: what was fetched and what was found belong to the one before
      // and once the run is undone, its summary is not true any more
      if (why === "replaced" || (this.last?.before && this.last.before === store.racer)) { if (this.run || this.last) { this.run = this.last = null; this.#tell(); } }
      else if (this.last?.looks.some((l) => !gameOf(store.racer, l.key))) { this.last.looks = this.last.looks.filter((l) => gameOf(store.racer, l.key)); this.#tell(); }
      // an account belongs to a driver, so with the driver it stands differently
      if (this.now && (why === "replaced" || store.file !== file)) this.load().catch(() => {});
      ({ file } = store);
    });
  }

  watch(f) { this.#watchers.add(f); f(); return () => this.#watchers.delete(f); }
  #tell() { for (const f of [...this.#watchers]) f(); }

  get linked() { return this.now?.services.filter((s) => LINKED.includes(s.state)) ?? []; }
  /** Those that are used for the driver on screen. */
  get mine() { return this.linked.filter((s) => s.use.state === "here"); }
  service(id) { return this.now?.services.find((s) => s.id === id); }

  /** How things stand, without asking anyone outside this PC. */
  load() { return this.send(null, "services"); }

  /** Every such request answers with how things stand now. A late answer never takes the place of a newer one. */
  async send(id, call, body) {
    if (id) { this.busy.add(id); this.#tell(); }
    try {
      const r = await ask(call, body);
      if (r.services && !(this.now?.turn > r.turn)) this.now = r;
      return r;
    } finally { this.busy.delete(id); this.#tell(); }
  }

  stop() { if (this.run && !this.run.sure) { this.run = null; this.#tell(); return true; } return false; }
  /** Puts the summary away. */
  close() { this.last = null; this.#tell(); }
  settled(look) { if (this.last) { this.last.looks = this.last.looks.filter((l) => l !== look); this.#tell(); } }

  /** One request, with the short waits a service asks for. `run`: { waited, on, show }. Null once the run was stopped. */
  async #patient(run, name, call, body) {
    for (;;) {
      const r = await ask(call, body).catch((e) => ({ trouble: { kind: "other", text: e.message } }));
      if (!run.on()) return null;
      const { trouble } = r, times = run.waited.get(body.service) ?? 0;
      if (trouble?.kind !== "wait" || trouble.wait === null || trouble.wait > PATIENCE || times >= WAITS) return r;
      run.waited.set(body.service, times + 1);
      for (let s = Math.max(1, trouble.wait); s > 0; s--) { run.show(`${name} asks to wait. Going on in ${many(s, "second", "seconds")}.`); await second(); if (!run.on()) return null; }
    }
  }

  /** What these accounts say about one game that is not in the list yet: { hauls, troubles }. Null once `on()` is false. */
  async look(services, game, { on, show }) {
    const run = { waited: new Map(), on, show }, hauls = [], troubles = [], number = Date.now();
    for (const s of services) {
      show(`Asking ${s.name}…`);
      const r = await this.#patient(run, s.name, "refresh-ask", { service: s.id, game, run: number });
      if (!r) return null;
      if (r.useful) hauls.push(r.haul);
      if (r.trouble) troubles.push({ ...r.trouble, id: s.id, name: s.name });
    }
    // what the services said meanwhile is part of how they stand
    this.load().catch(() => {});
    return { hauls, troubles };
  }

  /** Asks these services about every game of the driver they know. */
  refresh(ids) { return this.#go(ids, false); }
  /** Asks them which racing games there are, and brings those that are not in the list together with their values. */
  importAll(ids) { return this.#go(ids, true); }

  /**
   * One game after another. Nothing in the profile changes before the end, and then it is one step. Answers with { text, changed,
   * began, empty }, or null when it was stopped.
   */
  async #go(ids, all) {
    if (this.run) return null;
    const { store } = this, run = this.run = { all, from: "", at: 0, of: 0, text: "One moment…", sure: false, waited: new Map(), on: () => this.run === run, show: (text) => { run.text = text; this.#tell(); } }, number = Date.now();
    const asks = [], given = new Map(), found = { idle: [], elsewhere: [], others: [], failed: [] };
    this.last = null;
    try {
      run.show(run.text);
      const plan = all ? null : await ask("refresh-plan", { racer: store.racer, services: ids });
      for (const id of all ? ids : [null]) {
        if (!run.on()) return null;
        let mine = plan?.asks;
        if (all) {
          const { name } = this.service(id);
          Object.assign(run, { from: name.replace(/ \(.*/, ""), at: 0, of: 0 });
          run.show("Looking for racing games…");
          const r = await this.#patient(run, name, "library", { racer: store.racer, service: id, run: number });
          if (!r) return null;
          if (r.trouble) { found.failed.push({ id, kind: r.trouble.kind, name, text: r.trouble.text, titles: [] }); continue; }
          found.idle.push(...r.idle); found.elsewhere.push(...r.elsewhere);
          if (r.others) found.others.push([name, r.others]);
          mine = r.asks;
        }
        run.of = mine.length;
        asks.push(...mine);
        for (const [n, a] of mine.entries()) {
          run.at = n;
          // the other services go on
          if (given.has(a.service)) { a.trouble = given.get(a.service); continue; }
          run.show(all ? a.title : `${a.name}: ${a.title}`);
          const r = await this.#patient(run, a.name, "refresh-ask", { service: a.service, game: a.game, run: number });
          if (!r) return null;
          Object.assign(a, { haul: r.haul, trouble: r.trouble, useful: r.useful });
          if (final(r.trouble, r.haul)) given.set(a.service, r.trouble);
        }
        run.at = run.of;
      }
      run.sure = true;
      run.show("Taking over what is new…");
      const hauls = asks.flatMap((a) => (a.add ? (a.useful ? [{ add: a.add, haul: a.haul }] : []) : a.haul?.findings.length ? a.keys.map((game) => ({ game, haul: a.haul })) : []));
      let done = { games: [], began: false, full: [] }, changed = false, sent;
      while (hauls.length) {
        await store.counting;
        if (!run.on()) return null;
        sent = store.racer;
        done = await ask("refresh-take", { racer: sent, hauls, levels: store.profile.level });
        if (!run.on()) return null;
        if (store.racer !== sent) continue;
        store.changeGames(all ? "import all racing games" : "refresh data", () => done.racer);
        changed = store.racer !== sent;
        break;
      }
      this.last = { ...summary({ all, asks, done, hauls, found, racer: store.racer, name: (g) => store.registry.title(g) }), before: changed && sent };
      return { text: this.last.text, changed, began: done.began, empty: !asks.length && !found.failed.length };
    } finally {
      if (run.on()) this.run = null;
      if (this.last && !this.last.text) this.last = null;
      this.#tell();
      // what the services said meanwhile is part of how they stand
      this.load().catch(() => {});
    }
  }
}

/** One honest sentence about a run, and what is left to do. Every game counts once in each part it belongs to. */
function summary({ all, asks, done, hauls, found, racer, name }) {
  const added = new Set(), updated = new Set(), looks = [], fine = new Set(), broken = new Map(), missing = new Map();
  /** The place of a game that was asked about; one that did not come into the list is known by its id. */
  const keys = (a) => (a.add ? [racer.games.find((g) => g.game === a.game)?.key ?? `new ${a.game}`] : a.keys);
  for (const g of done.games) {
    fine.add(g.game);
    if (g.new) added.add(g.game); else if (g.taken) updated.add(g.game);
    if (g.look || g.left) looks.push({ key: g.game, haul: hauls[g.n].haul, count: g.look + g.left, full: !g.look });
  }
  for (const a of asks) for (const key of keys(a)) {
    if (a.trouble) broken.set(`${key} ${a.service}`, { key, title: a.title, id: a.service, kind: a.trouble.kind, name: a.name, text: a.trouble.text, part: !!a.haul?.findings.length });
    else if (a.add ? !a.useful : !a.haul.findings.length) missing.set(key, a.title);
  }
  for (const key of [...fine]) { missing.delete(key); if (added.has(key) || updated.has(key) || looks.some((l) => l.key === key)) fine.delete(key); }
  for (const b of broken.values()) { missing.delete(b.key); fine.delete(b.key); }
  const some = (part) => new Set([...broken.values()].filter((b) => b.part === part).map((b) => b.key)), part = some(true), none = some(false), look = new Set(looks.map((l) => l.key)), full = done.full ?? [];
  const parts = [all && (added.size ? many(added.size, "game added", "games added") : asks.length || !found.failed.length ? "No new game" : "Nothing could be looked up"), updated.size ? many(updated.size, "game updated", "games updated") : !all && "No game updated", look.size && many(look.size, "needs a look", "need a look"), fine.size && `${fine.size} already up to date`,
    missing.size && `${missing.size} ${all ? "without data" : "not found"}`, part.size && `${part.size} only in part`, none.size && `${none.size} without an answer`, full.length && `${full.length} without room`].filter(Boolean);
  // one reason for many games is said once
  const failed = [...found.failed, ...Object.values(Object.groupBy(broken.values(), (b) => `${b.name}: ${b.text}`)).map((l) => ({ id: l[0].id, kind: l[0].kind, name: l[0].name, text: l[0].text, titles: l.map((b) => b.title) }))];
  // what one account has not can have come from another one
  const here = new Set(racer.games.map(name)), left = (titles) => [...new Set(titles)].filter((t) => !here.has(t));
  const skipped = [["Never played", left(found.idle)], ["On your list from another account or platform", [...new Set(found.elsewhere)]], ["No room, the list is full", full]].filter(([, l]) => l.length).map(([why, titles]) => ({ why, text: titles.join(", ") }));
  for (const [from, n] of found.others) skipped.push({ why: `${many(n, "other game", "other games")} at ${from}`, text: "Not in the list of StatRacers. The service does not say which of them are racing games." });
  return { all, text: asks.length || all ? `${parts.join(", ")}.` : "", added: [...added].map((k) => name(gameOf(racer, k))), skipped, looks, failed, missing: [...missing.values()] };
}
