// Small helpers for building the page.

/** el("button.primary", { onclick }, "Save"): tag and classes, properties, contents. */
export function el(what, props = {}, ...contents) {
  const [tag, ...classes] = what.split("."), e = document.createElement(tag || "div");
  if (classes.length) e.className = classes.join(" ");
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null) continue;
    if (k.startsWith("on")) v && e.addEventListener(k.slice(2), v);
    else if (k === "style") for (const [n, s] of Object.entries(v)) e.style.setProperty(n, s);
    else if (k in e && !k.startsWith("aria") && k !== "list") e[k] = v;
    else if (v !== false || k.startsWith("aria")) e.setAttribute(k, v);
  }
  e.append(...contents.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return e;
}

// Line icons on a 20 x 20 grid, drawn for StatRacers.
const ICONS = {
  undo: "M7.5 4 3.5 8l4 4M4 8h7.5a4.5 4.5 0 0 1 0 9H8",
  redo: "m12.5 4 4 4-4 4M16 8H8.5a4.5 4.5 0 0 0 0 9H12",
  new: "M11 2.5H5.5a1 1 0 0 0-1 1v13a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1V7zM11 2.5V7h4.5M10 9.5v5M7.5 12h5",
  open: "M2.5 15.5v-10a1 1 0 0 1 1-1h4l2 2h6a1 1 0 0 1 1 1v1.5M2.5 15.5l2.2-6a1 1 0 0 1 1-.7h11.3a.7.7 0 0 1 .7.9l-1.9 5.8z",
  save: "M3 4a1 1 0 0 1 1-1h9.5L17 6.5V16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1zM6 3v4h6.5V3M6 17v-5.5h8V17",
  export: "M10 3v9.5M6 9l4 4 4-4M3.5 14v2a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1v-2",
  down: "m5 7.5 5 5 5-5", up: "m5 12.5 5-5 5 5", back: "m12 4.5-5.5 5.5 5.5 5.5", next: "m8 4.5 5.5 5.5L8 15.5",
  close: "m5 5 10 10M15 5 5 15", search: "M9 3.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11M13 13l4 4",
  check: "m4 10.5 4 4 8-9", plus: "M10 4v12M4 10h12", minus: "M4 10h12",
  flip: "M3 8.5A7.2 7.2 0 0 1 16 6.5M16.5 3v4h-4M17 11.5A7.2 7.2 0 0 1 4 13.5M3.5 17v-4h4",
  picture: "M3 4.5a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1zM3.5 14l4-4 3 3 2.5-2.5 3.5 3.5M13 7.2v.1",
  remove: "M4 5.5h12M8 5.5V3.5h4v2M5.5 5.5l.7 11a1 1 0 0 0 1 .9h5.6a1 1 0 0 0 1-.9l.7-11M8.5 8.5v6M11.5 8.5v6",
  reset: "M4 4v4h4M4.3 8A6.5 6.5 0 1 1 3.5 11",
  link: "M8.5 11.5a3 3 0 0 0 4.3 0l2.7-2.7a3 3 0 0 0-4.3-4.3L10 5.7M11.5 8.5a3 3 0 0 0-4.3 0l-2.7 2.7a3 3 0 0 0 4.3 4.3l1.2-1.2",
  warning: "M10 3 2.5 16.5h15zM10 8v4M10 14.2v.1", info: "M10 2.5a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15M10 9v5M10 6.3v.1",
  options: "M3 6h7.2M14.8 6H17M3 14h2.2M9.8 14H17M12.5 3.7a2.3 2.3 0 1 0 0 4.6 2.3 2.3 0 0 0 0-4.6M7.5 11.7a2.3 2.3 0 1 0 0 4.6 2.3 2.3 0 0 0 0-4.6",
  pad: "M6.2 5.5h7.6a4.2 4.2 0 0 1 4.1 3.6l.6 4.2a2 2 0 0 1-3.5 1.6l-1.8-2.1H6.8L5 14.9a2 2 0 0 1-3.5-1.6l.6-4.2a4.2 4.2 0 0 1 4.1-3.6M6.8 7.6v3M5.3 9.1h3M13.6 7.9v.1M12.2 10.2v.1",
  pencil: "m3.5 16.5.8-3.6 9.3-9.2a1.6 1.6 0 0 1 2.3 0l.4.4a1.6 1.6 0 0 1 0 2.3l-9.2 9.3zM12 5.3l2.7 2.7",
  layers: "m10 3 7.5 4-7.5 4-7.5-4zM2.5 10.2l7.5 4 7.5-4M2.5 13.4l7.5 4 7.5-4",
  move: "M10 2.5v15M2.5 10h15M7.6 4.9 10 2.5l2.4 2.4M7.6 15.1l2.4 2.4 2.4-2.4M4.9 7.6 2.5 10l2.4 2.4M15.1 7.6l2.4 2.4-2.4 2.4",
  pin: "M10 17.5s-5.5-5-5.5-9a5.5 5.5 0 0 1 11 0c0 4-5.5 9-5.5 9M10 6.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
};

export function icon(name) {
  const NS = "http://www.w3.org/2000/svg", s = document.createElementNS(NS, "svg"), p = document.createElementNS(NS, "path");
  s.setAttribute("viewBox", "0 0 20 20"); s.setAttribute("aria-hidden", "true"); s.setAttribute("class", "icon");
  p.setAttribute("d", ICONS[name]);
  s.append(p);
  return s;
}

/** Says something to a screen reader without showing it. */
export function announce(text) {
  let e = document.getElementById("heard");
  if (!e) document.body.append(e = el("div", { id: "heard", role: "status" }));
  write(e, text);
}

export const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Plays an animation to its end; at once when Windows' animations are switched off. */
export const play = (e, frames, ms, easing = "ease-in-out") => e.animate(frames, { duration: calm() ? 1 : ms, easing, fill: "both" }).finished.then((a) => a, () => null);

export function shake(e) {
  e.classList.add("refused");
  clearTimeout(e.refused);
  e.refused = setTimeout(() => e.classList.remove("refused"), 1500);
  if (!calm()) e.animate([0, 7, -6, 5, -4, 2, 0].map((x) => ({ translate: `${x}px 0` })), 400);
}

/** Fills an element only when its text really changed. */
export const write = (e, text) => { if (e.textContent !== text) e.textContent = text; };

/** The text with every place that matches the search marked, ignoring capitals and accents. */
export function marked(text, search, plain) {
  const find = plain(search.trim());
  if (!find) return [text];
  // position in the simplified text -> position in the real one
  const from = [], low = [...text].map((c, i) => { const p = plain(c); for (let n = 0; n < p.length; n++) from.push(i); return p; }).join(""), letters = [...text], out = [];
  let last = 0;
  for (let i = low.indexOf(find); i >= 0; i = low.indexOf(find, i + find.length)) {
    const a = from[i], b = from[i + find.length - 1] + 1;
    out.push(letters.slice(last, a).join(""), el("mark", {}, letters.slice(a, b).join("")));
    last = b;
  }
  out.push(letters.slice(last).join(""));
  return out;
}
