//! The print file: both sides of the Trading Card in one PDF, at their real size of 2.5 x 3.5 inches.
//! A PNG already holds its picture in a form PDF knows, so the drawn sides go in untouched: no loss, and no extra library.
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// The finished card in points (72 to the inch), and what is added around it.
const CARD: (f64, f64) = (180.0, 252.0);
const BLEED: f64 = 9.0;
/// Room for crop marks on each side. They start outside the bleed.
const MARKS: f64 = 24.0;
/// Fewest dots per inch that are accepted.
pub const DOTS: f64 = 300.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper { /** The page is the card. */ #[default] Card, Letter, A4 }

/// The edge the paper is turned over when both sides are printed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flip { #[default] Long, Short }

/// How the card is laid out for printing. The defaults are what most people and print shops need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Print {
    pub paper: Paper,
    /// Front and back beside each other on a single page, in place of two pages.
    pub together: bool,
    /// An eighth of an inch more picture around the card, so that a cut that is slightly off shows no white line.
    pub bleed: bool,
    pub marks: bool,
    pub flip: Flip,
}

/// One drawn side.
#[derive(Debug)]
pub struct Side { w: u32, h: u32, data: Vec<u8> }

impl Side {
    /// Takes the picture out of a PNG with plain red, green and blue, which is what the interface draws.
    pub fn from_png(png: &[u8]) -> Result<Self, String> {
        const BAD: &str = "the picture of the card could not be used";
        let mut rest = png.strip_prefix(b"\x89PNG\r\n\x1a\n").ok_or(BAD)?;
        let (mut side, mut form) = (Side { w: 0, h: 0, data: vec![] }, [0; 5]);
        while rest.len() >= 12 {
            let n = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
            let (kind, body) = (&rest[4..8], rest.get(8..8 + n).ok_or(BAD)?);
            match kind {
                b"IHDR" if n == 13 => { let at = |i: usize| u32::from_be_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]]); (side.w, side.h) = (at(0), at(4)); form.copy_from_slice(&body[8..13]); }
                b"IDAT" => side.data.extend_from_slice(body),
                b"IEND" => break,
                _ => {}
            }
            rest = rest.get(12 + n..).ok_or(BAD)?;
        }
        if side.w == 0 || side.h == 0 || side.data.is_empty() || form != [8, 2, 0, 0, 0] { return Err(BAD.into()); }
        Ok(side)
    }
}

impl Print {
    /// Space between the edge of the card and the edge of a page that is only as large as needed.
    fn room(&self) -> f64 { if self.marks { MARKS } else if self.bleed { BLEED } else { 0.0 } }
    fn gap(&self) -> f64 { 2.0 * self.room() }
    fn extra(&self) -> f64 { if self.bleed { BLEED } else { 0.0 } }

    /// Size of a page in points.
    pub fn page(&self) -> (f64, f64) {
        match self.paper {
            Paper::Card => (if self.together { 2.0 * CARD.0 + self.gap() } else { CARD.0 } + 2.0 * self.room(), CARD.1 + 2.0 * self.room()),
            Paper::Letter => (612.0, 792.0),
            Paper::A4 => (595.276, 841.89),
        }
    }

    /// For each page the sides on it: which, where its lower left corner is, and whether it stands on its head.
    fn places(&self) -> Vec<Vec<(usize, f64, f64, bool)>> {
        let (w, h) = self.page();
        let y = (h - CARD.1) / 2.0;
        if self.together {
            let x = (w - 2.0 * CARD.0 - self.gap()) / 2.0;
            return vec![vec![(0, x, y, false), (1, x + CARD.0 + self.gap(), y, false)]];
        }
        let x = (w - CARD.0) / 2.0;
        // turned over the short edge, an upright back would come out upside down
        vec![vec![(0, x, y, false)], vec![(1, x, y, self.flip == Flip::Short)]]
    }
}

fn marks(out: &mut String, x: f64, y: f64) {
    let (from, to) = (BLEED + 1.5, MARKS - 1.5);
    out.push_str("0 G 0.25 w\n");
    for (cx, dx) in [(x, -1.0), (x + CARD.0, 1.0)] {
        for (cy, dy) in [(y, -1.0), (y + CARD.1, 1.0)] {
            let _ = writeln!(out, "{:.3} {cy:.3} m {:.3} {cy:.3} l S {cx:.3} {:.3} m {cx:.3} {:.3} l S", cx + dx * from, cx + dx * to, cy + dy * from, cy + dy * to);
        }
    }
}

/// The whole file. `sides` are the front and the back.
pub fn document(title: &str, sides: &[Side; 2], how: &Print) -> Result<Vec<u8>, String> {
    let (aw, ah) = (CARD.0 + 2.0 * how.extra(), CARD.1 + 2.0 * how.extra());
    for s in sides {
        let dots = f64::from(s.w) / aw * 72.0;
        if (dots * ah / 72.0 - f64::from(s.h)).abs() > 1.0 { return Err("a side of the card was drawn in the wrong shape".into()); }
        if dots < DOTS - 0.5 { return Err("a side of the card was drawn too small".into()); }
    }
    let places = how.places();
    let (pw, ph) = how.page();
    let mut objects: Vec<Vec<u8>> = Vec::new();
    // 1 catalog, 2 list of pages, 3 about, 4 front, 5 back, then a page and its contents each
    let kids: Vec<String> = (0..places.len()).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
    let duplex = if how.together { String::new() } else { format!(" /Duplex /DuplexFlip{}Edge", if how.flip == Flip::Short { "Short" } else { "Long" }) };
    objects.push(format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None /DisplayDocTitle true{duplex} >> >>").into_bytes());
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), kids.len()).into_bytes());
    let title: String = title.encode_utf16().fold("FEFF".into(), |mut s, u| { let _ = write!(s, "{u:04X}"); s });
    objects.push(format!("<< /Title <{title}> /Creator (StatRacers {v}) /Producer (StatRacers {v}) >>", v = env!("CARGO_PKG_VERSION")).into_bytes());
    for s in sides {
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {w} >> /Length {} >>\nstream\n", s.h, s.data.len(), w = s.w).into_bytes();
        o.extend_from_slice(&s.data);
        o.extend_from_slice(b"\nendstream");
        objects.push(o);
    }
    for (i, page) in places.iter().enumerate() {
        let mut draw = String::new();
        for &(side, x, y, turned) in page {
            let (x0, y0) = (x - how.extra(), y - how.extra());
            let name = if side == 0 { "Front" } else { "Back" };
            let _ = if turned { writeln!(draw, "q {:.3} 0 0 {:.3} {:.3} {:.3} cm /{name} Do Q", -aw, -ah, x0 + aw, y0 + ah) } else { writeln!(draw, "q {aw:.3} 0 0 {ah:.3} {x0:.3} {y0:.3} cm /{name} Do Q") };
        }
        if how.marks { for &(_, x, y, _) in page { marks(&mut draw, x, y); } }
        let boxes = match page[..] {
            [(_, x, y, _)] => { let e = how.extra(); format!(" /TrimBox [{x:.3} {y:.3} {:.3} {:.3}] /BleedBox [{:.3} {:.3} {:.3} {:.3}]", x + CARD.0, y + CARD.1, x - e, y - e, x + CARD.0 + e, y + CARD.1 + e) }
            _ => String::new(),
        };
        let pictures: String = page.iter().map(|p| if p.0 == 0 { "/Front 4 0 R " } else { "/Back 5 0 R " }).collect();
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.3} {ph:.3}]{boxes} /Resources << /XObject << {pictures}>> >> /Contents {} 0 R >>", 7 + 2 * i).into_bytes());
        objects.push(format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).into_bytes());
    }
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut starts = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let (table, n) = (out.len(), objects.len() + 1);
    out.extend(format!("xref\n0 {n}\n0000000000 65535 f \n").bytes());
    for s in starts { out.extend(format!("{s:010} 00000 n \n").bytes()); }
    out.extend(format!("trailer\n<< /Size {n} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{table}\n%%EOF\n").bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> { [&(body.len() as u32).to_be_bytes()[..], kind, body, &[0; 4]].concat() }
    fn png(w: u32, h: u32, form: [u8; 5]) -> Vec<u8> { [b"\x89PNG\r\n\x1a\n".to_vec(), chunk(b"IHDR", &[&w.to_be_bytes()[..], &h.to_be_bytes(), &form].concat()), chunk(b"IDAT", b"abc"), chunk(b"tEXt", b"x"), chunk(b"IDAT", b"def"), chunk(b"IEND", b"")].concat() }
    fn sides(w: u32, h: u32) -> [Side; 2] { [0, 1].map(|_| Side::from_png(&png(w, h, [8, 2, 0, 0, 0])).unwrap()) }
    const PLAIN: Print = Print { paper: Paper::Card, together: false, bleed: false, marks: false, flip: Flip::Long };

    #[test]
    fn two_pages_of_the_real_size() {
        let d = document("Zoë", &sides(1500, 2100), &PLAIN).unwrap();
        let t = String::from_utf8_lossy(&d);
        assert_eq!(t.matches("/MediaBox [0 0 180.000 252.000]").count(), 2);
        assert_eq!((t.matches("/Type /Page ").count(), t.matches("/Count 2").count(), t.matches("abcdef").count()), (2, 1, 2));
        assert!(t.find("/Front Do").unwrap() < t.find("/Back Do").unwrap() && t.contains("q 180.000 0 0 252.000 0.000 0.000 cm /Front Do Q"));
        assert!(t.contains("/Title <FEFF005A006F00EB>") && t.contains("/PrintScaling /None"));
        // every object really starts where the table says
        let table: usize = t.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let list = std::str::from_utf8(&d[table..]).unwrap();
        for (i, l) in list.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() { let at: usize = l[..10].parse().unwrap(); assert!(d[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes())); }
    }

    #[test]
    fn layouts_keep_the_card_at_its_size() {
        for paper in [Paper::Card, Paper::Letter, Paper::A4] {
            for i in 0..16 {
                let how = Print { paper, together: i & 1 > 0, bleed: i & 2 > 0, marks: i & 4 > 0, flip: if i & 8 > 0 { Flip::Short } else { Flip::Long } };
                let (w, h) = how.page();
                let around = how.room();
                let pages = how.places();
                assert_eq!(pages.len(), if how.together { 1 } else { 2 });
                for (side, x, y, turned) in pages.into_iter().flatten() {
                    assert!(x >= around - 0.001 && y >= around - 0.001 && x + CARD.0 + around <= w + 0.001 && y + CARD.1 + around <= h + 0.001, "{how:?}");
                    assert_eq!(turned, side == 1 && !how.together && how.flip == Flip::Short);
                }
                let art = if how.bleed { sides(1650, 2250) } else { sides(1500, 2100) };
                let t = document("", &art, &how).unwrap();
                assert_eq!(String::from_utf8_lossy(&t).contains(" l S"), how.marks);
            }
        }
    }

    #[test]
    fn wrong_pictures_are_refused() {
        for bad in [&b""[..], b"\x89PNG\r\n\x1a\n", b"%PDF", &png(10, 10, [8, 6, 0, 0, 0]), &png(10, 10, [16, 2, 0, 0, 0]), &png(10, 10, [8, 2, 0, 0, 1]), &png(0, 10, [8, 2, 0, 0, 0]), &png(9, 9, [8, 2, 0, 0, 0])[..40]] { assert!(Side::from_png(bad).is_err()); }
        assert!(document("", &sides(1500, 2000), &PLAIN).unwrap_err().contains("shape"));
        assert!(document("", &sides(500, 700), &PLAIN).unwrap_err().contains("small"));
        assert!(document("", &sides(1500, 2100), &Print { bleed: true, ..PLAIN }).is_err());
        assert!(document("", &sides(750, 1050), &PLAIN).is_ok());
    }
}
