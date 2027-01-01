//! Finds statistics in the words of a picture: which words are the name of a statistic, and which word beside or below them
//! is its value. Works on words and their places only, so it can be tested without a picture. It never makes a value up:
//! without a readable value nothing is reported, and doubts lower the certainty.
use super::{guess_for, Finding};
use crate::model::{games::Stat, normal::{self, value_of, Match, Names}, racer::Group, value::{plain, Kind, Parsed, Value}};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }

impl Rect {
    pub fn w(&self) -> f32 { self.x1 - self.x0 }
    pub fn h(&self) -> f32 { self.y1 - self.y0 }
    fn with(&self, o: &Rect) -> Rect { Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
    /// Share of the smaller height both have in common.
    fn same_row(&self, o: &Rect) -> f32 { (self.y1.min(o.y1) - self.y0.max(o.y0)) / self.h().min(o.h()).max(1.0) }
    fn same_column(&self, o: &Rect) -> f32 { (self.x1.min(o.x1) - self.x0.max(o.x0)) / self.w().min(o.w()).max(1.0) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word { pub text: String, pub at: Rect }

/// Words that belong together: a name, or a value.
#[derive(Clone, Debug)]
struct Run { words: Vec<Word>, at: Rect, used: Vec<bool>, /** Put together from two readings, and how certain that is. */ mended: Option<u8> }

impl Run {
    fn text(&self, from: usize, to: usize) -> String { self.words[from..to].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ") }
    fn part(&self, from: usize, to: usize) -> Rect { self.words[from + 1..to].iter().fold(self.words[from].at, |r, w| r.with(&w.at)) }
    fn free(&self) -> bool { self.used.iter().all(|u| !u) }
}

/// Puts words into rows and splits the rows where there is a wide gap.
fn runs(words: &[Word]) -> Vec<Run> {
    let mut words: Vec<Word> = words.iter().filter(|w| !w.text.trim().is_empty() && w.at.h() > 0.0).cloned().collect();
    words.sort_by(|a, b| a.at.y0.total_cmp(&b.at.y0));
    let mut rows: Vec<Vec<Word>> = Vec::new();
    for w in words {
        let fits = |r: &&mut Vec<Word>| r.iter().rev().take(6).any(|o| o.at.same_row(&w.at) > 0.6 && (o.at.h() / w.at.h()).max(w.at.h() / o.at.h()) < 1.9);
        match rows.iter_mut().rev().take(12).find(fits) { Some(r) => r.push(w), None => rows.push(vec![w]) }
    }
    let mut out = Vec::new();
    for mut r in rows {
        r.sort_by(|a, b| a.at.x0.total_cmp(&b.at.x0));
        let mut now: Vec<Word> = Vec::new();
        for w in r {
            if now.last().is_some_and(|l| w.at.x0 - l.at.x1 > 1.1 * l.at.h().max(w.at.h())) { out.push(run(std::mem::take(&mut now))); }
            now.push(w);
        }
        if !now.is_empty() { out.push(run(now)); }
    }
    out
}

fn run(words: Vec<Word>) -> Run { let at = words[1..].iter().fold(words[0].at, |r, w| r.with(&w.at)); Run { used: vec![false; words.len()], words, at, mended: None } }

struct Name { stat: usize, run: usize, from: usize, to: usize, at: Rect, said: String, means: Match }

const UNITS: [&str; 24] = ["km", "mi", "m", "ft", "yd", "yds", "miles", "km/h", "kmh", "kph", "mph", "h", "min", "s", "hours", "hour", "minutes", "days", "day", "d", "%", "sp", "k", "x"];

/// The parts of a run that are names: what stands between its values.
fn labels(run: &Run) -> Vec<(usize, usize)> {
    let (mut out, mut from, mut value) = (Vec::new(), None, false);
    for (i, w) in run.words.iter().enumerate() {
        let t = w.text.to_lowercase();
        let digits = t.chars().any(|c| c.is_ascii_digit()) && !normal::is_ordinal(&t, run.words.get(i + 1).map(|n| n.text.as_str()));
        let near = |n: Option<usize>| n.and_then(|n| run.words.get(n)).map(|w| w.text.to_lowercase());
        let wordy = |t: Option<String>| t.is_some_and(|t| t.chars().any(char::is_alphabetic) && !t.chars().any(|c| c.is_ascii_digit()));
        // the 3 of "Top 3 finishes" and the stroke of "Races / Wins" belong to the name
        let named = (t.chars().all(|c| c.is_ascii_digit()) && near(i.checked_sub(1)).as_deref() == Some("top") && wordy(near(Some(i + 1))))
            // and so does the 5 of "Top 5s", and of "Top 5" with the value beside it
            || (["3", "5", "10", "3s", "5s", "10s"].contains(&t.as_str()) && from == i.checked_sub(1) && near(i.checked_sub(1)).as_deref() == Some("top") && !wordy(near(Some(i + 1)))) || (t == "/" && from.is_some() && wordy(near(i.checked_sub(1))) && wordy(near(Some(i + 1))));
        if named { continue; }
        value = digits || t.chars().all(|c| !c.is_alphanumeric()) || (value && UNITS.contains(&t.as_str()));
        if value { if let Some(f) = from.take() { out.push((f, i)); } } else if from.is_none() { from = Some(i); }
    }
    out.extend(from.map(|f| (f, run.words.len())));
    out
}

/// Finds the names of the statistics. A name has to say all of it: nothing may be left over that narrows it down.
fn names(known: &Names, runs: &mut [Run]) -> Vec<Name> {
    let mut lengths: Vec<usize> = known.lengths().filter(|(s, _)| matches!(known.stats[*s].kind, Kind::Text | Kind::Grade)).map(|l| l.1).collect();
    lengths.sort_unstable();
    lengths.dedup();
    let mut all: Vec<Name> = Vec::new();
    for (r, run) in runs.iter().enumerate() {
        for (from, end) in labels(run) {
            let whole = run.text(from, end);
            // "won/completed" beside "11/37" are two statistics
            if whole.contains('/') && run.words[from..end].iter().any(|w| w.text.split('/').filter(|p| p.chars().count() > 2).count() > 1) { continue; }
            // the value of a text or a grade can follow directly
            let short = || lengths.iter().rev().filter(|n| from + **n < end).find_map(|n| known.of(&run.text(from, from + n), false).filter(|m| m.off == 0 && !m.career && matches!(known.stats[m.stat].kind, Kind::Text | Kind::Grade)).map(|m| (m, from + n)));
            if let Some((means, to)) = known.of(&whole, false).map(|m| (m, end)).or_else(short) { all.push(Name { stat: means.stat, run: r, from, to, at: run.part(from, to), said: run.text(from, to), means }); }
        }
    }
    // one statistic, one row: where it stands clearly, rows that are only similar are something else
    let clearest = |s: usize| all.iter().filter(|n| n.stat == s).map(|n| (n.means.career, n.means.off)).min().unwrap_or_default();
    let keep: Vec<bool> = all.iter().map(|n| (n.means.career, n.means.off) == clearest(n.stat)).collect();
    let out: Vec<Name> = all.into_iter().zip(keep).filter(|k| k.1).map(|k| k.0).collect();
    for n in &out { runs[n.run].used[n.from..n.to].iter_mut().for_each(|u| *u = true); }
    out
}

/// The heading a value stands under, if that says everything below it is only a part, such as ONLINE. Headings can also stand
/// side by side over their columns: then the one over the value or its name counts.
fn heading(runs: &[Run], name: &Rect, value: Option<Rect>, said: &str) -> Option<String> {
    let text = |r: &Run| r.text(0, r.words.len());
    let title = |r: &Run| r.free() && !r.words.iter().any(|w| w.text.chars().any(|c| c.is_ascii_digit()));
    let beside = |r: &Run| runs.iter().filter(|o| o.at != r.at && o.at.same_row(&r.at) > 0.5).collect::<Vec<_>>();
    let above: Vec<&Run> = runs.iter().filter(|r| title(r) && r.at.y1 <= name.y0 + 0.3 * name.h()).collect();
    let nearest = |of: Vec<&Run>| of.into_iter().max_by(|a, b| a.at.y1.total_cmp(&b.at.y1)).cloned();
    let alone = nearest(above.iter().filter(|r| r.at.x0 < name.x1 && beside(r).is_empty()).copied().collect());
    let (value, block) = (value.unwrap_or(*name), value.map_or(*name, |v| name.with(&v)));
    let over = |r: &Run, at: &Rect| r.at.x0 < at.x1 && r.at.x1 > at.x0;
    let row: Vec<&Run> = above.iter().filter(|r| { let o = beside(r); over(r, &block) && !o.is_empty() && o.iter().all(|o| title(o)) }).copied().collect();
    let column = nearest(row.clone()).and_then(|n| { let same: Vec<&Run> = row.iter().filter(|r| r.at.same_row(&n.at) > 0.5).copied().collect(); same.iter().find(|r| over(r, &value)).or(same.first()).map(|r| (*r).clone()) }).filter(|r| normal::is_mode(&text(r)));
    [column, alone].into_iter().flatten().map(|r| text(&r)).find(|t| t.chars().count() <= 32 && normal::narrows(t, said))
}

/// Another number in line with a value: a second column, such as SEASON beside CAREER, or a second row, such as Oval above Road.
fn neighbour(runs: &[Run], c: &Candidate, kind: Kind) -> Option<String> {
    let number = |t: &str| t.chars().any(|c| c.is_ascii_digit()) && t.chars().filter(|c| c.is_alphabetic()).count() <= 2 && !t.starts_with(['/', '(']) && (kind == Kind::Percent || !t.contains('%'));
    let run = &runs[c.run];
    if c.way == Way::Right && c.to < run.words.len() { return Some(run.text(c.to, run.words.len())).filter(|t| number(t)); }
    let next = match c.way {
        Way::Right => runs.iter().filter(|r| r.at.x0 >= c.at.x1 && r.at.same_row(&c.at) > 0.5).min_by(|a, b| a.at.x0.total_cmp(&b.at.x0)),
        Way::Below => runs.iter().filter(|r| r.at.y0 >= c.at.y1 - 0.3 * c.at.h() && r.at.y0 - c.at.y1 < 2.2 * c.at.h() && r.at.same_column(&c.at) > 0.3).min_by(|a, b| a.at.y0.total_cmp(&b.at.y0)),
        Way::Above => None,
    }?;
    Some(next.text(0, next.words.len())).filter(|t| number(t))
}

/// Two more numbers under a value: the column of a table, such as the result of one race. That is no value of a career.
fn column(runs: &[Run], c: &Candidate) -> bool {
    let number = |r: &Run| { let t = r.text(0, r.words.len()); t.starts_with(|c: char| c.is_ascii_digit() || c == '+') && t.chars().filter(|c| c.is_alphabetic()).count() <= 4 };
    let under = |at: &Rect| runs.iter().filter(|r| r.at.y0 >= at.y1 - 0.3 * at.h() && r.at.y0 - at.y1 < 2.2 * at.h() && r.at.same_column(at) > 0.3).min_by(|a, b| a.at.y0.total_cmp(&b.at.y0)).filter(|r| number(r)).map(|r| r.at);
    c.way == Way::Below && under(&c.at).and_then(|at| under(&at)).is_some()
}

/// Whether a value stands in a column with others.
fn in_list(at: &Rect, runs: &[Run]) -> bool { runs.iter().filter(|r| (r.at.x1 - at.x1).abs() < 0.4 * at.h() || (r.at.x0 - at.x0).abs() < 0.4 * at.h()).count() >= 3 }

/// Values of a list end at the same place on the right. One that ends earlier was cut off by the reader: the missing piece is read alone.
fn mend(runs: &mut [Run], look: &mut Look) {
    let digits = |r: &Run| r.words.iter().any(|w| w.text.chars().any(|c| c.is_ascii_digit())) && labels(r).first().is_none_or(|l| l.0 > 0);
    let ends: Vec<Rect> = runs.iter().filter(|r| digits(r)).map(|r| r.at).collect();
    let Some(edge) = ends.iter().map(|e| (ends.iter().filter(|o| (o.x1 - e.x1).abs() < 0.4 * e.h()).count(), e.x1)).max_by_key(|e| e.0).filter(|e| e.0 >= 3).map(|e| e.1) else { return };
    let left = ends.iter().filter(|e| (e.x1 - edge).abs() < 0.4 * e.h()).fold(f32::MAX, |a, e| a.min(e.x0));
    for i in 0..runs.len() {
        let at = runs[i].at;
        if !digits(&runs[i]) || edge - at.x1 < 0.8 * at.h() || at.x1 < left - 4.0 * at.h() || runs.iter().any(|o| o.at.x0 > at.x1 && o.at.same_row(&at) > 0.5) { continue; }
        let seen = runs[i].text(0, runs[i].words.len());
        let pieces: Vec<String> = look(Rect { x0: at.x1 + 0.3 * at.h(), x1: edge + 1.0, ..at }).into_iter().filter(|t| t.chars().any(|c| c.is_ascii_digit())).collect();
        let Some(more) = pieces.first().cloned() else { continue };
        // two closer looks that agree are as good as for any other value
        let sure = if pieces.len() > 1 && pieces.iter().all(|p| *p == more) { 84 } else { 70 };
        // the piece may begin with signs that were read already
        let twice = (1..=more.len().min(seen.len())).rev().find(|n| more.is_char_boundary(*n) && seen.ends_with(&more[..*n]));
        let text = twice.map_or_else(|| format!("{seen} {more}"), |n| format!("{seen}{}", &more[n..]));
        let whole = Rect { x1: edge, ..at };
        runs[i] = Run { words: vec![Word { text, at: whole }], at: whole, used: vec![false], mended: Some(sure) };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way { Right, Below, Above }

struct Candidate { name: usize, way: Way, run: usize, from: usize, to: usize, at: Rect, value: Parsed, seen: String }

/// Without the signs that only separate a name from its value. For money and ratings a minus before the number belongs to it.
fn bare(kind: Kind, t: &str) -> &str {
    let r = t.trim_start_matches([':', '-', '−', '.', ' ']);
    let before = &t[..t.len() - r.len()];
    match before.char_indices().last() {
        Some((i, '-' | '−')) if matches!(kind, Kind::Money | Kind::Number) && r.starts_with(|c: char| c.is_ascii_digit() || "$€£¥".contains(c)) => &t[i..],
        _ => r,
    }
}

/// Values that could belong to a name, at most one for each direction.
fn candidates(stats: &[Stat], runs: &[Run], names: &[Name], k: usize) -> Vec<Candidate> {
    let n = &names[k];
    let s = &stats[n.stat];
    let mut out = Vec::new();
    let mut offer = |way: Way, r: usize, from: usize, to: usize| -> bool {
        if from >= to || runs[r].used[from..to].iter().any(|u| *u) { return false; }
        let seen = runs[r].text(from, to);
        let Some(value) = value_of(s, &n.said, bare(s.kind, &seen)) else { return false };
        // a sentence is no value, and neither is the next heading
        if s.kind == Kind::Text && (seen.chars().count() > 40 || seen.chars().all(|c| !c.is_alphanumeric())) { return false; }
        out.push(Candidate { name: k, way, run: r, from, to, at: runs[r].part(from, to), value, seen });
        true
    };
    // in the same run: "RACES 128", or the value before the name: "128 races"
    let end = runs[n.run].words.len();
    let inside = offer(Way::Right, n.run, n.to, end) || (end - n.to > 1 && offer(Way::Right, n.run, n.to, n.to + 1));
    if !inside {
        // the nearest thing to the right, unless another name stands between
        let mut right: Vec<usize> = (0..runs.len()).filter(|r| *r != n.run && runs[*r].at.x0 >= n.at.x1 - 2.0 && runs[*r].at.same_row(&n.at) > 0.5).collect();
        right.sort_by(|a, b| runs[*a].at.x0.total_cmp(&runs[*b].at.x0));
        for r in right.into_iter().take(2) {
            if !runs[r].free() { break; }
            if offer(Way::Right, r, 0, runs[r].words.len()) { break; }
            // 97 (31%)
            if runs[r].words.get(1).is_some_and(|w| w.text.starts_with('(')) && offer(Way::Right, r, 0, 1) { break; }
            // little pictures before the value are read as single signs
            if runs[r].words.len() > 1 && offer(Way::Right, r, runs[r].words.len() - 1, runs[r].words.len()) { break; }
            if runs[r].words.iter().any(|w| w.text.chars().filter(|c| c.is_alphabetic()).count() > 3) { break; }
        }
    }
    for way in [Way::Below, Way::Above] {
        let gap = |r: &Run| if way == Way::Below { r.at.y0 - n.at.y1 } else { n.at.y0 - r.at.y1 };
        let near = (0..runs.len()).filter(|r| *r != n.run && gap(&runs[*r]) > -0.3 * n.at.h() && gap(&runs[*r]) < 2.2 * n.at.h().max(runs[*r].at.h()) && runs[*r].at.same_column(&n.at) > 0.3)
            .min_by(|a, b| gap(&runs[*a]).total_cmp(&gap(&runs[*b])));
        if let Some(r) = near { offer(way, r, 0, runs[r].words.len()); }
    }
    if n.from > 0 { offer(Way::Above, n.run, 0, n.from); }
    out
}

/// A second, closer look at one part of the picture. Gives the text it reads there.
pub type Look<'a> = dyn FnMut(Rect) -> Vec<String> + 'a;

/// `size` is that of the picture the places refer to.
pub fn find(known: &Names, words: &[Word], size: (f32, f32), look: &mut Look) -> Vec<Finding> {
    let stats = known.stats;
    let mut runs = runs(words);
    mend(&mut runs, look);
    let names = names(known, &mut runs);
    let said = |n: &Name, runs: &[Run]| runs[n.run].text(n.from, n.to);
    let all: Vec<Vec<Candidate>> = (0..names.len()).map(|k| candidates(stats, &runs, &names, k)).collect();
    // a screen puts all its values on the same side
    let votes = |w: Way| all.iter().filter(|c| c.iter().any(|c| c.way == w && c.value.value.number().is_some())).count();
    let mut ways = [Way::Right, Way::Below, Way::Above];
    ways.sort_by_key(|w| std::cmp::Reverse(votes(*w)));
    let clear = votes(ways[0]) >= 3 && votes(ways[0]) >= 2 * votes(ways[1]);

    let mut list: Vec<Candidate> = all.into_iter().flatten().collect();
    list.sort_by_key(|c| ways.iter().position(|w| *w == c.way));
    let share = |r: Rect| [r.x0 / size.0, r.y0 / size.1, r.x1 / size.0, r.y1 / size.1].map(|v| v.clamp(0.0, 1.0));
    let mut out: Vec<(usize, Finding)> = Vec::new();
    let mut done = vec![false; names.len()];
    let mut more: Vec<Option<String>> = vec![None; names.len()];
    let mut columns = false;
    for c in list {
        if done[c.name] || runs[c.run].used[c.from..c.to].iter().any(|u| *u) { continue; }
        done[c.name] = true;
        runs[c.run].used[c.from..c.to].iter_mut().for_each(|u| *u = true);
        let (n, s) = (&names[c.name], &stats[names[c.name].stat]);
        more[c.name] = neighbour(&runs, &c, s.kind);
        columns |= more[c.name].is_some() && column(&runs, &c);
        let mut sure: i32 = 96 - if c.value.exact { 0 } else { 25 };
        // far away and in no column with others: more likely two things that only stand at the same height
        if c.way == Way::Right && c.at.x0 - n.at.x1 > 25.0 * n.at.h() && !in_list(&c.at, &runs) { sure -= 50; }
        if c.way != ways[0] { sure -= if clear { 35 } else { 12 }; }
        // small letters are read wrongly more often
        if c.at.h() < 11.0 { sure -= 10; }
        let (mut value, mut seen, mut note) = (c.value, c.seen, String::new());
        // the second look has to say the same
        if let Some(m) = runs[c.run].mended { let p = value; out.push((c.name, Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: said(n, &runs), kind: s.kind, unit: p.unit.clone(), value: Some(p.value), seen, sure: if p.exact { m } else { 60 }, note: "Put together from two readings.".into(), spot: Some((0, share(c.at))), ..Finding::default() })); continue; }
        let texts = look(c.at);
        // a % that was seen is a stronger sign than a closer look that has none: "010" is 40% read badly
        let signed = |t: &str| s.kind != Kind::Percent || t.contains('%') || !seen.contains('%');
        let again: Vec<Parsed> = texts.iter().filter_map(|t| value_of(s, &n.said, bare(s.kind, t)).map(|p| Parsed { exact: p.exact && signed(t), ..p })).collect();
        // of a longer text a closer look sometimes sees only the last words; that contradicts nothing
        let spaced = |t: &str| format!(" {} ", t.split_whitespace().map(plain).collect::<Vec<_>>().join(" "));
        let part = |p: &Parsed| match (&p.value, &value.value) { (Value::Text(a), Value::Text(b)) => a.len() < b.len() && spaced(b).contains(&spaced(a)), _ => false };
        let agrees = |p: &Parsed| p.value.same(&value.value) || part(p);
        let same = again.iter().filter(|p| agrees(p)).count();
        let other: Vec<&Parsed> = again.iter().filter(|p| !agrees(p)).collect();
        if let Some(best) = other.iter().find(|p| p.exact && other.iter().filter(|o| o.value.same(&p.value)).count() > same) {
            // both closer looks agree against the first
            note = format!("First read as \"{seen}\".");
            let clear = same == 0 && other.len() > 1;
            value = (*best).clone();
            seen = texts.iter().find(|t| value_of(s, &n.said, t).is_some_and(|p| p.value.same(&value.value))).cloned().unwrap_or(seen);
            sure = if clear { 72 } else { 55 };
        } else if !other.is_empty() {
            note = format!("Hard to read, it could also be \"{}\". Please compare.", texts.iter().find(|t| value_of(s, &n.said, t).is_some_and(|p| !p.value.same(&value.value))).map_or("", |t| t.as_str()));
            sure = sure.min(60);
        } else if same == 0 { sure -= 20; }
        else if same > 1 && again.iter().any(|p| p.exact) { sure += 2; }
        out.push((c.name, Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: said(n, &runs), kind: s.kind, unit: value.unit.clone(), value: Some(value.value), seen, sure: sure.clamp(5, 98) as u8, note, spot: Some((0, share(c.at))), ..Finding::default() }));
    }

    // names whose value was not read: look where the others have theirs
    for (k, n) in names.iter().enumerate().filter(|(k, _)| !done[*k]) {
        let s = &stats[n.stat];
        let h = n.at.h();
        let places: Vec<Rect> = match ways[0] {
            Way::Right => {
                // the column in which the other values stand, if there is one
                let xs: Vec<Rect> = out.iter().map(|(_, f)| f.spot.map_or(Rect::default(), |(_, r)| Rect { x0: r[0] * size.0, y0: r[1] * size.1, x1: r[2] * size.0, y1: r[3] * size.1 })).filter(|r| r.x0 > n.at.x1).collect();
                let (x0, x1) = xs.iter().fold((f32::MAX, 0.0_f32), |(a, b), r| (a.min(r.x0), b.max(r.x1)));
                // this value may be wider than the others, but it ends before the next name
                let next = names.iter().map(|o| o.at).filter(|o| o.x0 > x0 && o.same_row(&n.at) > 0.3).fold(size.0, |m, o| m.min(o.x0 - h));
                if xs.is_empty() { vec![] } else { vec![Rect { x0: (x0 - h).max(n.at.x1), y0: n.at.y0 - 0.2 * h, x1: (x1 + (x1 - x0).max(4.0 * h)).min(next), y1: n.at.y1 + 0.2 * h }] }
            }
            Way::Below => vec![Rect { x0: n.at.x0 - h, y0: n.at.y1, x1: n.at.x1 + h, y1: n.at.y1 + 2.6 * h }],
            Way::Above => vec![Rect { x0: n.at.x0 - h, y0: n.at.y0 - 2.6 * h, x1: n.at.x1 + h, y1: n.at.y0 }],
        };
        let before = out.len();
        for p in places {
            let texts = look(p);
            let found: Vec<(Parsed, &String)> = texts.iter().filter_map(|t| value_of(s, &n.said, t).map(|v| (v, t))).collect();
            let Some((v, t)) = found.first() else { continue };
            if s.kind == Kind::Text { continue; }
            let agree = found.len() > 1 && found.iter().all(|(o, _)| o.value.same(&v.value));
            out.push((k, Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: said(n, &runs), kind: s.kind, unit: v.unit.clone(), value: Some(v.value.clone()), seen: (*t).clone(), sure: if agree && v.exact { 74 } else { 45 }, spot: Some((0, share(p))), ..Finding::default() }));
            break;
        }
        // seen but not readable: the person can type it, which is better than silence
        if out.len() == before && n.means.off == 0 && plain(&s.name).len() > 3 && runs[n.run].words.len() == n.to - n.from { out.push((k, Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: said(n, &runs), kind: s.kind, sure: 0, spot: Some((0, share(n.at))), ..Finding::default() })); }
    }
    // in reading order
    out.sort_by_key(|(k, _)| { let at = names[*k].at; ((at.y0 / 12.0) as i32, at.x0 as i32) });
    // one number too many is an accident, several in line are another column or row
    let table = columns || more.iter().flatten().count() > 1;
    let place = |f: &Finding| f.value.as_ref().and(f.spot).map(|(_, r)| Rect { x0: r[0] * size.0, y0: r[1] * size.1, x1: r[2] * size.0, y1: r[3] * size.1 });
    // the name and the value both have to be clear
    let mut out: Vec<Finding> = out.into_iter().map(|(k, mut f)| {
        let m = &names[k].means;
        f.sure = f.sure.min(m.sure());
        f.note = [f.note.as_str(), m.note()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let mut doubt = |why: String| { f.sure = f.sure.min(60); f.note = format!("{} {why}", f.note).trim().into(); };
        if let Some(m) = more[k].as_ref().filter(|_| table) { doubt(format!("There is more than one number for it, also \"{m}\". Please compare.")); }
        if let Some(h) = heading(&runs, &names[k].at, place(&f), &names[k].said) { f.part = true; f.sure = f.sure.min(60); f.note = format!("{} It stands under \"{h}\" and may be only a part.", f.note).trim().into(); }
        f
    }).collect();
    // "Overtakes 31 / 84": the second number is most likely how many were tried, which only the person can confirm
    for (part, whole) in [("overtakes", "overtake-attempts"), ("attacks-held", "attacks-faced")] {
        if out.iter().any(|f| f.stat.as_deref() == Some(whole)) { continue; }
        let Some(f) = out.iter().find(|f| f.stat.as_deref() == Some(part)).cloned() else { continue };
        let (Some((_, b)), Some(s)) = (f.seen.split_once('/'), stats.iter().find(|s| s.id == whole)) else { continue };
        if let Some(p) = value_of(s, &s.name, b.trim()) { out.push(Finding { stat: Some(s.id.clone()), label: s.name.clone(), value: Some(p.value), unit: p.unit, sure: f.sure.min(60), note: format!("From \"{}\". Please check that the second number is this.", f.seen), ..f }); }
    }
    out.extend(rest(known, &mut runs, size, clear.then_some(ways[0]), look));
    out
}

/// "won/completed" with "11 / 37": two values in one line.
pub(super) fn pair(label: &str, seen: &str) -> Vec<(String, String)> {
    let one = || vec![(label.to_string(), seen.to_string())];
    let Some((a, b)) = seen.split_once('/').map(|(a, b)| (a.trim(), b.trim())) else { return one() };
    if [a, b].iter().any(|x| x.is_empty() || !x.chars().all(|c| c.is_ascii_digit() || " .,".contains(c))) { return one(); }
    // "Races won / entered" are races won and races entered
    if let Some((x, y)) = label.split_once(" / ") {
        let (x, y): (Vec<&str>, Vec<&str>) = (x.split_whitespace().collect(), y.split_whitespace().collect());
        // "Clean laps / Laps": the second name is whole already
        let one = |w: &str| plain(w).trim_end_matches('s').to_string();
        if y.iter().any(|w| x.iter().any(|v| one(v) == one(w))) { return vec![(x.join(" "), a.into()), (y.join(" "), b.into())]; }
        let whole: Vec<&str> = x[..x.len().saturating_sub(y.len())].iter().chain(&y).copied().collect();
        return vec![(x.join(" "), a.into()), (whole.join(" "), b.into())];
    }
    let half = |k: usize| label.split(' ').map(|w| match w.split_once('/') { Some((x, y)) => if k == 0 { x } else { y }, None => w }).collect::<Vec<_>>().join(" ");
    if label.contains('/') { vec![(half(0), a.into()), (half(1), b.into())] } else { vec![(label.into(), a.into())] }
}

/// Names and values that belong to no known statistic: offered, never chosen.
fn rest(known: &Names, runs: &mut [Run], size: (f32, f32), way: Option<Way>, look: &mut Look) -> Vec<Finding> {
    let mut out = Vec::new();
    if way.is_some_and(|w| w != Way::Right) { return out; }
    let name = |r: &Run, to: usize| { let t = r.text(0, to); (labels(r).first() == Some(&(0, to)) && t.chars().filter(|c| c.is_alphabetic()).count() >= 3 && t.chars().count() <= 60).then_some(t) };
    // a list has its values under each other: then texts are values too, and distance does not matter
    let list = |o: &Run, runs: &[Run]| in_list(&o.at, runs);
    for r in 0..runs.len() {
        if out.len() >= 40 { break; }
        if !runs[r].free() { continue; }
        let n = runs[r].words.len();
        let ends_in_value = n > 1 && labels(&runs[r]).first().is_some_and(|l| l.0 == 0 && l.1 < n);
        let found = if ends_in_value { let to = labels(&runs[r])[0].1; name(&runs[r], to).map(|t| (t, r, to, n)) } else {
            let next = (0..runs.len()).filter(|o| *o != r && runs[*o].at.x0 > runs[r].at.x1 && runs[*o].at.same_row(&runs[r].at) > 0.5).min_by(|a, b| runs[*a].at.x0.total_cmp(&runs[*b].at.x0));
            next.filter(|o| runs[*o].free() && (list(&runs[*o], runs) || (runs[*o].at.x0 - runs[r].at.x1 < 8.0 * runs[r].at.h() && runs[*o].text(0, runs[*o].words.len()).chars().any(|c| c.is_ascii_digit())))).and_then(|o| name(&runs[r], n).map(|t| (t, o, 0, runs[o].words.len())))
        };
        let Some((label, o, from, to)) = found else { continue };
        // outside a list a long text is a sentence
        if label.chars().count() > 32 && !list(&runs[o], runs) { continue; }
        let at = runs[o].part(from, to);
        let (whole, spot) = (runs[o].text(from, to), Some((0, [at.x0 / size.0, at.y0 / size.1, at.x1 / size.0, at.y1 / size.1])));
        let pairs = pair(&label, &whole);
        let again = pairs.len() > 1 && look(at).iter().any(|t| pair(&label, t).iter().map(|p| plain(&p.1)).eq(pairs.iter().map(|p| plain(&p.1))));
        for (label, seen) in pairs {
            // both halves of "won/completed" can be statistics of this game
            if let Some((m, p)) = known.of(&label, false).and_then(|m| { let s = &known.stats[m.stat]; value_of(s, &label, &seen).map(|p| (m, p)) }) {
                let s = &known.stats[m.stat];
                out.push(Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: label, kind: s.kind, value: Some(p.value), unit: p.unit, seen: whole.clone(), sure: m.sure().min(if again && p.exact { 94 } else { 60 }), note: format!("From \"{whole}\"."), spot, ..Finding::default() });
                continue;
            }
            let (kind, value, unit) = guess_for(&label, &seen);
            if matches!(value, Value::Text(_)) && !list(&runs[o], runs) { continue; }
            let note = known.part_of(&label).map_or_else(|| "Not in the list of this game. Choose what it is, or keep it as your own.".to_string(), |s| format!("This looks like only a part of {}, so it is kept apart.", s.name));
            out.push(Finding { label: normal::readable(&label), said: label, kind, group: if kind == Kind::Lap { Group::Record } else { Group::Statistic }, value: Some(value), unit, seen, sure: 40, note, spot, ..Finding::default() });
        }
        runs[r].used.iter_mut().for_each(|u| *u = true);
        runs[o].used.iter_mut().for_each(|u| *u = true);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{games::registry, normal::Learned};

    /// Words as a reader gives them, each letter 10 wide and 20 high.
    fn page(lines: &[(f32, f32, &str)]) -> Vec<Word> {
        lines.iter().flat_map(|(x, y, t)| { let mut x = *x; t.split(' ').map(|w| { let at = Rect { x0: x, y0: *y, x1: x + 10.0 * w.chars().count() as f32, y1: y + 20.0 }; x = at.x1 + 8.0; Word { text: w.into(), at } }).collect::<Vec<_>>() }).collect()
    }
    fn read(game: &str, lines: &[(f32, f32, &str)], again: &[(&str, &str)]) -> Vec<(String, String, u8)> {
        let words = page(lines);
        let w = words.clone();
        // the closer look sees the same words, except where the test says otherwise
        let mut look = move |r: Rect| { let t = w.iter().filter(|w| w.at.x0 >= r.x0 - 1.0 && w.at.x1 <= r.x1 + 1.0 && w.at.y0 >= r.y0 - 1.0 && w.at.y1 <= r.y1 + 1.0).map(|w| w.text.clone()).collect::<Vec<_>>().join(" "); let t = again.iter().find(|a| a.0 == t).map_or(t, |a| a.1.to_string()); vec![t.clone(), t] };
        find(&Names::new(&registry().game(game).unwrap().all().cloned().collect::<Vec<_>>(), &Learned::new()), &words, (1920.0, 1080.0), &mut look).into_iter().map(|f| (f.stat.unwrap_or(f.label), match f.value.unwrap() { Value::Number(n) => n.to_string(), Value::Text(t) => t }, f.sure)).collect()
    }
    fn short(v: &[(String, String, u8)]) -> Vec<(&str, &str, bool)> { v.iter().map(|(a, b, s)| (a.as_str(), b.as_str(), *s >= super::super::SURE)).collect() }

    #[test]
    fn values_to_the_right() {
        let got = read("gran-turismo-7", &[(100.0, 100.0, "Total Races"), (800.0, 100.0, "1,284"), (100.0, 150.0, "Race Wins"), (800.0, 150.0, "97"), (100.0, 200.0, "Podium Finishes"), (800.0, 200.0, "312"), (100.0, 250.0, "Distance Driven"), (800.0, 250.0, "24,816.5 km"), (100.0, 300.0, "Driver Rating"), (800.0, 300.0, "A"), (100.0, 350.0, "Tickets used"), (800.0, 350.0, "31")], &[]);
        assert_eq!(short(&got), [("races", "1284", true), ("wins", "97", true), ("podiums", "312", true), ("distance", "24816.5", true), ("driver-rating", "A", true), ("Tickets used", "31", false)]);
    }

    #[test]
    fn values_below_or_above_their_names() {
        let below = [(100.0, 100.0, "RACES WON"), (100.0, 130.0, "128"), (400.0, 100.0, "TIMES BUSTED"), (400.0, 130.0, "14"), (700.0, 100.0, "BANK"), (700.0, 130.0, "1,250,000"), (100.0, 200.0, "TOP SPEED"), (100.0, 230.0, "412 km/h")];
        assert_eq!(short(&read("nfs-heat", &below, &[])), [("wins", "128", true), ("times-busted", "14", true), ("money", "1250000", true), ("top-speed", "412", true)]);
        let above: Vec<_> = below.iter().map(|(x, y, t)| (*x, if (*y as i32) % 100 == 0 { y + 60.0 } else { *y }, *t)).collect();
        assert_eq!(short(&read("nfs-heat", &above, &[])), [("wins", "128", true), ("times-busted", "14", true), ("money", "1250000", true), ("top-speed", "412", true)]);
    }

    #[test]
    fn a_part_beside_the_whole_is_never_taken_for_it() {
        let none = |v: &[(String, String, u8)]| v.iter().all(|x| x.2 < super::super::SURE);
        // two lists side by side, each under its heading
        let got = read("f1-24", &[(100.0, 100.0, "GENERAL"), (900.0, 100.0, "ONLINE"), (100.0, 150.0, "Distance driven"), (500.0, 150.0, "1,204 km"), (900.0, 150.0, "Races"), (1300.0, 150.0, "45"), (100.0, 200.0, "Laps"), (500.0, 200.0, "812"), (900.0, 200.0, "Wins"), (1300.0, 200.0, "3")], &[]);
        assert_eq!(got.iter().filter(|x| x.2 >= super::super::SURE).map(|x| x.0.as_str()).collect::<Vec<_>>(), ["distance", "laps"]);
        // one list with two columns of numbers, whichever comes first
        for (a, b) in [("SEASON", "CAREER"), ("CAREER", "SEASON")] {
            let got = read("f1-24", &[(600.0, 100.0, a), (900.0, 100.0, b), (100.0, 150.0, "Races"), (600.0, 150.0, "12"), (900.0, 150.0, "240"), (100.0, 200.0, "Wins"), (600.0, 200.0, "3"), (900.0, 200.0, "41")], &[]);
            assert!(none(&got) && got.iter().any(|x| x.0 == "races"), "{got:?}");
        }
        // a line for each kind of race
        let got = read("iracing", &[(300.0, 100.0, "Starts"), (500.0, 100.0, "Wins"), (700.0, 100.0, "Poles"), (100.0, 140.0, "Oval"), (300.0, 140.0, "120"), (500.0, 140.0, "5"), (700.0, 140.0, "2"), (100.0, 180.0, "Road"), (300.0, 180.0, "200"), (500.0, 180.0, "10"), (700.0, 180.0, "8")], &[]);
        assert!(none(&got) && got.iter().filter(|x| ["races", "wins", "poles"].contains(&x.0.as_str())).count() == 3, "{got:?}");
        // the count stands before its share, and that is no second column
        let got = read("forza-horizon-5", &[(100.0, 100.0, "Races won"), (800.0, 100.0, "97"), (1000.0, 100.0, "31%"), (100.0, 150.0, "Podiums"), (800.0, 150.0, "125"), (1000.0, 150.0, "40%"), (100.0, 250.0, "Total races"), (800.0, 250.0, "312")], &[]);
        assert!(got.iter().filter(|x| ["wins", "races"].contains(&x.0.as_str())).all(|x| x.2 >= super::super::SURE), "{got:?}");
    }

    #[test]
    fn what_stands_in_the_name_is_understood() {
        let got = read("forza-horizon-5", &[(100.0, 100.0, "Total Miles Driven"), (800.0, 100.0, "24,816"), (100.0, 150.0, "Top 3 finishes"), (800.0, 150.0, "88"), (100.0, 200.0, "Races / Wins"), (800.0, 200.0, "37 / 11"), (100.0, 250.0, "Total Winnings"), (800.0, 250.0, "CR 99,000"), (100.0, 300.0, "STARS"), (800.0, 300.0, "214")], &[]);
        let of = |id: &str| got.iter().find(|x| x.0 == id).map(|x| x.1.as_str());
        assert_eq!((of("podiums"), of("races"), of("wins"), of("money-earned"), of("money")), (Some("88"), Some("37"), Some("11"), Some("99000"), None), "{got:?}");
    }

    #[test]
    fn what_the_nine_need_is_read_too() {
        let lines = [("Avg Start", "7.4"), ("Avg Finish", "6,2"), ("Top 5s", "88"), ("Incidents per race", "3.18"), ("Overtakes", "31 / 84"), ("Overtakes defended / Times attacked", "40 / 52"), ("Clean laps / Laps", "812 / 1,204"), ("Penalties received", "12"), ("Collisions", "240"), ("Leaderboard top", "4.5%")];
        let got = read("f1-24", &lines.iter().enumerate().flat_map(|(i, l)| [(100.0, 100.0 + 50.0 * i as f32, l.0), (800.0, 100.0 + 50.0 * i as f32, l.1)]).collect::<Vec<_>>(), &[]);
        let sure = |v: &[(String, String, u8)]| v.iter().filter(|x| x.2 >= super::super::SURE).map(|x| (x.0.clone(), x.1.clone())).collect::<Vec<_>>();
        assert_eq!(sure(&got).iter().map(|x| (x.0.as_str(), x.1.as_str())).collect::<Vec<_>>(), [("average-start", "7.4"), ("average-finish", "6.2"), ("top-fives", "88"), ("average-incidents", "3.18"), ("overtakes", "31"), ("penalties", "12"), ("contacts", "240"), ("time-trial-top", "4.5"), ("attacks-held", "40"), ("attacks-faced", "52"), ("clean-laps", "812"), ("laps", "1204")]);
        // what the second number of "31 / 84" is, only the person can say
        assert_eq!(got.iter().filter(|x| x.2 < super::super::SURE).map(|x| (x.0.as_str(), x.1.as_str())).collect::<Vec<_>>(), [("overtake-attempts", "84")]);
        // a value beside "Top 5", in one piece or not, is never the 5
        for l in [vec![(100.0, 100.0, "Top 5"), (400.0, 100.0, "31")], vec![(100.0, 100.0, "Top 5 31")], vec![(100.0, 100.0, "Top 5"), (100.0, 130.0, "31")]] { let got = read("iracing", &l, &[]); assert_eq!(got.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect::<Vec<_>>(), [("top-fives", "31")], "{l:?}"); }
        // a table of one race says nothing about a career
        let race = [(100.0, 100.0, "Pos"), (200.0, 100.0, "Driver"), (500.0, 100.0, "Grid"), (600.0, 100.0, "Laps"), (700.0, 100.0, "Gap"), (100.0, 140.0, "1"), (200.0, 140.0, "Tom Arden"), (500.0, 140.0, "3"), (600.0, 140.0, "14"), (700.0, 140.0, "25:31.002"), (100.0, 180.0, "2"), (200.0, 180.0, "Ines Falk"), (500.0, 180.0, "1"), (600.0, 180.0, "14"), (700.0, 180.0, "+1.204"), (100.0, 220.0, "3"), (200.0, 220.0, "Ravi Moss"), (500.0, 220.0, "2"), (600.0, 220.0, "13"), (700.0, 220.0, "+1 lap")];
        assert_eq!(sure(&read("f1-24", &race, &[])), []);
    }

    #[test]
    fn misread_names_are_understood_and_misread_values_are_doubted() {
        // I for l and one wrong letter in the names, a guessed sign in a value, and a closer look that disagrees
        let got = read("assetto-corsa", &[(100.0, 100.0, "TotaI Raoes"), (800.0, 100.0, "1,284"), (100.0, 150.0, "Wins"), (800.0, 150.0, "9l"), (100.0, 200.0, "Podiums"), (800.0, 200.0, "312")], &[("312", "372")]);
        // in a short name one letter says too much for being certain
        assert_eq!(short(&got), [("races", "1284", false), ("wins", "91", false), ("podiums", "372", false)]);
    }

    #[test]
    fn a_closer_look_never_loses_a_percent_sign_or_half_a_name() {
        // seen as "40%", and from close up as "010"
        let got = read("test-drive-unlimited-solar-crown", &[(100.0, 100.0, "Win percentage"), (800.0, 100.0, "40%"), (100.0, 150.0, "Favorite radio station"), (800.0, 150.0, "CLASSIC ERA")], &[("40%", "010"), ("CLASSIC ERA", "ERA")]);
        assert_eq!(got.iter().map(|g| g.1.as_str()).collect::<Vec<_>>(), ["40", "CLASSIC ERA"]);
        // "RA" is no word of the name, so that look does contradict
        let got = read("test-drive-unlimited-solar-crown", &[(100.0, 150.0, "Favorite radio station"), (800.0, 150.0, "CLASSIC ERA")], &[("CLASSIC ERA", "ASSIC RA")]);
        assert!(got.iter().all(|g| g.2 < super::super::SURE), "{got:?}");
    }

    #[test]
    fn nothing_is_invented() {
        // names without values, sentences, and values that do not fit
        let empty = find(&Names::new(&registry().game("assetto-corsa").unwrap().statistics, &Learned::new()), &page(&[(100.0, 100.0, "Podiums"), (100.0, 200.0, "Laps"), (300.0, 200.0, "loading")]), (1920.0, 1080.0), &mut |_| vec![]);
        assert!(!empty.is_empty() && empty.iter().all(|f| f.value.is_none() && f.sure == 0), "{empty:?}");
        assert!(read("assetto-corsa", &[(100.0, 100.0, "Get more wins and podiums by driving clean 5")], &[]).is_empty());
        assert!(read("assetto-corsa", &[], &[]).is_empty());
        // "Races won" is not "Races"
        assert_eq!(short(&read("assetto-corsa", &[(100.0, 100.0, "Races won"), (400.0, 100.0, "12")], &[])), [("wins", "12", true)]);
    }

    #[test]
    fn two_letters_are_only_names_when_they_stand_alone() {
        let got = read("assetto-corsa-competizione", &[(100.0, 100.0, "SA"), (160.0, 100.0, "88"), (300.0, 100.0, "PC"), (360.0, 100.0, "41"), (100.0, 200.0, "for PC players"), (300.0, 200.0, "7")], &[]);
        assert_eq!(short(&got)[..2], [("safety", "88", true), ("pace", "41", true)]);
    }
}
