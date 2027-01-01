// The tutorial: seven short steps, shown at the very first start and once after every update, and whenever someone asks for it
// under Help. It only explains; nothing on the screen behind it changes.
import { flat } from "../card/export.js";
import { button } from "./controls.js";
import { calm, el, icon } from "./dom.js";
import { logo, ORDER } from "./games/logos.js";
import { symbol } from "./page.js";

/** What the first step says after an update. Belongs to the version in Cargo.toml; tests/system.rs notices when it was forgotten. */
const NEWS = { version: "2.4.0", lines: [
  "Updates with one click: when a green light and Update Ready stand at the bottom left, click there. StatRacers does the rest.",
  "StatRacers now looks for a new version at every start and tells you about it.",
  "Your accounts are at the top left now: the logos of Steam, Garage 61 and Xbox under the StatRacers name.",
  "Each account belongs to one driver, so nothing lands on the wrong card.",
  "Import all racing games: everything an account has in one go, and later only what is new.",
  "A new game comes with its values. One without any does not stay on the list.",
] };

const bold = (t) => el("b", {}, t);

export class Guide {
  /** `kind` is "welcome" or, after an update, "news". `closed` runs when the person is done with it, whichever way. */
  constructor(store, art, version, kind, closed) {
    Object.assign(this, { store, art, version, at: 0 });
    this.steps = [kind === "news" && NEWS.version === version ? this.#news() : this.#welcome(), this.#accounts(), this.#games(), this.#data(), this.#nine(), this.#traits(), this.#cards()];
    this.picture = el("div.guide-art", { "aria-hidden": "true" });
    this.title = el("h2", { id: "guide-title" }); this.text = el("div.guide-text");
    this.marks = this.steps.map(() => el("i"));
    this.count = el("span.unseen");
    this.skip = button("Skip", { kind: "quiet", title: "Close the tutorial (Esc). It stays under Help.", onclick: () => this.close() });
    this.back = button("Back", { onclick: () => this.go(this.at - 1) });
    this.next = button("Next", { kind: "primary", onclick: () => (this.at === this.steps.length - 1 ? this.close() : this.go(this.at + 1)) });
    this.box = el("dialog.question.guide", { "aria-labelledby": "guide-title", onkeydown: (e) => this.#key(e), onclose: () => { this.box.remove(); closed?.(); } },
      this.picture, el("div.guide-words", { "aria-live": "polite" }, this.count, this.title, this.text), el("div.guide-foot", {}, this.skip, el("div.guide-marks", { "aria-hidden": "true" }, this.marks), this.back, this.next));
    document.body.append(this.box);
    this.box.showModal();
    this.go(0);
  }

  close() { if (this.box.open) this.box.close(); }

  go(at) {
    if (at < 0 || at >= this.steps.length) return;
    const forward = at >= this.at, { title, text, art } = this.steps[at], last = at === this.steps.length - 1;
    this.at = at;
    this.picture.replaceChildren(art());
    this.count.textContent = `Step ${at + 1} of ${this.steps.length}: `;
    this.title.textContent = title;
    this.text.replaceChildren(...text);
    this.marks.forEach((m, i) => m.classList.toggle("on", i <= at));
    // the buttons keep their places from step to step
    this.back.disabled = !at;
    this.skip.style.visibility = last ? "hidden" : "";
    this.next.lastChild.textContent = last ? "Done" : "Next";
    this.next.focus({ focusVisible: at !== 0 && !!document.activeElement?.matches(":focus-visible") });
    if (!calm()) for (const e of [this.picture.firstChild, this.title, this.text]) e.animate({ opacity: [0, 1], translate: [`${forward ? 14 : -14}px 0`, "0 0"] }, { duration: 200, easing: "cubic-bezier(.2,0,0,1)" });
  }

  #key(e) {
    const step = { ArrowRight: 1, ArrowDown: 1, PageDown: 1, ArrowLeft: -1, ArrowUp: -1, PageUp: -1 }[e.key];
    if (step) { e.preventDefault(); this.go(this.at + step); }
    // the keyboard stays inside
    if (e.key === "Tab") {
      const all = [this.skip, this.back, this.next].filter((b) => !b.disabled && b.style.visibility !== "hidden"), i = all.indexOf(document.activeElement);
      e.preventDefault();
      all[(i + (e.shiftKey ? -1 : 1) + all.length) % all.length].focus();
    }
  }

  // ---- the steps

  #welcome() {
    return { title: "Welcome to StatRacers", art: () => this.#fan(), text: [
      el("p", {}, "Make a driver card, keep your results from any racing game, and share the card as a picture or in print. It works without an account."),
      el("p.help", {}, "At every start StatRacers asks GitHub whether there is a new version. You can switch that off under Help, Check for updates.")] };
  }
  #news() { return { title: `What is new in ${this.version}`, art: () => this.#fan(), text: [el("ul", {}, NEWS.lines.map((t) => el("li", {}, t)))] }; }

  #accounts() {
    const names = { steam: "Steam", garage61: "Garage 61", xbox: "Xbox" }, chip = (id) => el("span.guide-chip", {}, logo(id), names[id]);
    return { title: "Link your accounts", art: () => el("div.guide-link", {}, el("div", {}, ORDER.map(chip)), el("i.guide-wire"), this.#card(false)), text: [
      el("p", {}, "The logos under the StatRacers name, at the top left, are the accounts you can link. Click one to connect it, once for all your games. A ", bold("checkmark"), " means that it is used for the driver on screen."),
      el("p.help", {}, "This is optional. Nothing is asked from a service before you connect it, and you can sign out at any time.")] };
  }

  #games() {
    const line = (name, pic) => el("span.guide-row", {}, el(`i${pic === "plus" ? ".unsure" : ""}`, {}, icon(pic)), name);
    return { title: "Add your games", art: () => el("div.guide-list", {}, line("Forza Horizon 5", "check"), line("Gran Turismo 7", "check"), line("iRacing", "plus")), text: [
      el("p", {}, "In the ", bold("Games"), " section, choose ", bold("Add a game"), ". Look through the categories or search by name. With a linked account, ", bold("Import all racing games"), " finds them for you."),
      el("p.help", {}, "All your games together make one career: races, wins and distance are added up for you.")] };
  }

  #data() {
    const value = (name, pic) => el("span.guide-row", {}, el(`i${pic === "warning" ? ".unsure" : ""}`, {}, icon(pic)), name);
    return { title: "Bring in your results", art: () => el("div.guide-link", {}, el("div.guide-shot", {}, icon("picture"), el("i"), el("i"), el("i")), icon("next"), el("div.guide-list", {}, value("Races", "check"), value("Wins", "check"), value("Distance", "warning"))), text: [
      el("p", {}, "Open a game and import its values from ", bold("screenshots"), ", from files, or from a linked account. The page of the game says what works. You can always type them as well."),
      el("p.help", {}, "You check every value before it counts. Screenshots are read on this PC.")] };
  }

  #nine() {
    return { title: "The nine driver statistics", art: () => el("div.guide-nine", {}, this.store.catalog.stats.map((s) => el("span", {}, symbol(s.icon), s.name))), text: [
      el("p", {}, `Each one goes from 0 to ${this.store.catalog.maxLevel}. Your games set those they say something about. You set the others yourself, and you can take over any of them.`),
      el("p.help", {}, "A dash means that nothing is known yet. It never counts as 0.")] };
  }

  #traits() {
    const { traits, traitGroups, maxTraits } = this.store.catalog, some = traitGroups.map((g) => traits.find((t) => t.group === g && !t.name.includes("%"))).filter(Boolean).slice(0, maxTraits);
    return { title: "Give your driver character", art: () => el("div.guide-traits", {}, some.map((t) => el("span", {}, el("i", {}, symbol(t.icon)), t.name))), text: [
      el("p", {}, "Choose up to ", bold(`${maxTraits} traits`), ". They stand on the card with their symbols. Search for a word, or look through the groups."),
      el("p.help", {}, "Some belong to a track. They ask where it happened.")] };
  }

  #cards() {
    return { title: "Make the card yours", art: () => this.#fan(true), text: [
      el("p", {}, bold("Design"), " has the colors, the glow and the background. Drop a photo on the window for the portrait. ", bold("Export PNG"), " makes a picture, ", bold("Export both sides"), " a PDF for printing."),
      el("p.help", {}, "Save keeps your driver as a file, so that you can go on another day. This tutorial stays under Help.")] };
  }

  // ---- drawings, made of what the program shows anyway

  /** The person's own card, small. */
  #card(trading, back = false) {
    const { store, art } = this;
    try { const c = flat(store.profile, art, { trading, back, games: store.onCard(trading), scale: trading ? 0.5 : 0.31 }); c.className = "guide-card"; return c; } catch (e) { console.error(e); return el("i.guide-card"); }
  }
  #fan(kinds = false) {
    const cards = el("div.guide-fan", {}, this.#card(true, true), this.#card(false), this.#card(true));
    return kinds ? el("div.guide-link", {}, cards, icon("next"), el("div", {}, ["PNG", "PDF"].map((t) => el("span.guide-chip", {}, icon("export"), t)))) : el("div.guide-link", {}, el("div.guide-brand", {}, el("img", { src: "/assets/brand/StatRacers_transparent.ico", alt: "" }), el("b", {}, "STATRACERS")), cards);
  }
}
