//! Writing pictures and the print file. The person chooses the place first; then the interface draws, and sends one side at a time.
use super::{cancelled, file_name, read, with_ending, Api, Desktop, Reply, Target};
use crate::{pdf::{document, Print, Side}, storage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub(super) struct Export { name: String, sides: usize }

/// What is being exported, between the choice of the file and the arrival of its pictures.
#[derive(Default)]
pub(super) struct Planned { file: PathBuf, title: String, print: Option<Print>, sides: [Option<Side>; 2] }

const PRINT: &str = "print.json";

pub(super) fn print_settings() -> Print { storage::read_settings(PRINT, false, |t| serde_json::from_str(t).ok()).unwrap_or_default() }

impl<D: Desktop> Api<D> {
    pub(super) fn keep_print(&self, body: &[u8]) -> Result<Value, String> {
        let p: Print = read(body)?;
        // two quick changes must not write the file at the same moment
        let _one = self.planned();
        let kept = serde_json::to_string_pretty(&p).is_ok_and(|t| storage::write_settings(PRINT, &t));
        if kept { Ok(json!(p)) } else { Err("The print settings could not be remembered.".into()) }
    }

    /// One side becomes a PNG, both sides become one PDF.
    pub(super) fn plan_export(&self, e: &Export) -> Value {
        let folder = self.session().file.as_ref().and_then(|f| f.parent().map(Path::to_path_buf)).unwrap_or_default();
        let (kind, end) = if e.sides < 2 { (Target::Picture, "png") } else { (Target::Print, "pdf") };
        let Some(path) = self.choose(|d| d.choose_target(kind, &folder.join(format!("{}.{end}", file_name(&e.name, "DriverCard"))))) else { return cancelled() };
        let path = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(end)) { path } else {
            // Windows asked about the name that was typed, not about this one
            let path = with_ending(&path, &format!(".{end}"));
            if path.exists() && !self.desktop.confirm(&format!("{} is already in this folder. Replace it?", super::name(&path))) { return cancelled(); }
            path
        };
        let print = (e.sides > 1).then(print_settings);
        let v = json!({ "files": [path], "print": print });
        *self.planned() = Some(Planned { file: path, title: e.name.trim().to_string(), print, sides: [None, None] });
        v
    }

    pub(super) fn write_export(&self, n: &str, png: &[u8]) -> Reply {
        let Some(side) = n.parse::<usize>().ok().filter(|n| *n < 2) else { return Reply::error(404, "unknown side") };
        let mut planned = self.planned();
        let Some(plan) = planned.as_mut() else { return Reply::error(404, "no file was chosen for this picture") };
        let done = match plan.print {
            None if !png.starts_with(b"\x89PNG") => Err("the picture could not be drawn".to_string()),
            None => storage::write_safely(&plan.file, &for_print(png)),
            Some(how) => Side::from_png(png).and_then(|s| {
                plan.sides[side] = Some(s);
                if plan.sides.iter().any(Option::is_none) { return Ok(()); }
                let [Some(front), Some(back)] = std::mem::take(&mut plan.sides) else { return Ok(()) };
                storage::write_safely(&plan.file, &document(&plan.title, &[front, back], &how)?)
            }),
        };
        match done { Ok(()) => Reply::json(&json!({})), Err(e) => { *planned = None; Reply::error(422, &format!("The card was not exported: {e}.")) } }
    }
}

/// Dots per metre at 600 dots per inch: the Trading Card then prints at its real 2.5 x 3.5 inches.
const DENSITY: u32 = 23_622;

/// Adds the print size to a PNG, right after its header.
fn for_print(png: &[u8]) -> Vec<u8> {
    const HEADER: usize = 33;
    if png.len() < HEADER || png[HEADER..].windows(4).take(5).any(|w| w == b"pHYs") { return png.to_vec(); }
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(DENSITY.to_be_bytes());
    chunk.extend(DENSITY.to_be_bytes());
    chunk.push(1);
    let check = !chunk.iter().fold(!0_u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    [&png[..HEADER], &(chunk.len() as u32 - 4).to_be_bytes(), &chunk, &check.to_be_bytes(), &png[HEADER..]].concat()
}
