// New, Open, Save, Export and closing: everything that touches files, and the questions that protect unsaved work.
import { bothSides, flat, plan, png, solid } from "../card/export.js";
import { ask } from "../core/bridge.js";
import { question } from "./messages.js";
import { typed } from "./typing.js";

const fileName = (path) => path.split(/[\\/]/).pop();
/** A card from before 2.2.5 has other statistics. What still means the same came along, and games that were in charge set theirs; the rest starts empty. */
function carried(r) {
  if (r.carried == null) return "";
  const list = r.carried.map(([name, v]) => `${name} (${v})`).join(", ").replace(/, ([^,]*)$/, " and $1"), n = r.byGames;
  const came = [list && `${list} came along`, n && `your games set ${n}${list ? " more" : " of 9"}`, r.carried.length + n < 9 && "the others start empty"].filter(Boolean).join(", ");
  return ` It has the statistics from before 2.2.5. ${list || n ? came[0].toUpperCase() + came.slice(1) : "The nine new ones start empty"}. The old numbers stay in the file.`;
}
const folder = (path) => path.split(/[\\/]/).at(-2) ?? "";

export class Files {
  #asking = false; #reading = false; #exporting = false;

  /** `page` is the one that is open over the Driver panel: { mayLeave, close }. */
  constructor(store, art, stage, say, graphics, page) { Object.assign(this, { store, art, stage, say, graphics, page }); }

  /** Saves to the open file; asks where when there is none, or when `as` is set. Resolves to the answer when it is on disk, otherwise to false. */
  async save(as = false) {
    const { store } = this;
    if (!(await typed())) return false;
    this.stage.overlay.close(); store.settle();
    await store.counting;
    const slow = !as && store.file ? setTimeout(() => this.say({ text: `Saving ${fileName(store.file)}…` }), 700) : 0;
    const send = (how) => ask("save", { ...store.shown, ...how });
    let r = await send({ ask: as }).finally(() => clearTimeout(slow));
    if (r.changed) {
      const answer = await question({ title: `${fileName(r.changed)} was changed by another program`, text: ["The file is no longer as it was when you opened or saved it here. Replacing it loses those other changes."], buttons: [{ label: "Save as…", value: { ask: true } }, { label: "Replace it", value: { replace: true } }, { label: "Cancel", value: null }] });
      if (!answer) return false;
      r = await send(answer);
    }
    if (r.cancelled) return false;
    // another card came on screen meanwhile; it has a file of its own
    if (!r.gone) store.saved(r);
    if (r.notes?.length) await question({ title: "Saved. Please note:", list: r.notes, buttons: [{ label: "OK", value: true }] });
    return r;
  }

  async saveNow(as) {
    this.say(null);
    try { const r = await this.save(as); if (r) this.say({ text: `Saved ${fileName(r.file)}.${r.together ? ` The games are in ${r.together} beside it. Keep both files together.` : ""}`, good: true }); }
    catch (e) { this.store.flush(); this.say({ text: `${e.message} Your changes are still here.`, bad: true, action: { label: "Save as…", run: () => this.saveNow(true) } }); }
  }

  /** Before unsaved work would be lost: true when it is safe to go on. */
  async #mayLeave(texts) {
    this.stage.overlay.close();
    const may = this.page.mayLeave();
    // the page has a question of its own first
    if (may !== true) ask("window", { action: "asking" });
    if (!(await may) || !(await typed())) return false;
    // who types into a window, such as the bug report, goes on there after Cancel
    const at = document.activeElement?.closest("dialog[open]") ? document.activeElement : null;
    document.activeElement?.blur?.();
    await this.store.flush();
    if (!this.store.dirty) return true;
    // a place that has failed once is not tried again: the next attempt asks for another
    let note, elsewhere = false;
    ask("window", { action: "asking" });
    for (;;) {
      const answer = await question({ ...texts, note, buttons: [{ label: texts.save, value: "save" }, { label: texts.lose, value: "lose" }, { label: "Cancel", value: "cancel" }] });
      if (answer === "cancel") at?.focus();
      if (answer !== "save") return answer === "lose";
      try { if (await this.save(elsewhere)) return true; note = "Your profile has not been saved yet."; }
      catch (e) { elsewhere = true; note = `${e.message} StatRacers is still open. Try again to choose another place.`; }
    }
  }

  /** Puts another card on screen. The page that is open belongs to the driver from before, so it goes first. */
  async #replace(shown) { this.page.close(); await typed(); this.store.replace(shown); }

  /** One question at a time. */
  async #once(work) {
    if (this.#asking) return;
    this.#asking = true;
    this.say(null);
    try { await work(); } catch (e) { this.say({ text: e.message, bad: true }); } finally { this.#asking = false; }
  }

  newCard = () => this.#once(async () => {
    if (!(await this.#mayLeave({ title: "Save this driver before starting a new one?", text: ["Your latest changes are not saved. A new card clears the driver's details and keeps your chosen look."], save: "Save and start new", lose: "Start new without saving" }))) return;
    await this.#replace(await ask("new"));
    this.say({ text: "New card. Your chosen look is kept.", brief: true });
  });

  open = (path = null) => this.#once(async () => {
    if (!(await this.#mayLeave({ title: "Save this driver before opening another?", text: ["Your latest changes are not saved. Opening another profile replaces this driver."], save: "Save and open", lose: "Open without saving" }))) return;
    path ??= (await ask("pick-profile")).path;
    const r = path && (await this.#read(path));
    if (!r) return;
    this.say({ text: `Opened ${fileName(r.file)}.${carried(r)}`, good: true });
    await this.explain(r.notes);
  });

  /** Opens the file the program was started with. Resolves as soon as it is on the card. */
  openFirst = (path) => this.#once(async () => { const r = await this.#read(path); if (!r) return; if (carried(r)) this.say({ text: carried(r).trim(), good: true }); this.explain(r.notes); });

  /** Puts a profile on the card, or returns nothing when the person stops it because it takes too long. */
  async #read(path) {
    let r = await this.#ask(path);
    if (r?.unknown) {
      // looking for the picture would tell that computer who is asking, so it is the person's choice
      const several = r.unknown.length > 1, where = r.unknown.map((c) => `“${c}”`).join(" and ");
      const visit = await question({
        title: several ? "Load pictures from other computers?" : "Load a picture from another computer?",
        text: [several ? `This profile uses pictures on ${where}. Load them only if you know both computers.` : `This profile uses a picture on ${where}. Load it only if you know that computer.`],
        buttons: [{ label: several ? "Leave them out" : "Leave it out", value: [] }, { label: several ? "Load pictures" : "Load picture", value: r.unknown }], escape: [],
      });
      r = await this.#ask(path, visit);
    }
    if (!r || r.cancelled) return null;
    await this.#replace(r);
    return r;
  }

  async #ask(path, visit) {
    this.#reading = true;
    const opened = ask("open", { path, visit }), stopped = new Promise((stop) => {
      const slow = setTimeout(async () => {
        const no = await question({ title: `Opening ${fileName(path)}…`, text: ["This takes longer than usual. The file or one of its pictures may be on a drive or computer that does not answer."], buttons: [{ label: "Cancel", value: true }], until: opened });
        if (no && (await ask("stop-opening")).stopped) stop(null);
      }, 700);
      opened.catch(() => {}).finally(() => clearTimeout(slow));
    });
    try { return await Promise.race([opened, stopped]); } finally { this.#reading = false; }
  }

  /** What could not be used from an opened profile. */
  async explain(notes) {
    if (notes?.length) await question({ title: "Opened, but not everything could be used", list: notes, buttons: [{ label: "OK", value: true }] });
  }

  close = () => {
    // the question about unsaved work was answered before the reading began
    if (this.#reading) return ask("window", { action: "close" });
    // while a question is open, the person can see why the window stays. Otherwise the program asks itself if this takes too long
    if (document.querySelector("dialog[open]")) ask("window", { action: "asking" });
    return this.#once(async () => {
      const go = await this.#mayLeave({ title: "Are you sure you want to close StatRacers without saving your driver profile?", text: ["Saving your driver profile allows you to carry your information forward and update it with future versions of StatRacers."], save: "Save Profile & Exit", lose: "Exit Without Saving", small: "Exit Without Saving loses any changes made since your last save." });
      if (go) { await this.store.flush(); await ask("window", { action: "close" }); }
    });
  };

  /** An export or an opened file is on its way. */
  get working() { return this.#exporting || this.#reading || this.#asking; }

  /** For an update: `go` starts the new version, which opens the same driver again. */
  restart = (go) => this.#once(async () => {
    if (!(await this.#mayLeave({ title: "Save this driver before StatRacers restarts?", text: ["Your latest changes are not saved. Without saving, the restart loses them."], save: "Save and restart", lose: "Restart without saving" }))) return;
    await this.store.flush();
    await go();
  });

  /** Exports what is on the stage as a PNG, or both sides of the Trading Card as one PDF. The PDF is always made of the flat card, also while it is shown in 3D. */
  async export(both, busy) {
    if (this.#exporting) return;
    const { store, art, stage } = this, again = () => this.export(both, busy);
    try {
      if (!(await typed())) return;
      stage.overlay.close(); store.settle();
      await store.counting;
      const pose = stage.pose, driver = store.profile.name.trim() || "Driver";
      if (both) await store.printing;
      const r = await ask("export", { name: `${driver} - ${both ? "Trading Card" : plan(pose).name}`, sides: both ? 2 : 1 });
      if (r.cancelled) return;
      this.#exporting = true;
      busy(true);
      const { profile } = store;
      await art.settled(profile);
      await new Promise((next) => setTimeout(next, 30));
      const games = store.onCard(pose.trading), sheets = both ? bothSides(store, art, undefined, r.print.bleed) : [pose.threeD ? solid(profile, art, pose.yaw, pose.pitch, games) : flat(profile, art, { ...pose, games })];
      for (const [i, sheet] of sheets.entries()) {
        const file = await png(sheet);
        if (this.graphics.broken) throw new Error("The graphics card had a fault, so the picture was not exported. Please export it again.");
        await ask(`export/${i}`, file);
      }
      const [first] = r.files;
      this.say({ text: `Saved ${fileName(first)} in ${folder(first)}.`, good: true, action: { label: "Show in folder", run: () => ask("reveal", { path: first }) } });
    } catch (e) {
      this.say({ text: e.message, bad: true, action: { label: "Try again", run: again } });
    } finally { this.#exporting = false; busy(false); }
  }
}
