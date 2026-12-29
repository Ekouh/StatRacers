// The card being edited, its history, and keeping the program up to date.

const LONGEST = 100, PAUSE = 120;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export class Store {
  #watchers = new Set(); #past = []; #future = []; #open = null; #timer = 0; #sending = Promise.resolve();

  /** `send({ profile, view })` tells the program what is on screen; it answers { dirty }. */
  constructor(shown, send) {
    this.send = send;
    this.#take(shown);
  }

  /** `notes` are the problems that were found when the profile was opened. */
  #take({ profile, view, file, dirty, notes = [] }) { Object.assign(this, { profile, view, file, dirty, notes }); }
  #tell(why) { for (const f of this.#watchers) f(this, why); }

  /** Calls `f(store, why)` after every change; why is "edit", "view", "saved" or "replaced". */
  watch(f) { this.#watchers.add(f); f(this, "replaced"); return () => this.#watchers.delete(f); }

  /** Changes the profile. Changes with the same `key` in a row, such as one drag, are one step to undo. */
  change(label, edit, key = null) {
    const before = structuredClone(this.profile);
    edit(this.profile);
    if (same(before, this.profile)) return;
    if (!key || this.#open !== key) {
      this.settle();
      this.#past.push({ label, profile: before });
      if (this.#past.length > LONGEST) this.#past.shift();
    }
    this.#open = key;
    this.#future = [];
    this.#changed("edit");
  }

  /** Ends the current step. One that changed nothing in the end is dropped. */
  settle() {
    if (this.#open === null) return;
    this.#open = null;
    if (same(this.#past.at(-1)?.profile, this.profile)) { this.#past.pop(); this.#tell("view"); }
  }

  #step(from, to) {
    this.settle();
    const step = from.pop();
    if (!step) return null;
    to.push({ label: step.label, profile: this.profile });
    this.profile = step.profile;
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
    this.#tell(why);
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.flush(), PAUSE);
  }

  /** Sends what is on screen now; resolves when the program has it. */
  flush() {
    clearTimeout(this.#timer);
    this.#sending = this.#sending.then(async () => {
      const { dirty } = await this.send({ profile: this.profile, view: this.view });
      if (dirty !== this.dirty) { this.dirty = dirty; this.#tell("saved"); }
    }).catch((e) => {
      console.error(e);
      // the program may not know the latest change: treating it as unsaved is the safe side
      if (!this.dirty) { this.dirty = true; this.#tell("saved"); }
    });
    return this.#sending;
  }

  /** Another card: a new one or an opened profile. */
  replace(shown) { this.#past = []; this.#future = []; this.#open = null; this.#take(shown); this.#tell("replaced"); }

  /** The card is now in `file`. What was typed while the file window was open stays. */
  saved({ file, dirty }) { Object.assign(this, { file, dirty }); this.#tell("saved"); this.flush(); }
}
