// Getting values into a game: which ways there are, reading, and the review in which the person decides about each value.
import { ask } from "../../core/bridge.js";
import { day, fileName, gameOf, origin, speaks, SURE, words } from "../../core/games.js";
import { plain } from "../../core/rules.js";
import { button } from "../controls.js";
import { el, icon, write } from "../dom.js";
import { question } from "../messages.js";
import { typed } from "../typing.js";
import { change, crop, GONE, heading, row, Sheet, showPicture, side, textBox, ValueBox } from "./parts.js";
import { LINKED } from "./refreshing.js";
import { owner, usable } from "./whose.js";

const PICTURE = /\.(png|jpe?g|bmp|gif|webp|tiff?)$/i;
const many = (n, one, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;

/** What the state of a service means, in a few words. */
export const LINKS = { "disabled": "Switched off", "not-connected": "Not connected", "connected": "Connected", "key-needed": "Needs a new key", "not-for-this-game": "Not for this game", "offline": "Offline at the last try", "trouble": "The last try failed" };

export class ImportPage extends Sheet {
  dropText = ["Drop screenshots of this game to read them", "Tables and result files work too"];

  constructor(store, actions, key) {
    super("Import values", actions, () => actions.game(key));
    Object.assign(this, { store, key, title: store.registry.title(gameOf(store.racer, key)) });
    this.sheet.append(el("p.help", {}, "Looking for the ways this game offers…"));
    this.ready = this.#ways();
  }
  get game() { return gameOf(this.store.racer, this.key); }
  update() { if (!this.game) queueMicrotask(() => { if (this.root.isConnected) this.actions.closePage(); }); }
  get #open() { return !this.closed && this.root.isConnected && !!this.game; }

  /** Only what works for this game on this platform is offered. */
  async #ways() {
    const { game, store, store: { registry } } = this, rules = registry.rules(game);
    try {
      const [ways, { ai }] = await Promise.all([ask("methods", { game: game.game, platform: game.platform }), ask("services")]);
      this.ai = LINKED.includes(ai.state) ? ai : null;
      const box = (...x) => el("div.ways", {}, x.flat()), why = ways.folders.length ? [] : rules?.limits ?? [];
      this.sheet.replaceChildren(...[
        el("div.where", {}, el("b", {}, this.title), el("small", {}, "You see every value before it is taken over.")),
        heading("From screenshots"),
        box(ways.pictures ? row("Read screenshots", "On this PC, nothing is sent. One or several pictures of the game's statistics.", () => this.#pick(false), { end: "picture" }) : el("p.help", {}, "Windows has no text recognition installed for English on this PC, so screenshots cannot be read here."),
          this.ai ? row("Read screenshots with AI", `${ai.receiver} reads them. Better with unusual lettering. You are asked before anything is sent.`, () => this.#pick(true), { end: "picture" }) : row("Read screenshots with AI", `${LINKS[ai.state]}. Optional, for unusual lettering.`, () => this.#account("ai")),
          row("How to get the numbers", registry.guide(game).places[0], () => this.actions.guide(this.key), { end: "info" })),
        ways.folders.length > 0 && heading("From this PC", "Only read, never changed"),
        ways.folders.length > 0 && box(ways.folders.map((f) => this.#folder(f))),
        why.length > 0 && heading("From this PC"),
        why.length > 0 && el("div.known", {}, why.map((l) => el("p.help", {}, l))),
        heading("From a file"),
        box(ways.exports.map((x) => row(x.name, x.about, () => this.#file(), { end: "open" })), row("A table or list", "A name and a value in each line, for example a table saved from Excel as CSV. JSON and XML work too.", () => this.#file(), { end: "open" })),
        ways.services.length > 0 && heading("From a linked account", "Optional"),
        ways.services.length > 0 && box(ways.services.map((s) => (LINKED.includes(s.state) ? row(`Get values from ${s.name}`, s.trouble || [`Connected${s.account && ` as ${s.account}`}`, s.use.state !== "here" && (owner(store, s) ? `used for ${owner(store, s)}` : "no driver chosen yet")].filter(Boolean).join(", "), () => this.#service(s)) : row(s.name, `${LINKS[s.state]}. Click to link it.`, () => this.#account(s.id))))),
        heading("By hand"),
        box(row("Type the values", "Always possible, for every statistic", () => this.actions.game(this.key))),
      ].filter(Boolean));
    } catch (e) { this.sheet.replaceChildren(el("p.help", {}, e.message)); }
  }

  #folder(f) {
    const found = f.places.length > 0;
    return el("div.way", {}, el("span.words", {}, el("b", {}, f.name), el("span", {}, f.about), el("small", {}, found ? f.places.join("\n") : "The folder was not found on this PC.")),
      el("div.buttons", {}, found && button("Look there", { icon: "search", onclick: () => this.#look(f) }), f.id !== "steam-local" && button("Choose a folder…", { onclick: async () => { const { path } = await this.#try(ask("pick-folder")) ?? {}; if (path) this.#look(f, path); } })));
  }

  // ---- reading

  /** Runs one step; what goes wrong is said, and the page stays as it is. */
  async #try(work) { try { return await work; } catch (e) { if (this.#open) this.actions.say({ text: e.message, bad: true }); return null; } }

  /** One import at a time, or the first one would be lost without a word. */
  #taken() {
    if (this.run) this.actions.say({ text: "One import at a time. Finish or cancel this one first.", brief: true });
    return !!this.run;
  }

  /** Shows what is going on. The answer also knows whether the person has stopped it. */
  #busy(text) {
    const line = el("b", {}, text), run = this.run = {}, page = this;
    // what went wrong the last time says nothing about this one
    this.actions.say(null);
    if (!this.kept) { this.kept = [...this.sheet.childNodes]; this.from = document.activeElement; }
    this.sheet.replaceChildren(el("div.reading", { role: "status" }, el("i.wheel"), line, button("Cancel", { onclick: () => this.#rest() })));
    this.sheet.querySelector("button").focus({ preventScroll: true, focusVisible: false });
    return { say: (t) => write(line, t), get stopped() { return page.run !== run; } };
  }
  #rest() {
    this.run = null;
    if (!this.kept) return;
    this.sheet.replaceChildren(...this.kept);
    this.kept = null;
    (this.sheet.contains(this.from) ? this.from : this.back).focus({ preventScroll: true, focusVisible: false });
  }
  /** Asks something in the middle of an import. */
  #ask(...contents) { this.sheet.replaceChildren(...contents); this.sheet.querySelector("button:enabled")?.focus({ preventScroll: true, focusVisible: false }); }

  async #pick(ai) {
    const { paths } = await this.#try(ask("pick-pictures")) ?? {};
    if (paths) this.pictures(paths, ai);
  }

  /** Nothing leaves the PC without this question. */
  async #allowed(n) {
    const { ai } = this, cost = ai.models.find((m) => m.id === ai.model)?.cost;
    if (ai.local) return true;
    return question({
      title: `Send ${many(n, "picture")} to ${ai.receiver}?`,
      text: [`${n === 1 ? "The picture is" : "The pictures are"} sent over the internet with the names of this game's statistics. Everything that can be seen in ${n === 1 ? "it" : "them"} goes along, such as names of other players. Your driver profile is not sent.`, ...(cost ? [`Your account there is charged for it: ${cost}`] : ["Whether it costs something depends on your account there."])],
      buttons: [{ label: n === 1 ? "Send it" : "Send them", value: true }, { label: "Read on this PC instead", value: null }, { label: "Cancel", value: false }],
    });
  }

  async pictures(paths, ai) {
    if (this.#taken()) return;
    if (ai) { const go = await this.#allowed(paths.length); if (go === false || this.#taken()) return; ai = !!go; }
    const { game, own } = this, work = this.#busy(""), all = { findings: [], prints: [], taken: [] }, failed = [];
    let source = { kind: "picture" };
    for (const [n, path] of paths.entries()) {
      work.say(paths.length > 1 ? `Reading picture ${n + 1} of ${paths.length}…` : "Reading the picture…");
      try { const { haul } = await ask("from-picture", { game: game.game, name: this.title, path, n, send: ai, own }); source = haul.source; all.findings.push(...haul.findings); all.prints[n] = haul.prints[0]; all.taken[n] = haul.taken[0]; } catch (e) { failed.push(e.message); all.prints[n] = all.taken[n] = ""; }
      if (work.stopped || !this.#open) return;
    }
    if (!all.findings.length) { this.#rest(); return this.actions.say({ text: failed[0] ?? `No statistic of this game was recognized in ${paths.length > 1 ? "the pictures" : "the picture"}. A closer, sharper screenshot helps; typing always works.`, bad: true }); }
    this.#review({ ...all, source, notes: failed, checked: false, files: paths }, work);
  }

  /** Statistics the person added to this game; a source may name them too. */
  get own() { const { game } = this; return game.entries.filter((e) => !this.store.registry.stat(game, e.key) && (e.group ?? "statistic") === "statistic" && e.label).map((e) => ({ label: e.label, kind: e.kind ?? "text" })); }

  async #file(path = null) {
    path ??= (await this.#try(ask("pick-data")))?.paths?.[0];
    if (path && !this.#taken()) this.#from(`Reading ${fileName(path)}…`, "from-data", { game: this.game.game, name: this.title, own: this.own, path });
  }
  #look(f, place) { this.#from("Looking through the files…", "from-folder", { game: this.game.game, reader: f.id, place }); }
  /** The page of an account, and back here from it. */
  #account(id) { this.actions.accounts(() => this.actions.importing(this.key), id, { key: this.key }); }

  async #service(s) {
    if (!(await usable(this.store, this.actions, [s.id])).length || !this.#open) return;
    this.#from(`Asking ${s.name}…`, "from-service", { game: this.game.game, service: s.id });
  }

  async #from(text, call, body) {
    const work = this.#busy(text), r = await this.#try(ask(call, body));
    // how the service stands may have changed with it
    if (call === "from-service") this.actions.linked.load().catch(() => {});
    if (work.stopped || !this.#open) return;
    if (!r) return this.#rest();
    if (r.haul) return this.#review(r.haul, work, r);
    if (r.lines) return this.#which(r.lines, (line) => this.#from(text, call, { ...body, line }));
    if (r.people) return this.#who(r);
    this.#rest();
  }

  /** A table with several drivers: which line is it? */
  #which(lines, take) {
    this.#ask(heading("Which line is yours?", `${lines.length} lines`), el("div.ways", {}, lines.map((l, i) => row(l, null, () => take(i)))), button("Back", { icon: "back", onclick: () => this.#rest() }));
  }

  /** Results name everyone who drove. Only the person knows which names are theirs. */
  #who({ people, read, scan }) {
    // accounts on this PC, such as those of Steam, have no races
    const mine = new Set(people.filter((p) => p.me).map((p) => p.id)), races = people.some((p) => p.sessions > 0);
    const go = button("Continue", { kind: "primary", onclick: () => this.#from(races ? "Adding up your races…" : "One moment…", "from-people", { scan, who: [...mine] }) });
    const line = (p) => { const e = row(p.name || p.id, races ? many(p.sessions, "result") : null, () => { if (mine.has(p.id)) mine.delete(p.id); else mine.add(p.id); show(); }, { end: "check" }), show = () => { e.classList.toggle("on", mine.has(p.id)); e.setAttribute("aria-pressed", mine.has(p.id)); go.disabled = !mine.size; }; show(); return e; };
    this.#ask(heading("Which of these are you?", races ? `${many(read, "file")} read. Choose every name you drove under.` : "Several people have an account on this PC. Choose yours."), el("div.ways.pick", {}, people.map(line)), el("p.help", {}, "Asked once: your choice is remembered on this PC, not in your profiles."), el("div.buttons", {}, go, button("Back", { icon: "back", onclick: () => this.#rest() })));
  }

  /** The person that was remembered is not the right one this time: the same files, and the question again. */
  who(read) { this.ready.then(() => { if (!this.#open || this.#taken()) return; this.#busy(""); this.#who(read); }); }

  /** `read` is what was found in files that name people; with `me` it was clear who the person is. */
  async #review(haul, work, read = null) {
    const r = await this.#try(ask("review", { racer: this.store.racer, game: this.key, haul }));
    if (work.stopped || !this.#open) return;
    this.#rest();
    if (r) this.actions.openPage(new ReviewPage(this.store, this.actions, this.key, { ...haul, notes: [...haul.notes, ...r.notes] }, r.rows, { read: read?.me && read }));
  }

  drop(paths) {
    const seen = paths.filter((p) => PICTURE.test(p));
    this.ready.then(() => { if (!this.#open || this.#taken()) return; if (seen.length) this.pictures(seen, false); else this.#file(paths[0]); if (paths.length > (seen.length || 1)) this.actions.say({ text: seen.length ? "The pictures are read now. Drop tables and other files on their own." : `${fileName(paths[0])} is read now. Drop the others one after another.` }); });
    return true;
  }
}

/** Every value with what it was read from. Nothing gets into the profile except what is ticked here. */
export class ReviewPage extends Sheet {
  /** `read`: see `ImportPage`. `taken` runs when the person has decided. */
  constructor(store, actions, key, haul, rows, { up = () => actions.importing(key), read = null, taken = null } = {}) {
    super("Check the values", actions, up, "Cancel");
    Object.assign(this, { store, key, haul, taken, parts: [] });
    const { registry } = store, game = this.game;
    /** The values were read from pictures, so there is something to compare them with. */
    this.seen = ["picture", "ai"].includes(haul.source.kind);
    this.stats = registry.rules(game)?.statistics ?? []; this.common = registry.extra(game);
    this.own = game.entries.filter((e) => !registry.stat(game, e.key) && e.label);
    /** Nothing to decide about these. They are kept as the history of their values, so that every source stays known. */
    this.quiet = rows.filter((r) => r.state === "same" || r.state === "older");
    const same = this.quiet.filter((r) => r.state === "same"), older = this.quiet.filter((r) => r.state === "older"), rest = rows.filter((r) => !this.quiet.includes(r));
    this.go = button("", { kind: "primary", onclick: () => this.#take() });
    const from = origin({ source: haul.source });
    this.sheet.append(el("div.where", {}, el("b", {}, registry.title(game)), el("small", {}, haul.source.kind === "typed" ? "" : `From: ${from}`)));
    if (read) this.sheet.append(el("div.me", {}, el("span", {}, "Read as ", el("b", {}, read.me.join(", "))), button("Not me", { kind: "small-text", title: "Choose another name. It is remembered on this PC", onclick: () => this.leave(() => actions.importing(key).who(read)) })));
    if (haul.notes.length) this.sheet.append(el("div.known", {}, haul.notes.map((n) => el("p.help", {}, n))));
    if (rest.length) {
      if (!haul.checked) this.sheet.append(el("p.help", {}, `${this.seen ? "Compare each value with its picture. " : ""}Correct what is wrong, untick what you do not want.`));
      this.parts = rest.map((r) => new Found(this, r));
      this.sheet.append(el("div.found", {}, this.parts.map((p) => p.root)));
    }
    if (same.length) this.sheet.append(heading("Already there", `${many(same.length, "value")} the same as now: ${same.map((r) => r.label).join(", ")}`));
    if (older.length) this.sheet.append(heading("Changes nothing"), el("div.known", {}, older.map((r) => el("p.help", {}, el("b", {}, `${r.label}: ${words(r.value, r.kind, r.unit)}`), ` ${r.note}`))));
    this.foot(!haul.checked && rest.length > 1 && button("All are right", { title: "Marks every value as checked and ticks those that are new", onclick: () => this.#allRight() }), this.go);
    this.count();
  }
  get game() { return gameOf(this.store.racer, this.key); }
  update() { if (!this.game) queueMicrotask(() => { if (!this.closed) this.actions.closePage(); }); }

  holds = "Finish checking the values first.";
  dropText = ["Finish checking these values first", ""];
  drop() { this.actions.say({ text: this.holds, brief: true }); return true; }

  /** What was ticked or corrected here is work, and is not thrown away without a question. */
  mayLeave() {
    if (!this.touched) return true;
    return question({ title: "Leave without taking the values over?", text: ["What you ticked and corrected here is lost. Your game stays as it is."], buttons: [{ label: "Back to the values", value: false }, { label: "Leave", value: true }], escape: false })
      .then((yes) => { if (yes) this.touched = false; return yes; });
  }

  /** Says that every value was read correctly. Whether one replaces a different value that is there stays a decision of its own. */
  #allRight() {
    const taken = new Set(this.parts.filter((p) => p.row.use && p.row.key).map((p) => p.row.key));
    let open = 0;
    for (const p of this.parts) {
      const { row } = p;
      if (!p.fits) continue;
      Object.assign(row, { checked: true, sure: 100 });
      if (!row.use && row.state === "differs") open += 1;
      else if (!row.use && !taken.has(row.key)) p.tick(true);
      if (row.use && row.key) taken.add(row.key);
      p.update();
    }
    this.touched = true;
    this.count();
    if (open) this.actions.say({ text: `${many(open, "value")} differ${open === 1 ? "s" : ""} from what is there. Tick what should replace it.` });
  }

  count() {
    const n = this.parts.filter((p) => p.row.use).length;
    write(this.go.lastChild, n ? `Take over ${many(n, "value")}` : "Take over nothing");
  }

  /** Two values cannot be the same statistic. */
  only(part) { for (const p of this.parts) if (p !== part && part.row.key && p.row.key === part.row.key && p.row.use) p.tick(false); }

  async #take() {
    // a value in the box that is still being typed in belongs to it
    if (!(await typed()) || this.closed) return;
    const { store, actions, haul } = this, rows = [...this.parts.map((p) => p.row), ...this.quiet], nameless = this.parts.find((p) => p.row.use && !p.row.key && !p.row.label.trim());
    if (nameless) { nameless.name.box.focus(); return actions.say({ text: "Give this value a name first.", bad: true, brief: true }); }
    this.go.disabled = true;
    try {
      await store.counting;
      const { taken, left, began, learned } = await change(store, "import values", "take", { game: this.key, source: haul.source, rows, levels: store.profile.level });
      if (this.closed) return;
      this.touched = false;
      this.taken?.();
      await store.counting;
      actions.game(this.key);
      const known = `${left ? ` There is no room for ${many(left, "more value")} in this game.` : ""}${learned ? ` ${many(learned, "name")} remembered for the next time.` : ""}`, set = began && store.totals?.ratings.some((r) => r.value !== null);
      if (!taken) actions.say({ text: "Nothing was taken over.", brief: true });
      else if (set) actions.say({ text: `${many(taken, "value")} taken over. Your games now set the driver statistics on the card.${known}`, good: true, action: { label: "How?", run: () => actions.portfolio() } });
      else actions.say({ text: `${many(taken, "value")} taken over.${known}`, good: true, action: { label: "All games together", run: () => actions.portfolio() } });
    } catch (e) { actions.say({ text: e.message, bad: true }); } finally { this.go.disabled = false; }
  }
}

/** What a value can be that is not in the list of the game. */
const NEW = "new:", KINDS = { statistic: "A statistic", record: "A personal record", vehicle: "A vehicle", achievement: "An achievement" };

/** One value of the review. */
class Found {
  constructor(page, row) {
    Object.assign(this, { page, row });
    const { actions, stats, common, own } = page, { registry } = page.store;
    /** The name as the source has it. The name of one of the game's statistics says nothing once the person has chosen something else. */
    this.read = row.key ? "" : row.label;
    this.box = el("button.tick", { type: "button", role: "checkbox", onclick: () => { page.touched = true; this.tick(!row.use); if (row.use) { row.checked ||= row.sure < SURE; page.only(this); } page.count(); this.update(); } }, icon("check"));
    const option = (value, text) => el("option", { value }, text);
    this.what = el("select.what", { "aria-label": "What is this value?", onchange: () => this.#means(this.what.value) },
      stats.length > 0 && el("optgroup", { label: "This game" }, stats.map((s) => option(s.id, s.name))),
      common.length > 0 && el("optgroup", { label: "Known from other games" }, common.filter((s) => !s.made || s.id === row.key).map((s) => option(s.id, s.name))),
      own.length > 0 && el("optgroup", { label: "Your own" }, own.map((e) => option(e.key, e.label))), el("optgroup", { label: "Something new of my own" }, Object.entries(KINDS).map(([group, name]) => option(NEW + group, name))));
    this.what.value = row.key || NEW + row.group;
    this.name = textBox("Name of the value", registry.limits.stat, { value: row.label, hint: "Name it", say: actions.say, set: (v) => { page.touched = true; row.label = v; } });
    this.value = new ValueBox(row.label, { about: () => ({ kind: row.kind, unit: row.unit, words: row.words, own: !row.words.length }), now: () => (row.value === null ? undefined : { value: row.value, unit: row.unit }), say: actions.say, undo: () => {},
      set: (r) => { page.touched = true; if (r) Object.assign(row, { was: row.was || row.seen, value: r.value, unit: r.unit, kind: r.kind, checked: true, sure: 100 }); else row.value = null; this.tick(true); this.#compare(); page.only(this); page.count(); this.update(); } });
    this.note = el("p.help"); this.right = el("div.right", {}, this.value.root);
    this.proof = el("div.proof"); this.sides = el("div.sides");
    this.root = el("div.finding", {}, this.box, el("div.names", {}, this.what, this.name.box), this.right, this.proof, this.note, this.sides);
    this.update();
  }

  /** The place in the picture the value was read from, or the text of the file. */
  #show() {
    const { row, page } = this, spot = row.spot?.[1], now = JSON.stringify([row.file, spot, row.seen]);
    if (now === this.shown) return;
    this.shown = now;
    this.proof.replaceChildren(...[spot ? crop(row.file, spot, () => showPicture(row.file, spot, page.actions.say), GONE) : row.seen && el("small.seen", {}, `Read: ${row.seen}`), row.said && plain(row.said) !== plain(row.label) && el("small.seen", {}, `Name there: “${row.said}”`)].filter(Boolean));
  }

  /** Values that disagree, side by side with their sources: what is there now, the new one, and others from the same import. */
  #compareAll() {
    const { row, page } = this, { source } = page.haul;
    // a better reading of the same thing is only taken without a look when it is plausible
    if (row.state === "update" && !row.use) this.odd = true;
    const now = row.now && row.now.value !== null && (row.state === "differs" || (row.state === "update" && this.odd)) && row.value !== null ? row.now : null, now_ = JSON.stringify([now, row.also, row.use, row.value, row.unit, row.file, row.spot, row.was]);
    if (now_ === this.sided) return;
    this.sided = now_;
    this.sides.hidden = this.proof.hidden = false;
    this.sides.hidden = !now && row.also.every((o) => o.quiet);
    // the same picture once is enough
    this.proof.hidden = !this.sides.hidden;
    if (this.sides.hidden) return;
    const { say } = page.actions, { kind } = row, as = (r) => ({ ...r, source, date: "", spot: r.spot?.[1] }), done = () => { page.touched = true; page.only(this); page.count(); };
    this.sides.replaceChildren(...[
      now && side("There now", now, { kind, say, on: !row.use, use: row.use && (() => { this.tick(false); done(); }), label: "Keep this" }),
      side(now ? "New" : "Chosen here", as(row), { kind, say, on: row.use, use: !row.use && (() => { row.checked = true; this.tick(true); done(); }) }),
      ...row.also.map((o, i) => !o.quiet && side("Another place says", as(o), { kind, say, use: () => {
        const keys = ["value", "unit", "said", "seen", "sure", "spot", "file", "print", "taken"], was = Object.fromEntries(keys.map((k) => [k, row[k]]));
        for (const k of keys) row[k] = o[k];
        row.also[i] = { ...was, quiet: false }; row.was = ""; row.checked = true;
        this.#compare(); this.tick(true); done();
      } })),
    ].filter(Boolean));
  }

  /** Whether there is something to take over. A car or an achievement needs no value. */
  get fits() { return this.row.value !== null || speaks(this.row.group); }
  tick(on) { this.row.use = on && this.fits; this.update(); }

  /** The person says the value belongs to another statistic; the text that was read is understood anew. */
  async #means(chosen) {
    const { row, page } = this, key = chosen.startsWith(NEW) ? "" : chosen, stat = [...page.stats, ...page.common].find((s) => s.id === key), mine = page.own.find((e) => e.key === key);
    Object.assign(row, { key, group: key ? mine?.group ?? "statistic" : chosen.slice(NEW.length), label: stat?.name ?? mine?.label ?? this.read, words: stat?.words ?? [], kind: stat?.kind ?? mine?.kind ?? row.kind });
    page.touched = true;
    this.name.set(row.label);
    const text = row.seen || (row.value === null ? "" : words(row.value, row.kind, row.unit)), r = text ? await ask("value", stat ? { kind: stat.kind, text, unit: stat.unit ?? "", words: row.words } : { text }) : {};
    Object.assign(row, r.value === undefined ? { value: null, unit: stat?.unit ?? "" } : { value: r.value, unit: r.unit, kind: r.kind });
    // another kind of value needs another kind of box
    const fresh = new ValueBox(row.label, { about: this.value.about, now: this.value.now, set: this.value.set, say: this.value.say, undo: () => {} });
    this.value.root.replaceWith(fresh.root); this.value = fresh;
    row.checked = true;
    this.#compare();
    this.tick(true);
    page.only(this); page.count();
    if (!key) { this.name.box.focus(); this.name.box.select(); }
  }

  #compare() {
    const { row, page } = this, e = page.game.entries.find((x) => (row.key ? x.key === row.key : x.label && (x.group ?? "statistic") === row.group && plain(x.label) === plain(row.label)));
    row.now = e?.now ?? null;
    row.state = !row.now || row.now.value === null ? "new" : row.now.value === row.value && (row.now.unit ?? "") === row.unit ? "same" : "differs";
  }

  update() {
    this.#show(); this.#compareAll();
    const { row, page } = this, unsure = row.sure < SURE && !row.checked && !(row.value === null && speaks(row.group));
    this.box.setAttribute("aria-checked", !!row.use);
    this.box.setAttribute("aria-label", `Take over ${row.label}`);
    this.box.disabled = !this.fits;
    this.root.classList.toggle("off", !row.use);
    this.root.classList.toggle("unsure", unsure);
    this.name.box.hidden = !!row.key;
    this.value.name = row.label;
    this.value.update();
    const there = row.now && row.now.value !== null && row.state !== "new" && this.sides.hidden ? `Now: ${words(row.now.value, row.kind, row.now.unit)} (${[origin(row.now), day(row.now.date)].filter(Boolean).join(", ")}). ${row.use ? "It is replaced, and you can bring it back later." : row.value === null ? "It stays." : "It stays, and the new one is kept beside it."}` : "";
    const text = [unsure && (row.value === null ? page.seen && "The name is there, but its value could not be read. Type it if you know it." : page.seen && !row.note && "Hard to read. Please compare."), row.note, there].filter(Boolean).join(" ");
    write(this.note, text);
    this.note.hidden = !text;
  }
}
