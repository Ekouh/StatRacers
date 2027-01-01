//! The second way to the internet, for services that only accept the newest kind of encryption (TLS 1.3). Windows 10 does not have
//! it; WebView2, which StatRacers needs anyway, brings its own on every PC. A web view that nobody sees asks for one address and
//! hands over the answer. It runs no script, keeps nothing on the disk, follows no redirect and loads nothing else. Only `http.rs`
//! comes here, and only after Windows could not agree on an encryption, so before anything was sent.
use super::http::{limit_ends, Answer, LARGEST};
use std::{cell::RefCell, rc::Rc, sync::{mpsc, Mutex, PoisonError}, time::{Duration, Instant}};
use webview2_com::{take_pwstr, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, NavigationStartingEventHandler, ProcessFailedEventHandler, WebResourceRequestedEventHandler, WebResourceResponseReceivedEventHandler, WebResourceResponseViewGetContentCompletedHandler};
use windows::{core::{Interface, Result as Win, BOOL, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::{E_FAIL, E_POINTER, HWND}, System::Com::{CoInitializeEx, CoUninitialize, IStream, COINIT_APARTMENTTHREADED}, UI::Shell::SHCreateMemStream}};
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT};

/// A run over many games asks again and again, so the web view stays for a moment.
const STAYS: Duration = Duration::from_secs(20);

struct Job { url: String, headers: String, json: Option<Vec<u8>>, until: Instant, to: mpsc::Sender<Result<Answer, String>> }

/// `Err` holds what went wrong, in a word for the message; never an address.
pub fn send(url: &str, headers: &[(&str, &str)], json: Option<&str>, within: Duration) -> Result<Answer, String> {
    static WORKER: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);
    // one line for each header: a line break in a value would make another header of it
    if headers.iter().any(|(k, v)| k.chars().chain(v.chars()).any(char::is_control)) { return Err("header".into()); }
    let mut lines: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    lines += "Cache-Control: no-cache\r\n";
    if json.is_some() { lines += "Content-Type: application/json\r\n"; }
    let until = Instant::now() + within;
    // the one that is there may be ending at this very moment; then a new one is started, once
    for _ in 0..2 {
        let (to, answer) = mpsc::channel();
        let job = Job { url: url.into(), headers: lines.clone(), json: json.map(|j| j.as_bytes().to_vec()), until, to };
        {
            let mut worker = WORKER.lock().unwrap_or_else(PoisonError::into_inner);
            let back = match &*worker { Some(w) => w.send(job).err().map(|e| e.0), None => Some(job) };
            if let Some(job) = back {
                let (w, jobs) = mpsc::channel();
                let _ = w.send(job);
                std::thread::spawn(move || work(&jobs));
                *worker = Some(w);
            }
        }
        if let Ok(a) = answer.recv() { return a; }
    }
    Err("ended".into())
}

fn work(jobs: &mpsc::Receiver<Job>) {
    // SAFETY: this thread is new and only used here; everything made on it is gone before the last line
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() { return; }
    let mut browser: Option<Browser> = None;
    let mut idle = Instant::now() + STAYS;
    loop {
        match jobs.try_recv() {
            Ok(job) => {
                let got = match &browser { Some(b) => b.ask(&job), None => Browser::start(job.until).and_then(|b| b.ask(&job).inspect(|_| browser = Some(b))) };
                let bad = got.is_err();
                let _ = job.to.send(got.map_err(|e| format!("0x{:08X}", e.code().0)).and_then(|a| a));
                // one that failed or hangs is not used again
                if bad { browser = None; }
                idle = Instant::now() + STAYS;
            }
            Err(mpsc::TryRecvError::Empty) if Instant::now() < idle => { pump(Instant::now() + Duration::from_millis(40), || false); }
            _ => break,
        }
    }
    drop(browser);
    // SAFETY: belongs to the call above
    unsafe { CoUninitialize() };
}

/// Lets Windows deliver what the web view has to say, until `done` or until the time is up.
fn pump(until: Instant, done: impl Fn() -> bool) -> bool {
    loop {
        if done() { return true; }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { return false; }
        // SAFETY: plain calls with a message that lives here
        unsafe {
            MsgWaitForMultipleObjectsEx(0, std::ptr::null(), left.as_millis().clamp(1, 50) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        }
    }
}

/// Where the request stands that is being made.
#[derive(Default)]
struct Now { /** Its number and its address as the web view writes it; both empty before it has begun. */ id: u64, uri: String, /** The answer has begun to come. */ seen: bool, done: Option<Result<Answer, String>> }

struct Browser { environment: ICoreWebView2Environment2, controller: ICoreWebView2Controller, core: ICoreWebView2_2, now: Rc<RefCell<Now>> }

impl Drop for Browser {
    // SAFETY: on the thread it was made on
    fn drop(&mut self) { unsafe { let _ = self.controller.Close(); } }
}

fn text(get: impl FnOnce(*mut PWSTR) -> Win<()>) -> String { let mut p = PWSTR::null(); if get(&mut p).is_ok() && !p.is_null() { take_pwstr(p) } else { String::new() } }

impl Browser {
    fn start(until: Instant) -> Win<Self> {
        let folder = if cfg!(test) { std::env::temp_dir().join("statracers-test-services") } else { crate::storage::cache_dir().ok_or(E_FAIL)?.with_file_name("WebView2-Services") };
        let made: Rc<RefCell<Option<Win<ICoreWebView2Environment>>>> = Rc::default();
        let to = made.clone();
        // SAFETY: here and below: calls to the web view on the one thread it belongs to, with values that outlive them
        unsafe { webview2_com::Microsoft::Web::WebView2::Win32::CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &HSTRING::from(folder.as_path()), None, &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, e| { *to.borrow_mut() = Some(r.and_then(|()| e.ok_or_else(|| E_POINTER.into()))); Ok(()) })))? };
        pump(until, || made.borrow().is_some());
        let environment = made.take().ok_or(E_FAIL)??;
        let made: Rc<RefCell<Option<Win<ICoreWebView2Controller>>>> = Rc::default();
        let to = made.clone();
        unsafe {
            let all: ICoreWebView2Environment10 = environment.cast()?;
            let how = all.CreateCoreWebView2ControllerOptions()?;
            how.SetIsInPrivateModeEnabled(true)?;
            // -3 is the parent of windows that are never shown
            all.CreateCoreWebView2ControllerWithOptions(HWND(-3isize as *mut _), &how, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| { *to.borrow_mut() = Some(r.and_then(|()| c.ok_or_else(|| E_POINTER.into()))); Ok(()) })))?;
        }
        pump(until, || made.borrow().is_some());
        let controller = made.take().ok_or(E_FAIL)??;
        let b = Self { environment: environment.cast()?, core: unsafe { controller.CoreWebView2()? }.cast()?, controller, now: Rc::default() };
        unsafe { b.prepare()? };
        Ok(b)
    }

    unsafe fn prepare(&self) -> Win<()> {
        let settings = self.core.Settings()?;
        settings.SetIsScriptEnabled(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.cast::<ICoreWebView2Settings2>()?.SetUserAgent(&HSTRING::from(super::http::NAME))?;
        // the address is always one of ours, so nobody else needs to hear of it
        if let Ok(s) = settings.cast::<ICoreWebView2Settings8>() { s.SetIsReputationCheckingRequired(false)?; }

        let now = self.now.clone();
        self.core.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, what| {
            let Some(what) = what else { return Ok(()) };
            let (mut again, mut id) = (BOOL(0), 0);
            what.IsRedirected(&mut again)?;
            what.NavigationId(&mut id)?;
            let uri = text(|p| what.Uri(p));
            // the key only goes to the address it was meant for
            if again.as_bool() || now.borrow().id != 0 { what.SetCancel(true)?; now.borrow_mut().done.get_or_insert(Ok(Answer { status: 302, text: String::new(), wait: None })); return Ok(()); }
            let mut n = now.borrow_mut();
            (n.id, n.uri) = (id, uri);
            Ok(())
        })), &mut 0)?;

        // a page with pictures or a small sign of its own gets none of them
        let (now, environment) = (self.now.clone(), self.environment.clone());
        self.core.AddWebResourceRequestedFilter(&HSTRING::from("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        self.core.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, what| {
            let Some(what) = what else { return Ok(()) };
            let asked = what.Request()?;
            let (uri, ours) = (text(|p| asked.Uri(p)), { let n = now.borrow(); (!n.seen).then(|| n.uri.clone()) });
            // the web view would like a page to show; a service may then answer with one
            if ours == Some(uri) { asked.Headers()?.SetHeader(&HSTRING::from("Accept"), &HSTRING::from("application/json"))?; }
            else { what.SetResponse(&environment.cast::<ICoreWebView2Environment>()?.CreateWebResourceResponse(None, 403, &HSTRING::from("No"), &HSTRING::new())?)?; }
            Ok(())
        })), &mut 0)?;

        let now = self.now.clone();
        self.core.add_WebResourceResponseReceived(&WebResourceResponseReceivedEventHandler::create(Box::new(move |_, what| {
            let Some(what) = what else { return Ok(()) };
            let (asked, said) = (what.Request()?, what.Response()?);
            let uri = text(|p| asked.Uri(p));
            let id = { let mut n = now.borrow_mut(); if n.id == 0 || n.seen || n.done.is_some() || uri != n.uri { return Ok(()); } n.seen = true; n.id };
            let mut status = 0;
            said.StatusCode(&mut status)?;
            let status = status as u16;
            let heads = said.Headers()?;
            let number = |name: &str| text(|p| heads.GetHeader(&HSTRING::from(name), p)).trim().parse::<u64>().ok();
            let wait = number("Retry-After").or_else(|| limit_ends(number("X-RateLimit-Remaining")?, number("X-RateLimit-Reset")?)).and_then(|w| u32::try_from(w).ok());
            let end = { let now = now.clone(); move |r: Result<Answer, String>| { let mut n = now.borrow_mut(); if n.id == id { n.done.get_or_insert(r); } } };
            // these have no contents
            if status == 204 || (300..400).contains(&status) { end(Ok(Answer { status, text: String::new(), wait })); return Ok(()); }
            said.GetContent(&WebResourceResponseViewGetContentCompletedHandler::create(Box::new(move |r, data| {
                end(match r.map(|()| data.map_or(Ok(vec![]), |d| all_of(&d))) {
                    Ok(Ok(b)) if b.len() as u64 > LARGEST => Err("too large".into()),
                    Ok(Ok(b)) => Ok(Answer { status, text: String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string(), wait }),
                    Ok(Err(e)) | Err(e) => Err(format!("0x{:08X}", e.code().0)),
                });
                Ok(())
            })))
        })), &mut 0)?;

        let now = self.now.clone();
        self.core.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, what| {
            let Some(what) = what else { return Ok(()) };
            let (mut id, mut fine, mut why) = (0, BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN);
            what.NavigationId(&mut id)?;
            what.IsSuccess(&mut fine)?;
            what.WebErrorStatus(&mut why)?;
            let mut n = now.borrow_mut();
            // an answer such as "no" is an answer too, and its contents are on their way
            if n.id == id && !fine.as_bool() && !n.seen { n.done.get_or_insert(Err(format!("web {}", why.0))); }
            Ok(())
        })), &mut 0)?;

        self.core.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, what| what.map_or(Ok(()), |w| w.SetCancel(true)))), &mut 0)?;
        let now = self.now.clone();
        self.core.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, _| { now.borrow_mut().done.get_or_insert(Err("crashed".into())); Ok(()) })), &mut 0)
    }

    /// The outer error means that this web view is of no more use.
    fn ask(&self, job: &Job) -> Win<Result<Answer, String>> {
        *self.now.borrow_mut() = Now::default();
        // SAFETY: as above
        unsafe {
            let data = job.json.as_deref().and_then(|j| SHCreateMemStream(Some(j)));
            let request = self.environment.CreateWebResourceRequest(&HSTRING::from(&*job.url), &HSTRING::from(if job.json.is_some() { "POST" } else { "GET" }), data.as_ref(), &HSTRING::from(&*job.headers))?;
            self.core.NavigateWithWebResourceRequest(&request)?;
        }
        if !pump(job.until, || self.now.borrow().done.is_some()) { unsafe { self.core.Stop()? }; return Err(windows::Win32::Foundation::ERROR_TIMEOUT.to_hresult().into()); }
        Ok(self.now.borrow_mut().done.take().unwrap_or_else(|| Err("nothing".into())))
    }
}

/// A little more than the most that is allowed at the most, so that too much is noticed.
fn all_of(data: &IStream) -> Win<Vec<u8>> {
    let (mut all, mut piece) = (Vec::new(), vec![0u8; 1 << 16]);
    loop {
        let mut n = 0u32;
        // SAFETY: the piece is as long as is said
        unsafe { data.Read(piece.as_mut_ptr().cast(), piece.len() as u32, Some(&mut n)).ok()? };
        all.extend_from_slice(&piece[..n as usize]);
        if n == 0 || all.len() as u64 > LARGEST { return Ok(all); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, sync::Arc};

    /// Answers each address as `say` wants it, and writes down what it was asked.
    fn server(say: impl Fn(&str) -> String + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, heard) = (format!("http://{}", l.local_addr().unwrap()), Arc::new(Mutex::new(Vec::new())));
        let to = heard.clone();
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            loop { let mut line = String::new(); if r.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() { break; } head += &line; }
            if head.is_empty() { continue; }
            let n = head.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
            let mut body = vec![0; n];
            let _ = r.read_exact(&mut body);
            let path = head.split(' ').nth(1).unwrap_or_default().to_string();
            to.lock().unwrap().push(format!("{head}\n{}", String::from_utf8_lossy(&body)));
            let _ = s.write_all(say(&path).as_bytes());
        });
        (at, heard)
    }

    fn with(status: &str, more: &str, body: &str) -> String { format!("HTTP/1.1 {status}\r\nConnection: close\r\n{more}Content-Length: {}\r\n\r\n{body}", body.len()) }
    fn ask(url: &str, json: Option<&str>) -> Result<(u16, String, Option<u32>), String> { send(url, &[("X-Authorization", "my-key"), ("Accept-Language", "en-US")], json, Duration::from_secs(20)).map(|a| (a.status, a.text, a.wait)) }

    #[test]
    fn it_asks_and_answers_like_the_first_way() {
        let (elsewhere, stranger) = server(|_| with("200 OK", "", "{}"));
        let to = elsewhere.clone();
        let (at, heard) = server(move |path| match path {
            "/who" => with("200 OK", "Content-Type: application/json\r\n", "{\"name\":\"Zoë\"}"),
            "/no" => with("401 No", "Content-Type: application/json\r\n", "{\"message\":\"no\"}"),
            "/slow" => with("429 Slow", "Retry-After: 7\r\n", "{}"),
            "/used-up" => with("429 Slow", "X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 1\r\n", "{}"),
            "/away" => with("302 Away", &format!("Location: {to}/caught\r\n"), ""),
            "/nothing" => with("204 Nothing", "", ""),
            "/file" => with("200 OK", "Content-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=x.json\r\n", "{\"a\":1}"),
            "/page" => with("503 Busy", "Content-Type: text/html\r\n", &format!("<html><img src='{to}/seen'><script>fetch('{to}/ran')</script><iframe src='{to}/framed'></iframe>busy</html>")),
            _ => with("200 OK", "", &format!("{{\"at\":\"{path}\"}}")),
        });
        assert_eq!(ask(&format!("{at}/who"), None), Ok((200, "{\"name\":\"Zoë\"}".into(), None)));
        let first = heard.lock().unwrap()[0].to_lowercase();
        for part in ["get /who http/1.1", "x-authorization: my-key", "accept-language: en-us", "accept: application/json", &format!("user-agent: {}\r\n", super::super::http::NAME.to_lowercase())] { assert!(first.contains(part), "{part} in {first}"); }
        assert!(!first.contains("cookie"));
        // with something to send, several times to the same address: never an older answer
        for n in 1..4 {
            assert_eq!(ask(&format!("{at}/stats"), Some(&format!("{{\"n\":\"Zoë {n}\"}}"))), Ok((200, "{\"at\":\"/stats\"}".into(), None)));
            let last = heard.lock().unwrap().iter().rfind(|h| h.contains("/stats")).unwrap().clone();
            assert!(last.starts_with("POST ") && last.to_lowercase().contains("content-type: application/json") && last.contains(&format!("Zoë {n}")), "{last}");
        }
        for _ in 0..2 { ask(&format!("{at}/who"), None).unwrap(); }
        assert_eq!(heard.lock().unwrap().iter().filter(|h| h.contains("/who")).count(), 3);
        // a refusal is an answer, with all that stands in it
        assert_eq!(ask(&format!("{at}/no"), None), Ok((401, "{\"message\":\"no\"}".into(), None)));
        assert_eq!(ask(&format!("{at}/slow"), None).map(|a| (a.0, a.2)), Ok((429, Some(7))));
        assert_eq!(ask(&format!("{at}/used-up"), None).map(|a| (a.0, a.2)), Ok((429, Some(0))));
        // what leads elsewhere is not followed, and nothing on a page is loaded or run
        assert_eq!(ask(&format!("{at}/away"), None).map(|a| a.0), Ok(302));
        assert_eq!(ask(&format!("{at}/page"), None).map(|a| (a.0, a.1.contains("busy"))), Ok((503, true)));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(ask(&format!("{at}/after"), None), Ok((200, "{\"at\":\"/after\"}".into(), None)));
        assert_eq!(*stranger.lock().unwrap(), Vec::<String>::new());
        assert_eq!(ask(&format!("{at}/nothing"), None), Ok((204, String::new(), None)));
        // a file is not put on the disk; it still works after that
        assert_eq!(ask(&format!("{at}/file"), None), Ok((200, String::new(), None)));
        assert_eq!(ask(&format!("{at}/end"), None), Ok((200, "{\"at\":\"/end\"}".into(), None)));
        // nobody there, and a header that would be two
        assert!(ask("http://127.0.0.1:9/x", None).is_err());
        assert!(send(&at, &[("X-Authorization", "a\r\nb: c")], None, Duration::from_secs(5)).is_err());
        assert!(!heard.lock().unwrap().iter().any(|h| h.contains("favicon")));
    }

    /// Needs the internet: `cargo test --lib openxbl_answers -- --ignored --nocapture`. No key is sent, so the answer is a refusal.
    #[test]
    #[ignore]
    fn openxbl_answers_the_second_way_too() {
        let a = send("https://api.xbl.io/v2/account", &[("Accept-Language", "en-US")], None, Duration::from_secs(25)).map(|a| (a.status, a.text));
        println!("{a:?}");
        assert_eq!(a.unwrap().0, 401);
    }
}
