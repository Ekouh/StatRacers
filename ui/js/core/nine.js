// The nine driver statistics as every part of the interface sees them: from 0 to 100, or nothing.

export const TOP = 100;

/** The word for a rating, such as "Very Good". */
export const band = (store, v) => (v == null ? "Not available" : store.catalog.bands.find(([from]) => v >= from)[1]);

/** What the games say about one of the nine, once the program has worked it out. */
export const ratingOf = (store, i) => store.totals?.ratings[i] ?? null;

/** Whether the games set this one of the nine at the moment. Then it cannot be moved by hand until the person takes it over. */
export const byGames = (store, i) => { const { nine } = store.racer; return nine?.mode === "games" && !nine.fixed.includes(i) && ratingOf(store, i)?.value != null; };

/** Whether the person has taken over a statistic that the games could set. */
export const takenOver = (store, i) => { const { nine } = store.racer; return nine?.mode === "games" && nine.fixed.includes(i) && ratingOf(store, i)?.value != null; };

const FROM = { game: "From game data", picture: "From screenshots", typed: "From values you typed", mixed: "From several sources" };
/** Where a statistic on the card comes from: always one of "game", "picture", "typed", "mixed", "hand" or "none". */
export const sourceOf = (store, i) => (byGames(store, i) ? ratingOf(store, i).source : store.profile.level[i] == null ? "none" : "hand");
export const sourceWords = (store, i) => FROM[sourceOf(store, i)] ?? (store.profile.level[i] == null ? "Not available" : "Set by you");
