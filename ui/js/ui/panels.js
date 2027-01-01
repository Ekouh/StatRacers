// The column of sections that open and close.
import { el, icon } from "./dom.js";

let serial = 0;

export class Section {
  constructor(title, { open = false, value, body }) {
    const id = `section-${++serial}`;
    Object.assign(this, { title, open, wished: open, since: serial, value });
    this.head = el("button.head", { type: "button", "aria-controls": id, onclick: () => this.panel.toggle(this) }, el("i.stripe"), el("h2", {}, title), el("span.value", {}, value), icon("down"));
    this.inner = el("div.inner", {}, body);
    this.body = el("div.body", { id }, el("div.clip", {}, this.inner));
    this.root = el("section.section", { "aria-label": title }, this.head, this.body);
  }
}

/**
 * Sections stay open while they all fit. When opening one makes the column too tall, the one opened longest ago closes;
 * the one opened last never does, the column scrolls instead.
 * Sections closed that way come back when there is room again; sections the person closed stay closed.
 */
export class Panel {
  /** `foot` stands below the sections and is always in reach. */
  constructor(name, sections, foot = null) {
    Object.assign(this, { sections, foot });
    // at the start the first section counts as the one opened last
    for (const s of [...sections].reverse()) { s.panel = this; s.since = ++serial; }
    this.root = el("div.panel", { role: "group", "aria-label": name }, sections.map((s) => s.root), foot);
    this.apply();
    const watch = new ResizeObserver(() => this.fit());
    watch.observe(this.root);
    for (const s of sections) watch.observe(s.inner);
  }

  apply() {
    for (const s of this.sections) {
      s.root.classList.toggle("open", s.open);
      s.head.setAttribute("aria-expanded", s.open);
      s.body.inert = !s.open;
    }
  }

  #height() {
    const gap = parseFloat(getComputedStyle(this.root).rowGap) || 0;
    return this.sections.reduce((h, s) => h + s.head.offsetHeight + 2 + (s.open ? s.inner.offsetHeight : 0), gap * (this.sections.length - 1) + (this.foot ? this.foot.offsetHeight + gap : 0));
  }

  fit() {
    const room = this.root.clientHeight;
    if (!room) return;
    const [newest, ...rest] = this.sections.filter((s) => s.wished).sort((a, b) => b.since - a.since), old = rest.reverse();
    if (newest) newest.open = true;
    // decided afresh every time, or an older section would keep the place of a newer one that has become smaller
    for (const s of old) s.open = true;
    for (const s of old) { if (this.#height() <= room) break; s.open = false; }
    for (const s of old.reverse()) if (s.wished && !s.open) { s.open = true; if (this.#height() > room) s.open = false; }
    this.apply();
  }

  toggle(s) { if (s.open) { s.open = s.wished = false; this.fit(); } else this.show(s); }

  /** The section is being used: from now on it is the last to close. */
  touch(s) { s.since = ++serial; }

  /** Opens a section and brings it into view. */
  show(s) {
    s.since = ++serial;
    if (!s.open) { s.open = s.wished = true; this.fit(); }
    if (this.#height() > this.root.clientHeight) setTimeout(() => s.root.scrollIntoView({ block: "nearest", behavior: "smooth" }), 190);
  }
}
