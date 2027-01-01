//! Shows what StatRacers reads from a screenshot: `cargo run --example read_picture -- gran-turismo-7 picture.png`.
//! With `words` in place of the game it lists every word Windows recognises, with its place.
use statracers::{import::{labels::Word, picture}, model::{games::{registry, Stat}, normal::{Learned, Names}}};

fn main() {
    let mut a = std::env::args().skip(1);
    let (Some(game), files) = (a.next(), a.collect::<Vec<_>>()) else { return eprintln!("read_picture GAME-ID PICTURE…") };
    for f in files {
        println!("== {f}");
        let bytes = match std::fs::read(&f) { Ok(b) => b, Err(e) => { println!("{e}"); continue } };
        if game == "words" {
            match picture::words(&bytes) {
                Ok(mut w) => { w.sort_by_key(|a: &Word| (a.at.y0 as i32 / 14, a.at.x0 as i32)); for w in w { println!("{:5.0} {:5.0} {:4.0}x{:3.0}  {}", w.at.x0, w.at.y0, w.at.w(), w.at.h(), w.text); } }
                Err(e) => println!("{e}"),
            }
            continue;
        }
        let Some(g) = registry().game(&game) else { return eprintln!("There is no game {game}.") };
        let (all, nothing): (Vec<Stat>, _) = (g.all().cloned().collect(), Learned::new());
        let names = Names::new(&all, &nothing);
        let start = std::time::Instant::now();
        match picture::read(&bytes, &names) {
            Ok(found) => { for x in &found { println!("{:3} {:28} {:?} {} \"{}\" <{}> {}", x.sure, x.stat.as_deref().unwrap_or(&x.label), x.value, x.unit, x.seen, x.said, x.note); } println!("{} values in {:?}", found.len(), start.elapsed()); }
            Err(e) => println!("{e}"),
        }
    }
}
