// The rules of a card that do not depend on how it looks: names, limits, search.

/** Which kind of character a box accepts. */
const DIGITS = /[0-9]/, NOT_BAR = /[^|]/, ANY = /[\s\S]/;

/** Boxes that take typed text: the key in the profile, its limit and what may be typed. */
export function fields(limits) {
  const career = limits.career.map((max, i) => (i ? { max, allowed: NOT_BAR } : { max, allowed: DIGITS, digits: true }));
  return {
    number: { max: limits.number, allowed: DIGITS, digits: true }, age: { max: limits.age, allowed: DIGITS, digits: true },
    name: { max: limits.name, allowed: ANY }, team: { max: limits.team, allowed: ANY },
    biography: { max: limits.biography, allowed: ANY, lines: true }, quote: { max: limits.quote, allowed: ANY },
    career: (col) => career[col],
  };
}

/**
 * What becomes of a box when `insert` is typed or pasted over the marked part of `value`.
 * Forbidden characters refuse the whole insertion; too much text is cut. `refused` says why the box shakes.
 */
export function insertText(value, start, end, insert, { max, allowed, lines }) {
  let add = insert.replace(/\r\n?/g, "\n");
  if (!lines) add = add.replace(/\n+$/, "").replace(/\s*\n\s*/g, " ");
  if (![...add].every((c) => allowed.test(c))) return { value, at: end, refused: "kind" };
  const letters = [...add], room = Math.max(0, max - [...value.slice(0, start) + value.slice(end)].length);
  const kept = letters.slice(0, room).join("");
  return { value: value.slice(0, start) + kept + value.slice(end), at: start + kept.length, refused: letters.length > room ? "length" : null };
}

/** Why typing was refused, in words. */
export const whyRefused = (why, rule) => (why === "length" ? `${rule.max} characters at most.` : rule.digits ? "Numbers only." : "The | sign cannot be used here.");

/** The trait without its track: "Home Race Hero @ Suzuka" is "Home Race Hero". */
export const traitKey = (t) => t.split(" @ ")[0];
export const trackOf = (t) => t.split(" @ ").slice(1).join(" @ ");
const isPlace = (name) => name.includes("%Location");
export const needsTrack = (name) => isPlace(name) || name === "Home Race Hero" || name === "Wilts at Home";

/** The name people see. The Trading Card also shows the track of home traits, because it has no descriptions. */
export function cardTitle(t, withTrack) {
  const name = traitKey(t), track = trackOf(t);
  if (isPlace(name)) return name.replace("%Location Name%", track || "Track");
  const plain = name.replace("%series name% ", "");
  return withTrack && track ? `${plain} – ${track}` : plain;
}

export function briefOf(t, trait) {
  const track = trackOf(t);
  return track && !isPlace(traitKey(t)) ? `Home track: ${track}` : trait?.brief ?? "";
}

/** Lower case without accents, so "aland" finds "Åland Islands". */
export const plain = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Traits whose name, description, effect or original text matches; matches in the name come first. */
export function findTraits(traits, search) {
  const s = plain(search.trim());
  if (!s) return traits;
  // the start of a word counts more than the middle of one: "rain" is about rain before it is about training
  const starts = (v) => ` ${v.replace(/[^\p{L}\p{N}]+/gu, " ")}`.includes(` ${s}`);
  const rank = (t) => {
    const title = plain(cardTitle(t.name, false)), rest = [t.brief, t.effect, t.text, t.group].map(plain);
    return starts(title) ? 0 : rest.some(starts) ? 1 : title.includes(s) ? 2 : rest.some((v) => v.includes(s)) ? 3 : 9;
  };
  return traits.map((t) => [rank(t), t]).filter(([r]) => r < 9).sort((a, b) => a[0] - b[0]).map(([, t]) => t);
}

/** Turning the glow back on brings back its strength, but at least enough to be seen. */
export const glowAgain = (last) => Math.max(10, last || 50);

/** Writes one box of the career table. Rows are only made when there is something to put in them. */
export function setCell(career, row, col, value) {
  if (!value && !career[row]?.[col]) return;
  while (career.length <= row) career.push(["", "", "", "", ""]);
  while (career[row].length <= col) career[row].push("");
  career[row][col] = value;
}
/** Removes a season; the ones below keep their place. */
export function clearSeason(career, row) { if (career[row]) career[row] = ["", "", "", "", ""]; }

/** Everyday names and nationalities for countries whose official name does not contain them. */
const ALSO = {
  "United Kingdom": "uk great britain british", "United States": "usa us america american", "United Arab Emirates": "uae emirati",
  England: "english", Scotland: "scottish", Wales: "welsh", Netherlands: "holland dutch", "Türkiye": "turkey turkish", "Côte d'Ivoire": "ivory coast", Czechia: "czech republic", "Russian Federation": "russia", Myanmar: "burma",
  "Cabo Verde": "cape verde", Eswatini: "swaziland", Macao: "macau", "Timor-Leste": "east timor", "Holy See (Vatican City State)": "vatican", "Palestine, State of": "palestine",
  "Congo, The Democratic Republic of the": "drc", "Falkland Islands (Malvinas)": "falklands", France: "french", Germany: "german deutschland", Spain: "spanish", Switzerland: "swiss",
  Denmark: "danish", Finland: "finnish", Sweden: "swedish", Poland: "polish", Ireland: "irish", Japan: "japanese", China: "chinese", Portugal: "portuguese", Greece: "greek", Norway: "norwegian",
  "New Zealand": "kiwi", Philippines: "filipino", Belgium: "belgian", Thailand: "thai", Lebanon: "lebanese", Malta: "maltese", Peru: "peruvian", Cyprus: "cypriot", Luxembourg: "luxembourgish",
};

/** Countries matching a search: an exact name first, also an everyday one (UK), then names that start with it. */
export function findCountries(countries, search) {
  const s = plain(search.trim());
  if (!s) return countries;
  const rank = ({ name }) => {
    const n = plain(name), also = ALSO[name] ?? "";
    if (n === s) return -1;
    if (also.split(" ").includes(s)) return 0;
    if (n.startsWith(s)) return 1;
    if (n.split(/[ ,(-]+/).some((w) => w.startsWith(s))) return 2;
    if (` ${also}`.includes(` ${s}`)) return 3;
    return n.includes(s) ? 4 : 9;
  };
  return countries.map((c) => [rank(c), c]).filter(([r]) => r < 9).sort((a, b) => a[0] - b[0]).map(([, c]) => c);
}
/** Tracks matching a search in their own name or their country's: [{ track, country }]. */
export function findTracks(tracks, search) {
  const s = plain(search.trim());
  return tracks.flatMap(({ country, tracks: list }) => list.filter((t) => plain(t).includes(s) || plain(country).includes(s)).map((track) => ({ track, country })));
}
