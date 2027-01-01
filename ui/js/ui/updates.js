// New versions: the quiet look at the start, the line under Credits, and the window that tells about one. Nothing is replaced
// from here. The person downloads the updater from the release page, which opens in their own browser.
import { ask } from "../core/bridge.js";
import { day } from "../core/games.js";
import { button, Switch } from "./controls.js";
import { el, write } from "./dom.js";

const clock = (seconds) => new Date(seconds * 1000).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
const RELEASES = "Open the release page";

export class Updates {
  #watchers = new Set(); #running = null;
  /** What is known: { state: "" | "checking" | "current" | "available" | "failed", version, date, notes, text, until }. */
  now = { state: "" };

  constructor({ version, program }) { Object.assign(this, { version, on: program.updates, found: program.found }); }

  /** Calls `f` now and after every change. The answer ends that. */
  watch(f) { this.#watchers.add(f); f(); return () => this.#watchers.delete(f); }
  #set(now) {
    this.now = now;
    if (now.state === "available") this.found = now;
    if (now.state === "current") this.found = null;
    for (const f of this.#watchers) f();
  }

  /** Asks GitHub. By itself (`hand` false) only once a day, only when it is allowed, and without a word when it fails. */
  async look(hand = true) {
    if (hand) this.#set({ state: "checking" });
    this.#running ??= ask("update-check", { hand }).catch((e) => ({ state: "failed", text: e.message })).finally(() => { this.#running = null; });
    const r = await this.#running;
    // it had joined a look of the start that was not due
    if (hand && r.state === "skipped") return this.look();
    if (hand || r.state === "current" || r.state === "available") this.#set(r);
    return r;
  }

  /** How things stand, in a sentence. */
  get words() {
    const { state, version, text, until } = this.now;
    if (state === "checking") return "Asking GitHub…";
    if (state === "current") return "You have the newest version.";
    if (state === "available") return `Version ${version} is available.`;
    if (state === "failed") return `${text}${until ? ` Try again after ${clock(until)}.` : ""}`;
    return this.found ? `Version ${this.found.version} is available.` : "";
  }

  allow(on) { this.on = on; for (const f of this.#watchers) f(); return ask("updates-switch", { on }).catch((e) => { this.on = !on; for (const f of this.#watchers) f(); this.#set({ state: "failed", text: e.message }); }); }

  /** The switch for the look at the start. */
  choice() {
    const s = new Switch("Check for updates when StatRacers starts", (on) => this.allow(on), "At most once a day. GitHub then sees the internet address of this PC, as with every web page.");
    this.#while(s.root, () => s.set(this.on));
    return s.root;
  }

  /** The line under Credits: how things stand, and a button that asks. */
  line() {
    const said = el("span.said", { role: "status" }), look = button("Check for updates", { onclick: () => this.look() }), show = button("Show", { onclick: () => this.open(this.now.state !== "available") });
    this.#while(said, () => { write(said, this.words); said.classList.toggle("bad", this.now.state === "failed"); look.disabled = this.now.state === "checking"; show.hidden = !this.found; });
    return el("div", {}, el("p", {}, el("b", {}, `StatRacers ${this.version} `), said), show, look);
  }

  /** Keeps an element up to date until its window is closed. */
  #while(e, f) { let was = false; const stop = this.watch(() => { if (was && !e.isConnected) return stop(); was ||= e.isConnected; f(); }); }

  /** The window about new versions. With `look` it asks GitHub first. */
  open(look = true) {
    if (document.querySelector("dialog.update")) return;
    const title = el("h2", { id: "update-title" }), text = el("p", { role: "status" }), about = el("div.update-about"), page = button(RELEASES, { icon: "link", title: "Opens in your browser", onclick: () => ask("release-page").catch(() => {}) }), again = button("Check again", { onclick: () => this.look() }), close = button("Close", { onclick: () => box.close() });
    const box = el("dialog.question.wide.update", { "aria-labelledby": "update-title", onclose: () => { stop(); box.remove(); } }, title, text, about, el("div.buttons", {}, page, again, close), this.choice());
    const draw = () => {
      const { state, date, notes } = this.now, there = state === "available", known = there || (state === "failed" && this.found);
      write(title, there ? `StatRacers ${this.now.version} is available` : { checking: "Checking for updates", current: "StatRacers is up to date", failed: "Could not check for updates" }[state] ?? "Updates");
      write(text, there ? `${date ? `Released on ${day(date)}. ` : ""}You have ${this.version}.` : state === "current" ? `You have ${this.version}, and there is nothing newer.` : `${this.words}${known ? ` Version ${this.found.version} was found earlier.` : ""}`);
      about.hidden = !there;
      about.replaceChildren(...(there ? [
        notes ? el("div.notes", { tabIndex: 0, role: "region", "aria-label": `What is new in ${this.now.version}` }, notes) : el("p", {}, "There are no notes for this version."),
        el("h3", {}, "How to update"),
        el("ol", {}, el("li", {}, "On the release page, download ", el("b", {}, "StatRacers-Updater.exe"), "."), el("li", {}, "Close StatRacers, then start the updater. If it asks, choose your StatRacers.exe.")),
        el("p.help", {}, "Your cards and settings stay as they are. If something goes wrong, nothing is changed. Your present version is kept beside the new one as StatRacers.old.exe. Windows may warn you, because StatRacers is not signed."),
      ] : []));
      page.hidden = !there && state !== "failed";
      page.classList.toggle("primary", there);
      again.hidden = there || !state; again.disabled = state === "checking";
    };
    const stop = this.watch(draw);
    document.body.append(box);
    box.showModal();
    close.focus({ focusVisible: false });
    if (look) this.look();
  }

  /** At the start, once the window can be used. A new version is told once, in the message line, when nothing else is there to read. */
  async start(say, busy) {
    const r = await this.look(false);
    if (r.state !== "available" || r.told) return;
    while (busy()) await new Promise((later) => setTimeout(later, 500));
    say({ text: `StatRacers ${r.version} is available.`, action: { label: "Show", run: () => this.open(false) } });
    ask("update-told", { version: r.version }).catch(() => {});
  }
}
