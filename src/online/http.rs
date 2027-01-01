//! Web requests through Windows, and through `second.rs` where Windows lacks the encryption a service demands. Only encrypted
//! addresses are used, except for a program on this very PC.
//! Redirects are not followed, so a key never travels anywhere but to the address it was meant for. Only `download`, which
//! fetches a new StatRacers and knows no key, follows GitHub to where it keeps its files.
use super::Trouble;

/// No service has a reason to send more than this.
pub(super) const LARGEST: u64 = 20 << 20;
/// What every service is told about who asks.
pub(super) const NAME: &str = concat!("StatRacers/", env!("CARGO_PKG_VERSION"));

/// Windows and the service found no encryption both of them know. OpenXBL takes only TLS 1.3, and Windows 10 does not have it.
/// Nothing was sent then, so asking in another way asks for the first time.
#[cfg(windows)]
fn no_common_encryption(code: i32) -> bool { matches!(code as u32, 0x8007_2F7D | 0x8009_0302 | 0x8009_0326 | 0x8009_0331) }

/// For tests on a PC that has everything: as if it were one with Windows 10.
#[cfg(windows)]
static AS_WINDOWS_10: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The released program never calls this.
#[cfg(windows)]
pub fn as_windows_10() { AS_WINDOWS_10.store(true, std::sync::atomic::Ordering::Relaxed); }

pub struct Answer { pub status: u16, pub text: String, /** How long the service asks to wait. */ pub wait: Option<u32> }

/// Whether requests to this address may be sent at all.
pub fn allowed(url: &str) -> bool {
    let low = url.to_lowercase();
    let Some((scheme, rest)) = low.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // "https://good@evil" goes to evil
    if host.is_empty() || host.contains(['@', '\\', ' ']) { return false; }
    let name = host.rsplit_once(':').filter(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(name, _)| name);
    scheme == "https" || (scheme == "http" && matches!(name, "127.0.0.1" | "localhost" | "[::1]"))
}

pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Answer, Trouble> { send(url, headers, None, 30) }
/// For what nobody waits long for.
pub fn get_within(url: &str, headers: &[(&str, &str)], seconds: u64) -> Result<Answer, Trouble> { send(url, headers, None, seconds) }
pub fn post(url: &str, headers: &[(&str, &str)], json: &str, seconds: u64) -> Result<Answer, Trouble> { send(url, headers, Some(json), seconds) }

/// Some services name the moment at which they answer again, in seconds since 1970, and how many requests are left until then.
#[cfg(windows)]
pub(super) fn limit_ends(left: u64, at: u64) -> Option<u64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    (left == 0).then(|| at.saturating_sub(now))
}

#[cfg(windows)]
fn send(url: &str, headers: &[(&str, &str)], json: Option<&str>, seconds: u64) -> Result<Answer, Trouble> {
    use std::time::{Duration, Instant};
    use windows::{core::{Result as Win, HSTRING}, Foundation::Uri, Storage::Streams::{DataReader, UnicodeEncoding}, Web::Http::{Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior}, HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpStringContent}};
    if !allowed(url) { return Err(Trouble::Other("This address is not allowed. It has to start with https://, or lead to this PC.".into())); }
    let start = Instant::now();
    let limit = Duration::from_secs(seconds);
    let run = || -> Win<Option<Option<Answer>>> {
        if AS_WINDOWS_10.load(std::sync::atomic::Ordering::Relaxed) { return Err(windows::core::HRESULT(0x8007_2F7D_u32 as i32).into()); }
        let filter = HttpBaseProtocolFilter::new()?;
        filter.SetAllowAutoRedirect(false)?;
        filter.SetAllowUI(false)?;
        // nothing one service sends is kept and sent back later
        filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
        let cache = filter.CacheControl()?;
        cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
        cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
        let client = HttpClient::Create(&filter)?;
        let request = HttpRequestMessage::Create(&if json.is_some() { HttpMethod::Post()? } else { HttpMethod::Get()? }, &Uri::CreateUri(&HSTRING::from(url))?)?;
        let list = request.Headers()?;
        list.TryAppendWithoutValidation(&HSTRING::from("User-Agent"), &HSTRING::from(NAME))?;
        list.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("application/json"))?;
        for (k, v) in headers { list.TryAppendWithoutValidation(&HSTRING::from(*k), &HSTRING::from(*v))?; }
        if let Some(j) = json { request.SetContent(&HttpStringContent::CreateFromStringWithEncodingAndMediaType(&HSTRING::from(j), UnicodeEncoding::Utf8, &HSTRING::from("application/json"))?)?; }
        // the answer is taken piece by piece, so that one without an end cannot fill the memory
        let sent = client.SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?;
        while sent.Status()?.0 == 0 {
            if start.elapsed() > limit { sent.Cancel()?; return Ok(None); }
            std::thread::sleep(Duration::from_millis(15));
        }
        let answer = sent.GetResults()?;
        let content = answer.Content()?;
        if content.Headers()?.ContentLength().and_then(|n| n.Value()).is_ok_and(|n| n > LARGEST) { return Ok(Some(None)); }
        let open = content.ReadAsInputStreamAsync()?;
        while open.Status()?.0 == 0 {
            if start.elapsed() > limit { open.Cancel()?; return Ok(None); }
            std::thread::sleep(Duration::from_millis(5));
        }
        let reader = DataReader::CreateDataReader(&open.GetResults()?)?;
        let mut data: Vec<u8> = Vec::new();
        loop {
            let load = reader.LoadAsync(1 << 18)?;
            while load.Status()?.0 == 0 {
                if start.elapsed() > limit { load.Cancel()?; return Ok(None); }
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut piece = vec![0; load.GetResults()? as usize];
            if piece.is_empty() { break; }
            reader.ReadBytes(&mut piece)?;
            data.extend(piece);
            if data.len() as u64 > LARGEST { return Ok(Some(None)); }
        }
        let told = |name: &str| answer.Headers().and_then(|h| h.Lookup(&HSTRING::from(name))).ok().and_then(|w| w.to_string().trim().parse::<u64>().ok());
        let wait = told("Retry-After").or_else(|| limit_ends(told("X-RateLimit-Remaining")?, told("X-RateLimit-Reset")?)).and_then(|w| u32::try_from(w).ok());
        Ok(Some(Some(Answer { status: answer.StatusCode()?.0 as u16, text: String::from_utf8_lossy(&data).trim_start_matches('\u{feff}').to_string(), wait })))
    };
    match run() {
        Ok(Some(Some(a))) => Ok(a),
        Ok(Some(None)) => Err(Trouble::Other("The answer was too large to be a real one.".into())),
        Ok(None) => Err(Trouble::Offline("It did not answer in time.".into())),
        Err(e) if no_common_encryption(e.code().0) => super::second::send(url, headers, json, limit.saturating_sub(start.elapsed())).map_err(|why| Trouble::Offline(format!("No secure connection could be made (0x{:08X}, {why}). The service may have a problem, or a virus scanner on this PC stands in between.", e.code().0))),
        // the message may hold the address, and the address a key
        Err(e) => Err(Trouble::Offline(format!("It could not be reached (0x{:08X}). Is this PC online?", e.code().0))),
    }
}

/// Loads a file of exactly `size` bytes. Unlike `send` it follows redirects, but only to addresses that `may` allows, and no key
/// travels here. `told` hears how much has come. Twenty seconds without another piece count as interrupted.
#[cfg(windows)]
pub fn download(url: &str, to: &mut impl std::io::Write, size: u64, may: &dyn Fn(&str) -> bool, told: &mut dyn FnMut(u64)) -> Result<(), Trouble> {
    use std::time::{Duration, Instant};
    use windows::{core::{Result as Win, HSTRING}, Foundation::Uri, Storage::Streams::DataReader, Web::Http::{Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior}, HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage}};
    const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 20 });
    let stopped = || Trouble::Offline("The download was interrupted. Is this PC online?".into());
    /// Waits for one answer of Windows, or returns from the function when none comes.
    macro_rules! wait { ($what:expr) => {{ let (w, since) = ($what, Instant::now()); while w.Status()?.0 == 0 { if since.elapsed() > SILENCE { w.Cancel()?; return Ok(Err(stopped())); } std::thread::sleep(Duration::from_millis(5)); } w.GetResults()? }}; }
    let mut run = || -> Win<Result<(), Trouble>> {
        let filter = HttpBaseProtocolFilter::new()?;
        filter.SetAllowAutoRedirect(false)?;
        filter.SetAllowUI(false)?;
        filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
        let cache = filter.CacheControl()?;
        cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
        cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
        let client = HttpClient::Create(&filter)?;
        let mut at = url.to_string();
        let answer = 'found: {
            for _ in 0..5 {
                if !allowed(&at) || !may(&at) { return Ok(Err(Trouble::Other("The download led to an address that does not belong to GitHub. Nothing was loaded.".into()))); }
                let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&HSTRING::from(&*at))?)?;
                request.Headers()?.TryAppendWithoutValidation(&HSTRING::from("User-Agent"), &HSTRING::from(NAME))?;
                let answer = wait!(client.SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?);
                match answer.StatusCode()?.0 {
                    200 => break 'found answer,
                    301 | 302 | 303 | 307 | 308 => at = answer.Headers()?.Location()?.AbsoluteUri()?.to_string(),
                    404 => return Ok(Err(Trouble::Other("GitHub does not have the file of this version any more.".into()))),
                    s @ 500..=599 => return Ok(Err(Trouble::Offline(format!("GitHub has a problem of its own ({s}). Try again later.")))),
                    s => return Ok(Err(Trouble::Other(format!("GitHub did not give the file ({s}).")))),
                }
            }
            return Ok(Err(Trouble::Other("The download led from one address to the next without an end.".into())));
        };
        let wrong = || Ok(Err(Trouble::Other("The file on GitHub has another size than it should have. Nothing was changed.".into())));
        let content = answer.Content()?;
        if content.Headers()?.ContentLength().and_then(|n| n.Value()).is_ok_and(|n| n != size) { return wrong(); }
        let reader = DataReader::CreateDataReader(&wait!(content.ReadAsInputStreamAsync()?))?;
        // Windows waits until a piece is complete. Taking what is there at once would mean thousands of tiny ones, and a slow download
        const PIECE: u32 = 1 << 16;
        let (mut done, mut piece) = (0u64, vec![0; PIECE as usize]);
        loop {
            let n = wait!(reader.LoadAsync(PIECE)?) as usize;
            if n == 0 { break; }
            reader.ReadBytes(&mut piece[..n])?;
            done += n as u64;
            if done > size { return wrong(); }
            if let Err(e) = to.write_all(&piece[..n]) { return Ok(Err(Trouble::Other(format!("The new version could not be written: {}. Nothing was changed.", crate::storage::plain(&e))))); }
            told(done);
        }
        if done < size { return Ok(Err(stopped())); }
        if let Err(e) = to.flush() { return Ok(Err(Trouble::Other(format!("The new version could not be written: {}. Nothing was changed.", crate::storage::plain(&e))))); }
        Ok(Ok(()))
    };
    run().unwrap_or_else(|e| Err(Trouble::Offline(format!("The download was interrupted (0x{:08X}). Is this PC online?", e.code().0))))
}
#[cfg(not(windows))]
pub fn download(_: &str, _: &mut impl std::io::Write, _: u64, _: &dyn Fn(&str) -> bool, _: &mut dyn FnMut(u64)) -> Result<(), Trouble> { Err(Trouble::Offline("Updates need Windows.".into())) }

#[cfg(not(windows))]
fn send(_: &str, _: &[(&str, &str)], _: Option<&str>, _: u64) -> Result<Answer, Trouble> { Err(Trouble::Offline("Online services need Windows.".into())) }

/// A text as part of an address.
pub fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_only_travel_encrypted_or_stay_on_this_pc() {
        for good in ["https://garage61.net/api/v1/me", "http://127.0.0.1:11434/v1", "http://localhost:1234/v1", "http://[::1]:80/x", "HTTPS://A.example"] { assert!(allowed(good), "{good}"); }
        for bad in ["http://garage61.net", "http://127.0.0.1.evil.example/", "http://127.0.0.1@evil.example/", "https://a@b.example", "ftp://x", "file:///c:/x", "", "https://", "http://localhost.evil.example", "http://[::1].evil.example"] { assert!(!allowed(bad), "{bad}"); }
        assert_eq!(escape("a b&c=ü"), "a%20b%26c%3D%C3%BC");
    }

    /// This is what OpenXBL says to Windows 10: an encrypted connection is asked for, and refused for its version.
    #[cfg(windows)]
    #[test]
    fn a_refused_encryption_leads_to_the_second_way() {
        use std::{io::{Read, Write}, net::TcpListener, sync::{atomic::{AtomicUsize, Ordering}, Arc}};
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (address, asked) = (format!("https://{}/x", server.local_addr().unwrap()), Arc::new(AtomicUsize::new(0)));
        let count = asked.clone();
        std::thread::spawn(move || for s in server.incoming() {
            let mut s = s.unwrap();
            let _ = s.read(&mut [0; 4096]);
            count.fetch_add(1, Ordering::Relaxed);
            let _ = s.write_all(&[0x15, 3, 1, 0, 2, 2, 70]);
        });
        let Err(Trouble::Offline(t)) = get(&address, &[("X-Authorization", "my-key")]) else { panic!("no answer can come from there") };
        assert!(t.contains("No secure connection") && t.contains("0x80072F7D") && !t.contains("127.0.0.1") && !t.contains("my-key"), "{t}");
        assert!(asked.load(Ordering::Relaxed) >= 2, "{t}");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_comes_whole_or_not_at_all() {
        use std::{io::{Read, Write}, net::TcpListener};
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || for s in server.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let (mut ask, body) = ([0; 4096], vec![7u8; 300_000]);
                let n = s.read(&mut ask).unwrap_or(0);
                let path = String::from_utf8_lossy(&ask[..n]).split(' ').nth(1).unwrap_or_default().to_string();
                let head = |more: &str| format!("HTTP/1.1 200 OK\r\nConnection: close\r\n{more}\r\n");
                let _ = match path.as_str() {
                    "/away" => s.write_all(b"HTTP/1.1 302 Found\r\nLocation: /whole\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    "/stranger" => s.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://evil.example/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    "/circle" => s.write_all(b"HTTP/1.1 302 Found\r\nLocation: /circle\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    "/gone" => s.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    "/half" => s.write_all(head("Content-Length: 300000\r\n").as_bytes()).and_then(|()| s.write_all(&body[..100_000])),
                    "/silent" => s.write_all(head("Content-Length: 300000\r\n").as_bytes()).and_then(|()| s.write_all(&body[..100_000])).map(|()| std::thread::sleep(std::time::Duration::from_secs(5))),
                    "/endless" => s.write_all(head("").as_bytes()).and_then(|()| (0..9).try_for_each(|_| s.write_all(&body))),
                    _ => s.write_all(head("Content-Length: 300000\r\n").as_bytes()).and_then(|()| s.write_all(&body)),
                };
            });
        });
        let get = |path: &str, size: u64| {
            let (mut to, mut steps) = (Vec::new(), vec![]);
            let r = download(&format!("{at}{path}"), &mut to, size, &|u| u.starts_with(&at), &mut |n| steps.push(n));
            (r, to.len(), steps)
        };
        for path in ["/whole", "/away"] {
            let (r, n, steps) = get(path, 300_000);
            assert_eq!((r, n, steps.last(), steps.is_sorted()), (Ok(()), 300_000, Some(&300_000), true), "{path}");
        }
        for (path, size, why) in [("/stranger", 300_000, "does not belong to GitHub"), ("/circle", 300_000, "without an end"), ("/gone", 300_000, "any more"), ("/whole", 299_999, "another size"), ("/endless", 300_000, "another size")] {
            let Err(Trouble::Other(t)) = get(path, size).0 else { panic!("{path}") };
            assert!(t.contains(why) && !t.contains("127.0.0.1"), "{path}: {t}");
        }
        for path in ["/half", "/silent"] { assert!(matches!(get(path, 300_000).0, Err(Trouble::Offline(t)) if t.contains("interrupted")), "{path}"); }
        assert!(matches!(download("http://127.0.0.1:9/x", &mut Vec::new(), 5, &|_| true, &mut |_| {}), Err(Trouble::Offline(_))));
    }

    #[cfg(windows)]
    #[test]
    fn answers_in_pieces_arrive_whole_and_one_without_an_end_is_dropped() {
        use std::{io::{Read, Write}, net::TcpListener, sync::{atomic::{AtomicU64, Ordering}, Arc}};
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let sent = Arc::new(AtomicU64::new(0));
        let count = sent.clone();
        std::thread::spawn(move || for s in server.incoming() {
            let mut s = s.unwrap();
            let mut ask = [0; 4096];
            let n = s.read(&mut ask).unwrap_or(0);
            if ask[..n].starts_with(b"GET /pieces") {
                let _ = s.write_all("HTTP/1.1 429 Slow\r\nRetry-After: 7\r\nConnection: close\r\n\r\n{\"name\":\"Zo".as_bytes());
                // a letter of two bytes, cut in the middle
                let _ = s.write_all(&[0xC3]);
                std::thread::sleep(std::time::Duration::from_millis(120));
                let _ = s.write_all(&[0xAB, b'"', b'}']);
            } else {
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
                let piece = vec![b'x'; 1 << 20];
                while count.load(Ordering::Relaxed) < 200 << 20 && s.write_all(&piece).is_ok() { count.fetch_add(1 << 20, Ordering::Relaxed); }
            }
        });
        let a = get(&format!("{address}/pieces"), &[]).unwrap();
        assert_eq!((a.status, a.text.as_str(), a.wait), (429, "{\"name\":\"Zoë\"}", Some(7)));
        assert!(matches!(get(&format!("{address}/endless"), &[]), Err(Trouble::Other(t)) if t.contains("too large")));
        assert!(sent.load(Ordering::Relaxed) < 100 << 20, "it went on taking");
    }
}
