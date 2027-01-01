// What all pages share. A page takes the place of the Driver panel while it is open, so nothing ever covers the card.
import { button } from "./controls.js";
import { calm, el, icon } from "./dom.js";

/** `up` goes back to the page this one was opened from; without it, Back leads to the Driver panel. `done` is the word on the button that closes it. */
export class Page {
  constructor(title, actions, up = null, done = "Done") {
    Object.assign(this, { actions, up });
    this.back = button(title, { kind: "back", icon: "back", name: `Back from ${title}`, title, onclick: () => this.escape() });
    this.head = el("header", {}, this.back, button(done, { onclick: () => this.leave(() => actions.closePage()) }));
    this.body = el("div.content");
    this.root = el("section.page", { "aria-label": title, onkeydown: (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); this.escape(); } } }, this.head, this.body);
  }
  escape() { this.leave(() => (this.up ? this.up() : this.actions.closePage())); }
  /** Runs `go` at once, or after the person has agreed to lose what is on this page. */
  leave(go) { const may = this.mayLeave(); if (may === true) go(); else may.then((yes) => { if (yes) go(); }); }
  mayLeave() { return true; }
  update() {}
  focus() { this.back.focus({ focusVisible: false }); }
  /** A search box. Down leads into the list, Enter takes the first match. */
  search(hint, changed, first) {
    const box = el("input", { type: "text", placeholder: hint, "aria-label": hint, spellcheck: false, autocomplete: "off", oninput: () => { clear.hidden = !box.value; changed(box.value); } });
    const clear = button("", { kind: "icon small", icon: "close", name: "Clear search", hidden: true, onclick: () => { box.value = ""; clear.hidden = true; changed(""); box.focus(); } });
    box.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); this.body.querySelector(".list button")?.focus(); }
      if (e.key === "Enter" && box.value.trim()) { e.preventDefault(); first(); }
    });
    this.box = box;
    return el("div.search", {}, icon("search"), box, clear);
  }
  /** Arrow keys walk through the list; Up from the first row goes back to the search box. */
  list() {
    return el("div.list", { onkeydown: (e) => {
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      const rows = [...e.currentTarget.querySelectorAll("button")], next = rows.indexOf(document.activeElement) + (e.key === "ArrowDown" ? 1 : -1);
      e.preventDefault();
      if (next < 0) this.box?.focus(); else rows[next]?.focus();
    } });
  }
  none(what, search) { return el("p.none", {}, `No ${what} match “${search.trim()}”.`, button("Clear search", { onclick: () => { this.box.value = ""; this.box.dispatchEvent(new Event("input")); this.box.focus(); } })); }
}

/** A trait or statistic symbol in the colour of the text around it. */
export const symbol = (file) => el("i.symbol", { style: { "--symbol": `url("/assets/icons/${file}")` } });

/** Slides a page in or out. */
export const slide = (e, on) => e.animate({ opacity: on ? [0, 1] : [1, 0], translate: on ? ["24px 0", "0 0"] : ["0 0", "24px 0"] }, { duration: calm() ? 1 : 180, easing: "cubic-bezier(.2,0,0,1)" }).finished.catch(() => {});
