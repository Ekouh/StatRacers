// New versions: the look at every start, the sign beside the version, the window that tells about one, and the update itself.
// `src/update.rs` loads, checks and installs; here stands only how far it is. There is one update at a time, whoever asks for it.
import { ask } from "../core/bridge.js";
import { day } from "../core/games.js";
import { button, Switch } from "./controls.js";
import { el, write } from "./dom.js";

const clock = (seconds) => new Date(seconds * 1000).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
const pause = (ms) => new Promise((later) => setTimeout(later, ms));
const mega = (bytes) => (bytes / 1e6).toFixed(1);
const RELEASES = "Open the release page";
/** A PC that has just been switched on may not be online yet: when to look again, in milliseconds. */
const LATER = [10_000, 60_000, 600_000];
const RUNNING = ["downloading", "checking", "installing", "restarting"];

export class Updates {
  #watchers = new Set(); #running = null;
  /** The update itself, as Rust tells it: { stage, done, total, version, text }. */
  job = { stage: "idle" };
  /** What is known: { state: "" | "checking" | "current" | "available" | "failed", version, date, notes, quick, text, until }. Without `quick` there is no file that could be checked. */
  now = { state: "" };

  /** `say` shows a message, `leave` asks about unsaved work and then runs what it is given, `reading` is true while something else is open, `working` while it would be wrong to restart. */
  constructor({ version, program }, { say, leave, reading, working }) { Object.assign(this, { version, on: program.updates, found: program.found, say, leave, reading, working }); }

  /** Calls `f` now and after every change. The answer ends that. */
  watch(f) { this.#watchers.add(f); f(); return () => this.#watchers.delete(f); }
  #set(now) {
    this.now = now;
    if (now.state === "available") this.found = now;
    if (now.state === "current") this.found = null;
    this.#tell();
  }
  #tell() { for (const f of this.#watchers) f(); }

  /** Asks GitHub. By itself (`hand` false) only when it is allowed, and without a word when it fails. */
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

  // ---- the update

  get running() { return RUNNING.includes(this.job.stage); }
  #step(job) { this.job = job; this.#tell(); }

  /** Loads and installs the new version and starts it. Everything that says Update Ready or Quick Update ends here. */
  async quick() {
    if (this.running) return;
    if (this.job.stage === "installed") return this.restart();
    if (this.now.quick === false) return this.open(false);
    this.#step({ stage: "downloading", done: 0, total: 0, version: this.found?.version ?? "" });
    await this.#follow(() => ask("update-start"));
  }

  /** After the page had to start again in the middle of an update. */
  async resume() { const j = await ask("update-state").catch(() => null); if (j && j.stage !== "idle") await this.#follow(() => j); }

  async #follow(first) {
    try {
      let j = await first();
      while (this.#step(j), this.running) { await pause(200); j = await ask("update-state"); }
    } catch (e) { this.#step({ ...this.job, stage: "failed", text: e.message }); }
    if (this.job.stage === "installed") await this.restart(true);
    else this.#failed();
  }

  #failed() { if (this.job.stage === "failed" && !document.querySelector("dialog.update")) this.say({ text: this.job.text, bad: true, action: { label: "Show", run: () => this.open(false) } }); }

  /** Starts the new version in place of this one. By itself only when nobody is in the middle of something, and never without the question about unsaved work. */
  async restart(itself = false) {
    const { version } = this.job;
    if (!(itself && this.working())) {
      await this.leave(async () => {
        this.#step({ ...this.job, stage: "restarting" });
        this.open(false);
        // after this the window closes, unless the new version did not come up
        try { await ask("update-restart"); } catch (e) { this.#step({ ...this.job, stage: "failed", text: e.message }); this.#failed(); }
      });
    }
    if (this.job.stage === "installed") this.say({ text: `StatRacers ${version} is installed. It starts after a restart.`, good: true, action: { label: "Restart now", run: () => this.restart() } });
  }

  /** What the sign beside the version says, or nothing while there is no newer one. */
  get sign() {
    const { stage, done, total, version } = this.job, v = version || this.found?.version;
    if (stage === "downloading") return `Downloading ${v}${total ? ` - ${Math.floor(done / total * 100)}%` : "…"}`;
    if (stage === "checking" || stage === "installing") return `Installing ${v}…`;
    if (stage === "installed") return "Restart to finish the update";
    if (stage === "restarting") return "Restarting…";
    return this.found ? `Version ${this.found.version} - Update Ready` : "";
  }

  // ---- what stands in the windows

  allow(on) { this.on = on; this.#tell(); return ask("updates-switch", { on }).catch((e) => { this.on = !on; this.#tell(); this.#set({ state: "failed", text: e.message }); }); }

  /** The switch for the look at the start. */
  choice() {
    const s = new Switch("Check for updates when StatRacers starts", (on) => this.allow(on), "GitHub then sees the internet address of this PC, as with every web page.");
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
    const title = el("h2", { id: "update-title" }), text = el("p", { role: "status" }), about = el("div.update-about"), bar = el("div.bar-of", { role: "progressbar", "aria-label": "Download" }, el("i"));
    const go = button("Quick Update", { kind: "primary", onclick: () => this.quick() }), page = button(RELEASES, { icon: "link", title: "Opens in your browser", onclick: () => ask("release-page").catch(() => {}) }), again = button("Check again", { onclick: () => this.look() }), close = button("Close", { onclick: () => box.close() });
    const box = el("dialog.question.wide.update", { "aria-labelledby": "update-title", oncancel: (e) => { if (this.job.stage === "restarting") e.preventDefault(); }, onclose: () => { stop(); box.remove(); } }, title, text, bar, about, el("div.buttons", {}, go, page, again, close), this.choice());
    let shown;
    const draw = () => {
      const { job, running, found } = this, { state, date, notes, quick } = this.now, there = state === "available", known = there || (state === "failed" && found), version = job.version || found?.version;
      const step = { downloading: `Updating to StatRacers ${version}`, checking: `Updating to StatRacers ${version}`, installing: `Updating to StatRacers ${version}`, installed: `StatRacers ${version} is installed`, restarting: `Starting StatRacers ${version}`, failed: "The update did not work" }[job.stage];
      write(title, step ?? (there || (!state && found) ? `StatRacers ${found.version} is available` : { checking: "Checking for updates", current: "StatRacers is up to date", failed: "Could not check for updates" }[state] ?? "Updates"));
      write(text, {
        downloading: job.total ? `Downloading: ${mega(job.done)} of ${mega(job.total)} MB. You can go on with your card meanwhile.` : "Asking GitHub…", checking: "Checking that the download is complete and genuine…", installing: "Putting the new version in place…",
        installed: "It starts after a restart. Your card is asked about first if it is not saved.", restarting: "This window closes as soon as the new one is there.", failed: job.text,
      }[job.stage] ?? (there ? `${date ? `Released on ${day(date)}. ` : ""}You have ${this.version}.` : state === "current" ? `You have ${this.version}, and there is nothing newer.` : !state && found ? `You have ${this.version}.` : `${this.words}${known ? ` Version ${found.version} was found earlier.` : ""}`));
      text.classList.toggle("bad", job.stage === "failed");
      bar.hidden = !running; bar.style.setProperty("--done", job.stage === "downloading" ? job.done / (job.total || 1) : 1); bar.ariaValueNow = job.total ? Math.floor(job.done / job.total * 100) : null;
      // the notes keep their place while the download goes on
      const facts = there ? `${this.now.version} ${quick}` : "";
      about.hidden = !there || job.stage === "restarting";
      if (shown !== facts) about.replaceChildren(...(there ? [
        notes ? el("div.notes", { tabIndex: 0, role: "region", "aria-label": `What is new in ${this.now.version}` }, notes) : el("p", {}, "There are no notes for this version."),
        ...(quick ? [] : [el("h3", {}, "How to update"), el("ol", {}, el("li", {}, "On the release page, download ", el("b", {}, "StatRacers.exe"), "."), el("li", {}, "Close StatRacers, then put the new file in place of the old one."))]),
        el("p.help", {}, quick ? "Quick Update downloads the new version from GitHub, checks it and restarts StatRacers. Your cards and settings stay as they are, and your present version is kept beside the new one as StatRacers.old.exe." : "GitHub names no file that StatRacers could check and install by itself. Your cards and settings stay as they are."),
      ] : []));
      shown = facts;
      write(go.lastChild, job.stage === "installed" ? "Restart now" : job.stage === "failed" ? "Try again" : "Quick Update");
      go.hidden = running || !(found || job.stage === "installed") || (there && !quick) || state === "checking";
      page.hidden = running || job.stage === "installed" || (!there && state !== "failed" && job.stage !== "failed" && !found);
      page.classList.toggle("primary", there && !quick);
      again.hidden = there || !state || running || !!step; again.disabled = state === "checking";
      close.hidden = job.stage === "restarting";
    };
    const stop = this.watch(draw);
    document.body.append(box);
    box.showModal();
    close.focus({ focusVisible: false });
    if (look) this.look();
  }

  /**
   * At every start, once the window can be used. The first time a version is found, its window opens, unless someone is typing already;
   * after that a line says so at each start. The sign beside the version is there all the time.
   */
  async start(busy) {
    let r = await this.look(false);
    for (const wait of LATER) {
      if (r.state !== "failed") break;
      await pause(r.until ? Math.max(0, r.until * 1000 - Date.now()) + 5000 : wait);
      // the person has asked meanwhile
      if (this.now.state) return;
      r = await this.look(false);
    }
    if (r.state !== "available") return;
    const open = !r.told && !this.reading() && !document.activeElement?.matches("input, textarea");
    // a line must not push away another one that nobody has read yet
    while (!open && busy()) await pause(500);
    if (this.running || this.job.stage === "installed") return;
    if (open) this.open(false);
    else this.say({ text: `StatRacers ${r.version} is available.`, action: r.quick ? { label: "Quick Update", run: () => this.quick() } : { label: "Show", run: () => this.open(false) } });
    ask("update-told", { version: r.version }).catch(() => {});
  }
}
