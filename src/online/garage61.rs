//! Garage 61 (garage61.net): its public interface, version 1, with a personal token. Built from its description;
//! tested against a stand-in, not with a real account.
use super::{base, http, json, Part, Trouble};
use crate::{import::{known, Finding}, model::{games::Game, value::{Kind, Value}}};
use serde_json::Value as Json;
use std::collections::HashMap;

fn ask(key: &str, path: &str) -> Result<Json, Trouble> { json(&http::get(&format!("{}{path}", base("garage61", "https://garage61.net/api/v1")), &[("Authorization", &format!("Bearer {key}"))])?) }

fn text(v: &Json, k: &str) -> String { v[k].as_str().unwrap_or_default().trim().to_string() }

pub fn who(key: &str) -> Result<(String, String), Trouble> {
    let me = ask(key, "/me")?;
    let name = [text(&me, "nickName"), format!("{} {}", text(&me, "firstName"), text(&me, "lastName")).trim().to_string(), text(&me, "slug")].into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| "Garage 61 account".into());
    if let Some(p) = me["apiPermissions"].as_array() { if !p.iter().any(|p| p == "driving_data") { return Err(Trouble::Key("The key works, but it may not read driving data. Give it that right on Garage 61.".into())); } }
    Ok((name, text(&me, "slug")))
}

pub fn fetch(key: &str, game: &Game) -> Result<Part, Trouble> {
    let mut out = ratings(&ask(key, "/me/accounts")?, game);
    let now = crate::model::racer::today();
    let rows = ask(key, &format!("/me/statistics?start=2008-01-01T00%3A00%3A00Z&end={now}T23%3A59%3A59Z"))?;
    let rows = rows["drivingStatistics"].as_array().cloned().unwrap_or_default();
    // the lists of names are only a comfort; without them the rest still counts
    let names = |path: &str| ask(key, path).map(|v| v["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_i64()?, format!("{} {}", text(i, "name"), text(i, "variant")).trim().to_string()))).collect::<HashMap<_, _>>()).unwrap_or_default();
    let (cars, tracks) = if rows.is_empty() { Default::default() } else { (names("/cars"), names("/tracks")) };
    out.extend(driven(&rows, &cars, &tracks, game));
    let mut notes = vec!["Garage 61 only knows what was driven while its program was running, so laps and times can be lower than in iRacing.".to_string()];
    if out.is_empty() { notes.push("Garage 61 has no data for this account yet.".into()); }
    Ok((out, notes, None))
}

fn ratings(v: &Json, game: &Game) -> Vec<Finding> {
    let mut out = Vec::new();
    for a in v["items"].as_array().into_iter().flatten().filter(|a| text(a, "platform") == "iracing") {
        for r in a["ratings"].as_array().into_iter().flatten() {
            let Some(n) = r["rating"].as_f64() else { continue };
            let kind = text(r, "type").to_lowercase();
            let (stat, name) = if kind.contains("irating") { ("irating", "iRating") } else if kind.contains("safety") { ("safety", "Safety Rating") } else { continue };
            let category = text(r, "category");
            // a rating whose category is new still counts, under its own name
            out.push(known(game, &format!("{stat}-{}", category.to_lowercase().replace([' ', '_'], "-")), Value::Number(n), "").unwrap_or_else(|| Finding { label: format!("{name} {category}").trim().into(), kind: Kind::Number, value: Some(Value::Number(n)), sure: 100, ..Finding::default() }));
        }
    }
    out
}

fn driven(rows: &[Json], cars: &HashMap<i64, String>, tracks: &HashMap<i64, String>, game: &Game) -> Vec<Finding> {
    let sum = |k: &str| rows.iter().filter_map(|r| r[k].as_f64()).filter(|n| *n > 0.0).sum::<f64>();
    let mut out: Vec<Finding> = [("laps", "lapsDriven"), ("clean-laps", "cleanLapsDriven"), ("driving-time", "timeOnTrack")].iter().filter(|(_, k)| rows.iter().any(|r| r[*k].is_number())).filter_map(|(id, k)| known(game, id, Value::Number(sum(k).round()), "")).collect();
    for (id, k, names) in [("favourite-car", "car", cars), ("favourite-track", "track", tracks)] {
        let mut laps: HashMap<i64, f64> = HashMap::new();
        for r in rows { if let Some(i) = r[k].as_i64() { *laps.entry(i).or_default() += r["lapsDriven"].as_f64().unwrap_or(0.0); } }
        let most = laps.into_iter().filter(|(_, n)| *n > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        if let Some((name, n)) = most.and_then(|(i, n)| Some((names.get(&i)?, n))) { out.extend(known(game, id, Value::Text(name.clone()), &format!("{n} laps, most of all"))); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::games::registry;
    use serde_json::json;

    #[test]
    fn answers_are_understood() {
        let g = registry().game("iracing").unwrap();
        let accounts = json!({ "items": [{ "platform": "iracing", "ratings": [{ "category": "Sports Car", "type": "iRating", "rating": 2150 }, { "category": "Oval", "type": "safety rating", "rating": 3.42 }, { "category": "Road", "type": "iRating", "rating": 1800 }, { "category": "Oval", "type": "something new", "rating": 1 }, { "category": "Oval", "type": "iRating", "rating": null }] }, { "platform": "other", "ratings": [{ "category": "Oval", "type": "iRating", "rating": 9 }] }] });
        let f = ratings(&accounts, g);
        assert_eq!(f.iter().map(|f| (f.stat.as_deref().unwrap_or(&f.label), f.value.clone().unwrap())).collect::<Vec<_>>(), [("irating-sports-car", Value::Number(2150.0)), ("safety-oval", Value::Number(3.42)), ("iRating Road", Value::Number(1800.0))]);
        let row = |car: i64, laps: f64| json!({ "day": "2026-01-10", "car": car, "track": 12, "sessionType": 3, "events": 1, "timeOnTrack": 100.4, "lapsDriven": laps, "cleanLapsDriven": laps - 1.0 });
        let f = driven(&[row(3, 25.0), row(4, 10.0), row(4, 20.0)], &[(3, "GT3".to_string()), (4, "Formula".into())].into(), &HashMap::new(), g);
        assert_eq!(f.iter().map(|f| (f.stat.as_deref().unwrap(), f.value.clone().unwrap())).collect::<Vec<_>>(), [("laps", Value::Number(55.0)), ("clean-laps", Value::Number(52.0)), ("driving-time", Value::Number(301.0)), ("favourite-car", Value::Text("Formula".into()))]);
        // neither a missing answer nor no rows at all is "zero laps"
        assert_eq!(driven(&[json!({ "day": "2026-01-10", "lapsDriven": 5 })], &HashMap::new(), &HashMap::new(), g).len(), 1);
        assert!(driven(&[], &HashMap::new(), &HashMap::new(), g).is_empty() && ratings(&json!({}), g).is_empty());
    }
}
