//! New versions of StatRacers and bug reports. The list of releases is public: asking for it needs no account and sends nothing
//! about the person. Nothing is downloaded or replaced here; the pages open in the person's own browser.
use super::{base, http, Trouble};
use crate::{storage::clock, version::{self, Version}};
use serde::Deserialize;
use serde_json::Value;

pub const HOME: &str = "https://github.com/Ekouh/StatRacers";
/// Release notes longer than this are cut; the whole text is on the page.
const NOTES: usize = 6000;
/// Windows hands no longer address than about 2080 letters to a browser.
const LONGEST: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release { pub version: Version, pub tag: String, /** 2027-01-10 */ pub date: String, pub notes: String }

/// Why nothing is known, in words for the person. `until`: when GitHub answers again, in seconds since 1970.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem { pub text: String, pub until: Option<u64> }

fn problem(text: &str) -> Problem { Problem { text: text.into(), until: None } }

/// The newest finished release, or nothing when there is none yet. `now` in seconds since 1970.
pub fn newest(now: u64) -> Result<Option<Release>, Problem> {
    let address = format!("{}/repos/Ekouh/StatRacers/releases?per_page=30", base("github", "https://api.github.com"));
    match http::get_within(&address, &[], 15) { Ok(a) => understand(&a, now), Err(t) => Err(problem(&match t { Trouble::Offline(t) => t.replacen("It ", "GitHub ", 1), t => t.text().into() })) }
}

fn understand(a: &http::Answer, now: u64) -> Result<Option<Release>, Problem> {
    match (a.status, a.wait) {
        (200, _) => {}
        (403 | 429, Some(w)) => return Err(Problem { text: "GitHub answers only a limited number of requests an hour from one internet address, and this limit is reached.".into(), until: Some(now + u64::from(w)) }),
        (403 | 429, None) => return Err(problem("GitHub does not want to answer right now. Try again in an hour.")),
        (404, _) => return Err(problem("GitHub did not find the page with the releases.")),
        (500..=599, _) => return Err(problem("GitHub has a problem of its own. Try again later.")),
        (s, _) => return Err(problem(&format!("GitHub gave an answer that StatRacers does not understand ({s})."))),
    }
    let list: Vec<Value> = serde_json::from_str(&a.text).map_err(|_| problem("GitHub gave an answer that StatRacers does not understand."))?;
    choose(list)
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Listed { tag_name: Option<String>, name: Option<String>, body: Option<String>, published_at: Option<String>, draft: bool, prerelease: bool }

/// The release with the highest version. Tag and name do not always agree ("2.0" and "v2.0.1"), so the higher of the two counts.
fn choose(list: Vec<Value>) -> Result<Option<Release>, Problem> {
    let all = list.len();
    let read: Vec<Listed> = list.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    if all > 0 && read.is_empty() { return Err(problem("GitHub gave an answer that StatRacers does not understand.")); }
    let finished: Vec<Listed> = read.into_iter().filter(|r| !r.draft && !r.prerelease).collect();
    let some = !finished.is_empty();
    let mut unfinished = false;
    let mut best: Option<Release> = None;
    for r in finished {
        let named: Vec<(Version, bool)> = [&r.tag_name, &r.name].into_iter().flatten().filter_map(|t| version::read(t)).collect();
        if named.iter().any(|n| n.1) { unfinished = true; continue; }
        let Some(version) = named.iter().map(|n| n.0).max() else { continue };
        // of two with the same number the first is the newer one
        if best.as_ref().is_some_and(|b| b.version >= version) { continue; }
        let date = r.published_at.as_deref().and_then(clock::read).map(clock::day_of).unwrap_or_default();
        best = Some(Release { version, tag: r.tag_name.unwrap_or_default(), date, notes: plain(&r.body.unwrap_or_default()) });
    }
    if best.is_none() && some && !unfinished { return Err(problem("The releases on GitHub have no version number that StatRacers understands.")); }
    Ok(best)
}

/// Release notes as plain text. They are written in Markdown, whose signs would only disturb here.
fn plain(notes: &str) -> String {
    let mut text = String::new();
    // remarks that GitHub does not show either
    let mut rest = notes;
    while let Some((before, hidden)) = rest.split_once("<!--") { text += before; rest = hidden.split_once("-->").map_or("", |(_, after)| after); }
    text += rest;
    let mut out: Vec<String> = vec![];
    for line in text.lines() {
        let line: String = line.replace('\t', " ").chars().filter(|c| !c.is_control() && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c)).collect();
        let body = line.trim();
        if body.starts_with("![") || body.starts_with("<img") || body.starts_with("```") { continue; }
        let title = body.starts_with('#');
        let point = ["- ", "* ", "+ "].iter().find_map(|p| body.strip_prefix(p));
        let words = links(point.unwrap_or(body.trim_start_matches('#').trim_start())).replace("**", "").replace("__", "").replace('`', "");
        if title && out.last().is_some_and(|l| !l.is_empty()) { out.push(String::new()); }
        // never two empty lines in a row
        if words.is_empty() && out.last().is_none_or(String::is_empty) { continue; }
        out.push(if point.is_some() { format!("• {words}") } else { words });
    }
    let whole = out.join("\n").trim().to_string();
    if whole.chars().count() <= NOTES { return whole; }
    format!("{}…\n\nThe whole text is on the release page.", whole.chars().take(NOTES).collect::<String>().trim_end())
}

/// "[name](address)" becomes "name".
fn links(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(at) = rest.find("](") {
        let (Some(open), Some(end)) = (rest[..at].rfind('['), rest[at..].find(')')) else { break };
        out += &rest[..open];
        out += &rest[open + 1..at];
        rest = &rest[at + end + 1..];
    }
    out + rest
}

/// The page of a release. The tag comes from the internet, so it can only ever be the last part of our own address.
pub fn release_page(tag: &str) -> String { if tag.is_empty() || tag.len() > 200 { format!("{HOME}/releases") } else { format!("{HOME}/releases/tag/{}", http::escape(tag)) } }

/// The page for a new report with title and text filled in, or nothing when that makes the address too long.
pub fn report_page(title: &str, body: &str) -> Option<String> {
    let part = |s: &str| http::escape(s).replace("%20", "+");
    let page = format!("{HOME}/issues/new?title={}&body={}", part(title), part(body));
    (page.len() <= LONGEST).then_some(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(status: u16, wait: Option<u32>, text: &str) -> http::Answer { http::Answer { status, text: text.into(), wait } }
    fn found(list: Value) -> Result<Option<String>, Problem> { choose(list.as_array().unwrap().clone()).map(|r| r.map(|r| version::write(r.version))) }

    #[test]
    fn the_highest_finished_version_counts() {
        let release = |tag: &str, name: &str| json!({ "tag_name": tag, "name": name, "draft": false, "prerelease": false });
        // as it is on GitHub today
        assert_eq!(found(json!([release("2.0", "v2.0.1")])), Ok(Some("2.0.1".into())));
        assert_eq!(found(json!([release("v2.2.9", "Small fixes"), release("2.2.10", ""), release("v2.3", "2.3.0 beta")])), Ok(Some("2.2.10".into())));
        let mut draft = release("9.0", "9.0"); draft["draft"] = true.into();
        let mut early = release("8.0", "8.0"); early["prerelease"] = true.into();
        assert_eq!(found(json!([draft, early, release("2.2.6", "")])), Ok(Some("2.2.6".into())));
        assert_eq!((found(json!([draft, early])), found(json!([]))), (Ok(None), Ok(None)));
        // names nobody can read, empty ones, and one entry that is no release at all
        assert!(found(json!([release("latest", "New!")])).unwrap_err().text.contains("no version number"));
        assert_eq!(found(json!([{ "tag_name": null, "name": null }, 5, release("latest", ""), release("v2.2.7", "")])), Ok(Some("2.2.7".into())));
        assert!(found(json!([1, 2])).is_err());
        let two = choose(vec![json!({ "tag_name": "v3", "body": "first" }), json!({ "tag_name": "3.0.0", "body": "second" })]).unwrap().unwrap();
        assert_eq!((two.tag.as_str(), two.notes.as_str(), two.date.as_str()), ("v3", "first", ""));
    }

    #[test]
    fn every_other_answer_is_put_in_words() {
        assert_eq!(understand(&answer(403, Some(600), "{}"), 1000).unwrap_err().until, Some(1600));
        for (a, words) in [(answer(403, None, ""), "right now"), (answer(429, Some(5), ""), "limited number"), (answer(500, None, ""), "problem of its own"), (answer(404, None, ""), "did not find"), (answer(301, None, ""), "301"), (answer(200, None, "<html>"), "does not understand"), (answer(200, None, "{\"message\":\"hi\"}"), "does not understand"), (answer(200, None, ""), "does not understand")] {
            assert!(understand(&a, 0).unwrap_err().text.contains(words), "{} {}", a.status, a.text);
        }
    }

    #[test]
    fn release_notes_become_plain_text() {
        let notes = "<!-- for us -->\r\n## What is **new**\r\n\r\n\r\n- [Linked Accounts](https://evil.example/x)\r\n* `Glow` moves\r\n![shot](https://x/y.png)\r\nBye \u{202e}now\u{7}<script>alert(1)</script>\r\n### More\r\n1. One [broken](link";
        assert_eq!(plain(notes), "What is new\n\n• Linked Accounts\n• Glow moves\nBye now<script>alert(1)</script>\n\nMore\n1. One [broken](link");
        let long = plain(&"ä".repeat(NOTES + 500));
        assert!(long.chars().count() < NOTES + 60 && long.ends_with("release page."));
        assert_eq!((plain(""), plain("<!-- open")), (String::new(), String::new()));
    }

    #[test]
    fn addresses_never_leave_the_project() {
        assert_eq!(release_page("v2.3.0"), "https://github.com/Ekouh/StatRacers/releases/tag/v2.3.0");
        assert_eq!(release_page("../../../evil?x=\"&calc"), "https://github.com/Ekouh/StatRacers/releases/tag/..%2F..%2F..%2Fevil%3Fx%3D%22%26calc");
        assert_eq!((release_page(""), release_page(&"9".repeat(300))), (format!("{HOME}/releases"), format!("{HOME}/releases")));
        assert_eq!(report_page("It stops & starts", "One\nTwo #3 + \"x\"").unwrap(), "https://github.com/Ekouh/StatRacers/issues/new?title=It+stops+%26+starts&body=One%0ATwo+%233+%2B+%22x%22");
        assert_eq!(report_page("x", &"ä".repeat(400)), None);
    }
}
