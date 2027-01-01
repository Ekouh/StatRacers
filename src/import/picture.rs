//! Reads words from pictures with the text recognition that is part of Windows. Everything happens on this PC.
use super::{labels::{self, Rect, Word}, Finding};
use crate::model::normal::Names;

/// Whether this PC can read text from pictures. Some Windows installations have the part removed.
pub fn ready() -> bool { reading::engine().is_some() }

/// The picture as it may be sent to a service: a plain JPEG of a sensible size. Nothing that tools or phones wrote into the
/// file, such as names or places, is left in it.
pub fn for_sending(bytes: &[u8]) -> Result<Vec<u8>, String> { reading::Picture::open(bytes)?.jpeg(2576.0) }

/// Everything found in one picture. `bytes` is the picture file as it is.
pub fn read(bytes: &[u8], known: &Names) -> Result<Vec<Finding>, String> {
    let p = reading::Picture::open(bytes)?;
    Ok(labels::find(known, &all_words(&p)?, p.size(), &mut |r| p.look(r)))
}

/// Every word of a picture with its place, for finding out why something was read wrongly.
pub fn words(bytes: &[u8]) -> Result<Vec<Word>, String> { all_words(&reading::Picture::open(bytes)?) }

fn all_words(p: &reading::Picture) -> Result<Vec<Word>, String> {
    let mut words = p.words()?;
    // small or thin letters are often only seen when the picture is enlarged, dark on light
    for w in p.closer()? { if !words.iter().any(|o| covers(&o.at, &w.at)) { words.push(w); } }
    Ok(words)
}

/// Whether two boxes are the same spot.
fn covers(a: &Rect, b: &Rect) -> bool {
    let (w, h) = (a.x1.min(b.x1) - a.x0.max(b.x0), a.y1.min(b.y1) - a.y0.max(b.y0));
    w > 0.0 && h > 0.0 && w * h > 0.3 * (a.w() * a.h()).min(b.w() * b.h())
}

#[cfg(windows)]
mod reading {
    use super::{Rect, Word};
    use windows::{core::{Result as Win, HSTRING}, Globalization::Language, Graphics::Imaging::{BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap}, Media::Ocr::OcrEngine, Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream}};

    /// Game statistics are mostly shown in English; otherwise the languages of this Windows are used.
    pub fn engine() -> Option<OcrEngine> {
        Language::CreateLanguage(&HSTRING::from("en-US")).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages()).ok()
    }

    /// An area as written and not written.
    struct Marks { on: Vec<bool>, usual: i32, w: usize, h: usize, x0: f32, y0: f32, by: f32 }

    impl Marks {
        fn at(&self, x: usize, y: usize) -> bool { self.on.get(y * self.w + x).copied().unwrap_or(false) }
        /// First and last row (exclusive) with something in these columns.
        fn rows(&self, a: usize, b: usize) -> Option<(usize, usize)> { let on = |y: &usize| (a..b).any(|x| self.at(x, *y)); Some(((0..self.h).find(on)?, (0..self.h).rev().find(on)? + 1)) }
        /// The signs, one after the other.
        fn columns(&self) -> Vec<(usize, usize)> {
            let (mut out, mut start) = (Vec::new(), None);
            for x in 0..=self.w { let on = x < self.w && (0..self.h).any(|y| self.at(x, y)); match (on, start) { (true, None) => start = Some(x), (false, Some(s)) => { out.push((s, x)); start = None; } _ => {} } }
            out
        }
        /// The row most signs end at: the line they stand on.
        fn digits_end(&self) -> usize { let mut e: Vec<usize> = self.columns().iter().filter_map(|(a, b)| self.rows(*a, *b).map(|r| r.1)).collect(); e.sort_unstable(); e.get(e.len() / 2).copied().unwrap_or(self.h) }
        fn two_dots(&self, a: usize, b: usize, top: usize, bottom: usize) -> bool {
            let on: Vec<bool> = (top..bottom).map(|y| (a..b).any(|x| self.at(x, y))).collect();
            let gap = on.iter().filter(|o| !**o).count();
            gap * 4 > on.len() && on.windows(2).filter(|p| p[0] != p[1]).count() == 2
        }
        /// The written part of these columns, in the picture's own pixels.
        fn place(&self, a: usize, b: usize) -> Option<Rect> {
            let on = |x: &usize| (0..self.h).any(|y| self.at(*x, y));
            let (x0, x1) = ((a..b).find(on)?, (a..b).rev().find(on)? + 1);
            let (y0, y1) = self.rows(a, b)?;
            Some(Rect { x0: self.x0 + x0 as f32 / self.by, y0: self.y0 + y0 as f32 / self.by, x1: self.x0 + x1 as f32 / self.by, y1: self.y0 + y1 as f32 / self.by })
        }
    }

    pub struct Picture { decoder: BitmapDecoder, engine: OcrEngine, w: u32, h: u32, most: u32 }

    impl Picture {
        pub fn open(bytes: &[u8]) -> Result<Self, String> {
            let engine = engine().ok_or("Windows on this PC has no text recognition. Values can still be typed.")?;
            let open = || -> Win<(BitmapDecoder, u32, u32)> {
                let s = InMemoryRandomAccessStream::new()?;
                let w = DataWriter::CreateDataWriter(&s)?;
                w.WriteBytes(bytes)?;
                w.StoreAsync()?.join()?;
                w.DetachStream()?;
                s.Seek(0)?;
                let d = BitmapDecoder::CreateAsync(&s)?.join()?;
                let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
                Ok((d, w, h))
            };
            let (decoder, w, h) = open().map_err(|_| "Windows cannot open this picture")?;
            if w < 40 || h < 40 { return Err("the picture is too small to read".into()); }
            Ok(Self { decoder, engine, w, h, most: OcrEngine::MaxImageDimension().unwrap_or(2600).min(10_000) })
        }

        pub fn size(&self) -> (f32, f32) { (self.w as f32, self.h as f32) }

        /// Encoded anew, with its longer side at most `most` pixels.
        pub fn jpeg(&self, most: f32) -> Result<Vec<u8>, String> {
            let run = || -> Win<Vec<u8>> {
                let b = self.part((0, 0, self.w, self.h), (most / self.w.max(self.h) as f32).min(1.0), false)?;
                let s = InMemoryRandomAccessStream::new()?;
                let e = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId()?, &s)?.join()?;
                e.SetSoftwareBitmap(&b)?;
                e.FlushAsync()?.join()?;
                let n = s.Size()? as u32;
                let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
                r.LoadAsync(n)?.join()?;
                let mut out = vec![0; n as usize];
                r.ReadBytes(&mut out)?;
                Ok(out)
            };
            run().map_err(|_| "Windows could not prepare the picture".into())
        }

        /// Where something is written in an area, `by` times enlarged: true for every pixel that differs from the colour most of it has.
        fn marks(&self, r: Rect, by: f32) -> Option<Marks> {
            let (x0, y0, x1, y1) = (r.x0.max(0.0) as u32, r.y0.max(0.0) as u32, (r.x1.max(0.0) as u32).min(self.w), (r.y1.max(0.0) as u32).min(self.h));
            if x1 < x0 + 4 || y1 < y0 + 4 { return None; }
            let (px, w, h) = self.pixels((x0, y0, x1 - x0, y1 - y0), by).ok()?;
            let light: Vec<i32> = px.as_chunks::<4>().0.iter().map(|p| (i32::from(p[0]) * 29 + i32::from(p[1]) * 150 + i32::from(p[2]) * 77) >> 8).collect();
            let mut sorted = light.clone();
            sorted.sort_unstable();
            let usual = *sorted.get(sorted.len() / 2)?;
            let strongest = sorted.iter().map(|l| (l - usual).abs()).max()?;
            (strongest >= 50).then(|| Marks { on: light.iter().map(|l| (l - usual).abs() * 2 > strongest).collect(), usual, w: w as usize, h: h as usize, x0: x0 as f32, y0: y0 as f32, by: w as f32 / (x1 - x0) as f32 })
        }

        /// The part of an area that has something written in it.
        fn ink(&self, r: Rect) -> Option<Rect> { self.marks(r, 1.0).and_then(|m| m.place(0, m.w)).filter(|r| r.h() >= 6.0) }

        /// Long numbers and times in pieces: the digits between the signs are read one group at a time, the signs are recognised by their form.
        fn pieces(&self, r: Rect) -> Option<String> {
            let m = self.marks(r, 3.0)?;
            let all = m.rows(0, m.w)?;
            let high = (all.1 - all.0) as f32;
            let mut out = String::new();
            let mut group: Option<(usize, usize, usize)> = None;
            let mut signs = 0;
            let close = |g: &mut Option<(usize, usize, usize)>, out: &mut String| -> Option<()> {
                let Some((a, b, n)) = g.take() else { return Some(()) };
                let place = m.place(a, b)?;
                let text = self.alone(place).filter(|t| t.chars().count() == n && t.chars().all(|c| c.is_ascii_digit()))?;
                out.push_str(&text);
                Some(())
            };
            for (a, b) in m.columns() {
                let (top, bottom) = m.rows(a, b)?;
                let (above, tall) = ((top - all.0) as f32 / high, (bottom - top) as f32 / high);
                let sign = if above > 0.5 && tall < 0.5 { Some(if bottom as f32 >= all.1 as f32 - 0.04 * high && all.1 > m.digits_end() + (0.05 * high) as usize { ',' } else { '.' }) } else if (b - a) as f32 / high < 0.3 && m.two_dots(a, b, top, bottom) { Some(':') } else { None };
                match sign { Some(s) => { close(&mut group, &mut out)?; out.push(s); signs += 1; } None => group = Some(group.map_or((a, b, 1), |(x, _, n)| (x, b, n + 1))) }
            }
            close(&mut group, &mut out)?;
            (signs > 0 && signs < 5).then_some(out)
        }

        /// One part of the picture, `by` times as large and, if wanted, with its colours turned round.
        fn part(&self, (x, y, w, h): (u32, u32, u32, u32), by: f32, turn: bool) -> Win<SoftwareBitmap> {
            let (mut px, w, h) = self.pixels((x, y, w, h), by)?;
            if turn { for p in px.as_chunks_mut::<4>().0 { let l = 255 - ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8; p[0] = l; p[1] = l; p[2] = l; } }
            let s = DataWriter::new()?;
            s.WriteBytes(&px)?;
            SoftwareBitmap::CreateCopyFromBuffer(&s.DetachBuffer()?, BitmapPixelFormat::Bgra8, w as i32, h as i32)
        }

        /// The colours of one part (blue, green, red, nothing), and its size after enlarging.
        fn pixels(&self, (x, y, w, h): (u32, u32, u32, u32), by: f32) -> Win<(Vec<u8>, u32, u32)> {
            let by = by.min(self.most as f32 / self.w.max(self.h) as f32 * (self.w as f32 / w as f32).min(self.h as f32 / h as f32)).max(0.05);
            let t = BitmapTransform::new()?;
            // Windows enlarges first and cuts then, so the part is given in enlarged pixels
            let (sw, sh) = ((self.w as f32 * by).round().max(1.0) as u32, (self.h as f32 * by).round().max(1.0) as u32);
            t.SetScaledWidth(sw)?;
            t.SetScaledHeight(sh)?;
            t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
            let (bx, by_) = ((x as f32 * by) as u32, (y as f32 * by) as u32);
            t.SetBounds(BitmapBounds { X: bx.min(sw - 1), Y: by_.min(sh - 1), Width: ((w as f32 * by) as u32).clamp(1, sw - bx.min(sw - 1)), Height: ((h as f32 * by) as u32).clamp(1, sh - by_.min(sh - 1)) })?;
            let data = self.decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, &t, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?.join()?;
            let b = t.Bounds()?;
            Ok((data.DetachPixelData()?.to_vec(), b.Width, b.Height))
        }

        fn read(&self, b: &SoftwareBitmap) -> Win<Vec<Vec<Word>>> {
            let r = self.engine.RecognizeAsync(b)?.join()?;
            r.Lines()?.into_iter().map(|l| l.Words()?.into_iter().map(|w| { let b = w.BoundingRect()?; Ok(Word { text: w.Text()?.to_string(), at: Rect { x0: b.X, y0: b.Y, x1: b.X + b.Width, y1: b.Y + b.Height } }) }).collect()).collect()
        }

        /// The words of the whole picture as it is.
        pub fn words(&self) -> Result<Vec<Word>, String> { self.pass(1.0, false) }

        /// The words of the enlarged picture with its colours turned round.
        pub fn closer(&self) -> Result<Vec<Word>, String> { let by = (3200.0 / self.w.max(self.h) as f32).clamp(1.0, 2.0); self.pass(by, true) }

        fn pass(&self, by: f32, turn: bool) -> Result<Vec<Word>, String> {
            let run = || -> Win<Vec<Word>> {
                let b = self.part((0, 0, self.w, self.h), by, turn)?;
                let real = b.PixelWidth()? as f32 / self.w as f32;
                Ok(self.read(&b)?.into_iter().flatten().map(|mut w| { let r = &mut w.at; r.x0 /= real; r.y0 /= real; r.x1 /= real; r.y1 /= real; w }).collect())
            };
            run().map_err(|e| format!("Windows could not read the picture ({})", e.message()))
        }

        /// One value again, alone and large, light on dark and dark on light. When nothing is seen, only the written part is looked at.
        pub fn look(&self, r: Rect) -> Vec<String> {
            let texts = self.near(r);
            if texts.iter().any(|t| t.chars().any(|c| c.is_ascii_digit())) { return texts; }
            let Some(ink) = self.ink(r) else { return texts };
            let again = if texts.is_empty() { self.near(ink) } else { vec![] };
            if !again.is_empty() { return again; }
            // the currency in front of an amount was read alone
            let from = if texts.is_empty() { ink } else { self.after_first_word(ink).unwrap_or(ink) };
            self.pieces(from).or_else(|| self.alone(from)).map(|p| vec![p.clone(), p]).unwrap_or(texts)
        }

        /// A few signs without anything around them, three times side by side: the reader wants a line, not a crumb.
        fn alone(&self, r: Rect) -> Option<String> {
            let by = (45.0 / r.h()).clamp(1.0, 6.0);
            let (px, w, h) = self.pixels((r.x0 as u32, r.y0 as u32, ((r.x1.ceil() as u32).min(self.w)).saturating_sub(r.x0 as u32).max(1), ((r.y1.ceil() as u32).min(self.h)).saturating_sub(r.y0 as u32).max(1)), by).ok()?;
            let light: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8).collect();
            // the brightest and darkest parts are writing and background; which is which shows at the edge of the area around it
            let (low, high) = (i32::from(*light.iter().min()?), i32::from(*light.iter().max()?));
            let around = self.marks(Rect { x0: r.x0 - r.h(), y0: r.y0 - 0.3 * r.h(), x1: r.x1 + r.h(), y1: r.y1 + 0.3 * r.h() }, 1.0).map_or(low, |m| m.usual);
            let bright = around < (low + high) / 2;
            // dark on white, whatever it was
            let ink = |l: u8| { let v = (i32::from(l) - low) * 255 / (high - low).max(1); (if bright { 255 - v } else { v }).clamp(0, 255) as u8 };
            let (w, h) = (w as usize, h as usize);
            // the reader is moody about distances, so there are two tries
            [6, 12].into_iter().find_map(|tenths| {
            let (gap, edge) = (h * tenths / 10, h / 2);
            let (cw, ch) = (3 * w + 2 * gap + 2 * edge, h + 2 * edge);
            let mut canvas = vec![255_u8; cw * ch * 4];
            for i in 0..3 { for y in 0..h { for x in 0..w { let at = ((y + edge) * cw + edge + i * (w + gap) + x) * 4; canvas[at..at + 3].fill(ink(light[y * w + x])); } } }
            let read = || -> Win<Vec<String>> {
                let s = DataWriter::new()?;
                s.WriteBytes(&canvas)?;
                Ok(self.read(&SoftwareBitmap::CreateCopyFromBuffer(&s.DetachBuffer()?, BitmapPixelFormat::Bgra8, cw as i32, ch as i32)?)?.into_iter().flatten().map(|w| w.text).collect())
            };
            let words = read().ok()?;
            // all three in one word: AAA, 414141
            if let [one] = &words[..] { let c: Vec<char> = one.chars().collect(); let n = c.len() / 3; return (n > 0 && c.len() == 3 * n && c[..n] == c[n..2 * n] && c[..n] == c[2 * n..]).then(|| c[..n].iter().collect()); }
            words.iter().find(|w| words.iter().filter(|o| o == w).count() >= 2).cloned()
            })
        }

        /// What follows the first gap that is as wide as a space.
        fn after_first_word(&self, r: Rect) -> Option<Rect> {
            let m = self.marks(r, 3.0)?;
            let c = m.columns();
            let n = c.windows(2).position(|p| (p[1].0 - p[0].1) as f32 > 0.2 * m.h as f32)?;
            m.place(c[n + 1].0, m.w)
        }

        fn near(&self, r: Rect) -> Vec<String> {
            let h = r.h();
            let (x0, y0) = ((r.x0 - 0.8 * h).max(0.0) as u32, (r.y0 - 0.45 * h).max(0.0) as u32);
            let (x1, y1) = (((r.x1 + 0.8 * h) as u32).min(self.w), ((r.y1 + 0.45 * h) as u32).min(self.h));
            if x1 <= x0 + 4 || y1 <= y0 + 4 { return vec![]; }
            // letters of about 45 pixels are read best
            let by = (45.0 / h).clamp(1.0, 5.0);
            [false, true].into_iter().filter_map(|turn| {
                let lines = self.read(&self.part((x0, y0, x1 - x0, y1 - y0), by, turn).ok()?).ok()?;
                Some(lines.into_iter().flatten().map(|w| w.text).collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty())
            }).collect()
        }
    }
}

#[cfg(not(windows))]
mod reading {
    use super::{Rect, Word};
    pub fn engine() -> Option<()> { None }
    pub struct Picture;
    impl Picture {
        pub fn open(_: &[u8]) -> Result<Self, String> { Err("Reading pictures needs Windows.".into()) }
        pub fn size(&self) -> (f32, f32) { (1.0, 1.0) }
        pub fn jpeg(&self, _: f32) -> Result<Vec<u8>, String> { Err("Pictures need Windows.".into()) }
        pub fn words(&self) -> Result<Vec<Word>, String> { Ok(vec![]) }
        pub fn closer(&self) -> Result<Vec<Word>, String> { Ok(vec![]) }
        pub fn look(&self, _: Rect) -> Vec<String> { vec![] }
    }
}
