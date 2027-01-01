//! What the single laps of one race say about its drivers. The readers fill in the laps; here they become a few numbers for
//! each driver, and the laps are thrown away, because thousands of files are read in one go.
//!
//! Only clean laps count: not the first one, none that touches the pits, none the game calls invalid, and none that is far
//! slower than the driver's own usual lap (traffic after a spin, a yellow flag, damage). Medians are used throughout, so one
//! strange lap changes nothing.
use super::races::{Session, What};

/// One lap of one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lap {
    /// Which lap of the race it is for this car, from 1.
    pub n: u32,
    /// In seconds; nothing when the game has no valid time for it.
    pub time: Option<f64>,
    /// False when the game says it does not count, such as after cutting a corner.
    pub valid: bool,
    /// It ends or begins in the pits, as far as the file says so.
    pub pit: bool,
    /// The clock of the race when it was finished. The same clock for all cars.
    pub end: Option<f64>,
}

/// One driver in one race, worked out from the laps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Run {
    /// Clean laps.
    pub clean: u32,
    /// The usual clean lap in seconds, once there are a few.
    pub pace: Option<f64>,
    /// How much one clean lap differs from the next, in percent of a lap.
    pub spread: Option<f64>,
    /// Pace lost from the first to the last third of a long race, in percent. Below zero the driver became faster.
    pub fade: Option<f64>,
    /// Laps begun close behind a car of the same class, and how many of them ended ahead of it.
    pub chances: u32,
    pub passed: u32,
    /// Laps begun with a car of the same class close behind, and how many of them ended still ahead of it.
    pub pressed: u32,
    pub held: u32,
}

/// Slower than the usual lap by more than this is no racing lap. Motorsport uses the same 107 percent.
const SLOW: f64 = 1.07;
/// Faster than this share of the usual lap cannot be a whole lap.
const SHORT: f64 = 0.85;
/// So many clean laps are needed for a usual lap, for its spread, and for looking at the end of a race.
const FEW: (usize, usize, usize) = (3, 6, 9);
/// A race is long from this many seconds of clean laps on.
const LONG: f64 = 20.0 * 60.0;
/// Close enough to try to pass, in seconds at the line.
const CLOSE: f64 = 1.0;

pub fn median(mut v: Vec<f64>) -> Option<f64> {
    v.retain(|x| x.is_finite());
    if v.is_empty() { return None; }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    Some(if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 })
}

/// The laps that show how fast a driver was, by their place in the list.
fn clean(laps: &[Lap]) -> Vec<usize> {
    let fine = |i: usize| laps[i].n > 1 && laps[i].valid && !laps[i].pit && !(i > 0 && laps[i - 1].pit && laps[i - 1].n + 1 == laps[i].n);
    let usual: Vec<usize> = (0..laps.len()).filter(|i| laps[*i].time.is_some() && fine(*i)).collect();
    let time = |i: usize| laps[i].time.unwrap_or_default();
    let Some(m) = median(usual.iter().map(|i| time(*i)).collect()) else { return vec![] };
    usual.into_iter().filter(|i| (SHORT * m..=SLOW * m).contains(&time(*i))).collect()
}

fn run(laps: &[Lap], good: &[usize]) -> Run {
    let time = |i: &usize| laps[*i].time.unwrap_or_default();
    let mut r = Run { clean: good.len() as u32, ..Run::default() };
    if good.len() < FEW.0 { return r; }
    let Some(pace) = median(good.iter().map(time).collect()) else { return r };
    r.pace = Some(pace);
    // from one lap to the next, so that burning fuel, a drying track or worn tires do not count as uneven. For evenly spread
    // laps the middle difference is 0.954 times their standard deviation
    let steps: Vec<f64> = good.windows(2).filter(|w| laps[w[0]].n + 1 == laps[w[1]].n).map(|w| (time(&w[1]) - time(&w[0])).abs()).collect();
    if steps.len() + 1 >= FEW.1 { r.spread = median(steps).map(|d| d * 1.048 / pace * 100.0); }
    if good.len() >= FEW.2 && good.iter().map(time).sum::<f64>() >= LONG {
        let third = good.len() / 3;
        if let (Some(a), Some(b)) = (median(good[..third].iter().map(time).collect()), median(good[good.len() - third..].iter().map(time).collect())) { r.fade = Some((b - a) / a * 100.0); }
    }
    r
}

/// Works out what the laps of a session say and forgets them. Practice and qualifying only have best laps.
pub fn digest(s: &mut Session) {
    let lists: Vec<Vec<Lap>> = s.drivers.iter_mut().map(|d| { let mut l = std::mem::take(&mut d.list); l.sort_by_key(|l| l.n); l }).collect();
    if s.what != What::Race { return; }
    let good: Vec<Vec<usize>> = lists.iter().map(|l| clean(l)).collect();
    let mut runs: Vec<Option<Run>> = lists.iter().zip(&good).map(|(l, g)| (!l.is_empty()).then(|| run(l, g))).collect();
    // who crossed the line at the end of each lap, and when
    let last = lists.iter().flatten().map(|l| l.n).max().unwrap_or(0).min(5000);
    let at = |d: usize, n: u32| lists[d].binary_search_by_key(&n, |l| l.n).ok().map(|i| (i, lists[d][i]));
    // both cars have to drive the next lap normally: a car that spins or goes to the pits was not passed
    let next = |d: usize, n: u32| at(d, n).filter(|(i, _)| good[d].binary_search(i).is_ok()).and_then(|(_, l)| l.end);
    for n in 1..last {
        let mut line: Vec<(f64, usize)> = (0..lists.len()).filter_map(|d| at(d, n).filter(|(_, l)| !l.pit).and_then(|(_, l)| l.end).map(|e| (e, d))).collect();
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (t, behind)) in line.iter().enumerate().skip(1) {
            // the next car of the same class ahead
            let Some((u, ahead)) = line[..i].iter().rev().find(|(_, a)| s.drivers[*a].class == s.drivers[*behind].class) else { continue };
            if t - u > CLOSE { continue; }
            let (Some(a), Some(b)) = (next(*ahead, n + 1), next(*behind, n + 1)) else { continue };
            let passed = u32::from(b < a);
            if let Some(r) = &mut runs[*behind] { r.chances += 1; r.passed += passed; }
            if let Some(r) = &mut runs[*ahead] { r.pressed += 1; r.held += 1 - passed; }
        }
    }
    for (d, r) in s.drivers.iter_mut().zip(runs) { d.run = r; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::races::Driver;

    /// Laps with these times, the clock running from the start.
    fn laps(times: &[f64]) -> Vec<Lap> { let mut t = 0.0; times.iter().enumerate().map(|(i, x)| { t += x; Lap { n: i as u32 + 1, time: Some(*x), valid: true, pit: false, end: Some(t) } }).collect() }
    fn race(cars: &[(&str, Vec<Lap>)]) -> Session {
        let mut s = Session { what: What::Race, drivers: cars.iter().enumerate().map(|(i, (class, l))| Driver { id: i.to_string(), class: (*class).into(), list: l.clone(), ..Driver::default() }).collect(), ..Session::default() };
        digest(&mut s);
        s
    }
    fn of(l: Vec<Lap>) -> Run { race(&[("", l)]).drivers[0].run.unwrap() }

    #[test]
    fn only_clean_laps_make_the_usual_lap() {
        // first lap, a spin of 20 s, an invalid lap that was too fast, a stop with the lap out of the pits after it
        let mut l = laps(&[112.0, 100.4, 100.0, 120.0, 98.0, 100.2, 125.0, 118.0, 100.6, 100.1]);
        l[4].valid = false;
        l[6].pit = true;
        let r = of(l);
        assert_eq!((r.clean, r.pace), (5, Some(100.2)));
        // a stop the file does not name is found by its time
        assert_eq!(of(laps(&[112.0, 100.0, 100.0, 131.0, 100.0])).clean, 3);
        assert_eq!(of(laps(&[112.0, 100.0, 100.0])), Run { clean: 2, ..Run::default() });
        assert_eq!(of(vec![Lap { n: 1, ..Lap::default() }]), Run::default());
        assert_eq!(race(&[("", vec![])]).drivers[0].run, None);
    }

    #[test]
    fn a_trend_is_not_uneven() {
        // getting faster by 0.05 s each lap as the fuel burns: even driving
        let steady: Vec<f64> = (0..20).map(|i| 100.0 - 0.05 * f64::from(i)).collect();
        // one lap 1 s up, the next 1 s down
        let wild: Vec<f64> = (0..20).map(|i| 100.0 + f64::from(i % 2)).collect();
        let (a, b) = (of(laps(&steady)).spread.unwrap(), of(laps(&wild)).spread.unwrap());
        assert!((a - 0.0527).abs() < 0.001 && (b - 1.048 / 1.005).abs() < 0.01, "{a} {b}");
        assert_eq!(of(laps(&steady[..6])).spread, None, "five clean laps are too few");
    }

    #[test]
    fn the_end_of_a_long_race_is_compared_with_its_beginning() {
        let mut t = vec![110.0];
        t.extend([100.0; 5]); t.extend([100.5; 5]); t.extend([101.0; 5]);
        assert!((of(laps(&t)).fade.unwrap() - 1.0).abs() < 1e-9);
        // fifteen laps of a minute are no long race
        assert_eq!(of(laps(&t.iter().map(|t| t * 0.6).collect::<Vec<_>>())).fade, None);
    }

    #[test]
    fn a_pass_is_counted_for_both_and_only_when_both_drive_on() {
        // B is 0.5 s behind A for three laps, passes in the fourth, and A stays 0.6 s behind until the end
        let (a, b) = (laps(&[100.0, 100.0, 100.0, 100.0, 100.0, 100.0]), laps(&[100.5, 100.0, 100.0, 98.9, 100.0, 100.0]));
        let s = race(&[("GT3", a.clone()), ("GT3", b.clone())]);
        let (x, y) = (s.drivers[0].run.unwrap(), s.drivers[1].run.unwrap());
        assert_eq!((x.pressed, x.held, x.chances, x.passed), (3, 2, 2, 0));
        assert_eq!((y.chances, y.passed, y.pressed, y.held), (3, 1, 2, 2));
        // another class is no rival
        assert_eq!(race(&[("GT3", a.clone()), ("LMP2", b.clone())]).drivers[1].run.unwrap().chances, 0);
        // A goes to the pits instead: that is no pass
        let mut p = a;
        (p[3].time, p[3].pit) = (Some(125.0), true);
        for l in &mut p[3..] { l.end = l.end.map(|e| e + 25.0); }
        assert_eq!((race(&[("", p.clone()), ("", b.clone())]).drivers[1].run.unwrap().passed, race(&[("", p), ("", b)]).drivers[1].run.unwrap().chances), (0, 2));
    }
}
