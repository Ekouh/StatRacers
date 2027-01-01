//! The window, the web view in it, and the wires between them.
mod desktop;
mod keeper;
mod native;

use desktop::{Native, Owner};
use keeper::Keeper;
use statracers::{api::{Api, WindowAction}, embedded, storage};
use std::{borrow::Cow, path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};
use tao::{
    dpi::LogicalSize,
    event::{Event as Tao, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::WindowExtWindows,
    window::{Theme, WindowBuilder},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED}, ProcessFailedEventHandler};
use wry::{http::{Request, Response}, DragDropEvent, RequestAsyncResponder, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

const HOME: &str = "http://statracers.localhost/";
/// The keys of a browser. WebView2 can switch them off, but F5 restarts the page all the same.
const NO_BROWSER_KEYS: &str = "addEventListener('keydown', (e) => { if (/^F[357]$/.test(e.key) || (e.ctrlKey && !e.altKey && /^[gjpru]$/i.test(e.key))) e.preventDefault(); }, true);";
/// The window comes up when the interface says it is ready, or after this long whatever happens.
const PATIENCE: Duration = Duration::from_secs(6);

pub enum Event {
    Window(WindowAction),
    Dropped(Vec<PathBuf>, (i32, i32)),
    Dragging(bool),
    /// The process that draws the page has ended. The card is safe: this program holds it.
    PageCrashed,
}

fn reply(status: u16, mime: &str, body: impl Into<Cow<'static, [u8]>>) -> Response<Cow<'static, [u8]>> {
    Response::builder().status(status).header("Content-Type", mime).header("Cache-Control", "no-store").body(body.into()).unwrap_or_default()
}

fn answer(api: &Arc<Api<Native>>, request: Request<Vec<u8>>, to: RequestAsyncResponder) {
    let path = request.uri().path().to_string();
    let Some(call) = path.strip_prefix("/api/").map(str::to_string) else {
        return match embedded::get(&path) { Some((body, mime)) => to.respond(reply(200, mime, body)), None => to.respond(reply(404, "text/plain", &b"not found"[..])) };
    };
    // file windows wait for a person, and big pictures take a moment: neither may hold up the window
    let api = api.clone();
    std::thread::spawn(move || {
        // every request gets an answer, whatever happens: the interface waits for it
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| api.handle(&call, request.body())));
        to.respond(done.map_or_else(|_| reply(500, "application/json", &br#"{"error":"Something went wrong inside StatRacers. Your card is still here."}"#[..]), |r| reply(r.status, r.mime, r.body)));
    });
}

/// Tells the person what is missing and offers Microsoft's own download page.
fn explain_missing(reason: &str) {
    if desktop::ask_plainly(&format!("StatRacers needs Microsoft Edge WebView2, a free part of Windows that is missing or damaged on this PC.\n\nOpen Microsoft's download page now?\n\n({reason})")) {
        let _ = std::process::Command::new("explorer.exe").arg("https://go.microsoft.com/fwlink/p/?LinkId=2124703").spawn();
    }
}

/// Calls for a new page when the old one has crashed. Without this, WebView2 shows an error page of its own.
fn watch_page(view: &WebView, events: EventLoopProxy<Event>) {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, what| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
        // SAFETY: `kind` lives longer than the call
        if let Some(what) = what { unsafe { what.ProcessFailedKind(&mut kind)? }; }
        // its other helpers, such as the one for the graphics card, WebView2 replaces by itself
        if [COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED].contains(&kind) { let _ = events.send_event(Event::PageCrashed); }
        Ok(())
    }));
    // SAFETY: plain calls to the web view on the thread it belongs to. The number it hands back is only for removing the handler
    let _ = unsafe { view.controller().CoreWebView2().and_then(|core| core.add_ProcessFailed(&handler, &mut 0)) };
}

/// The way out when the page cannot ask: offers to save the card and then ends the program. It runs on a thread of its own,
/// because a message box in the middle of the window's event handling can make Windows lose the wish to end.
fn leave_without_page(api: &Arc<Api<Native>>, events: EventLoopProxy<Event>) {
    static OPEN: AtomicBool = AtomicBool::new(false);
    if OPEN.swap(true, Ordering::Relaxed) { return; }
    let api = api.clone();
    std::thread::spawn(move || {
        const SILENT: &str = "The window of StatRacers is not answering.";
        let go = if !api.unsaved() { desktop::ask_plainly(&format!("{SILENT} Close StatRacers?")) } else {
            match desktop::ask_to_save(&format!("{SILENT}\n\nSave your driver before closing? Choose No to close without saving.")) {
                Some(true) => api.rescue().unwrap_or_else(|e| { desktop::alarm(&e); false }),
                Some(false) => true,
                None => false,
            }
        };
        OPEN.store(false, Ordering::Relaxed);
        if go { let _ = events.send_event(Event::Window(WindowAction::Close)); }
    });
}

/// Everything has room from 860 x 600 on. Where a strongly magnified screen is smaller than that, the window may be too.
fn smallest() -> LogicalSize<f64> {
    native::screens().iter().fold(LogicalSize::new(860.0, 600.0), |least, s| {
        let free = |v: i32, frame: f64| f64::from(v) / f64::from(s.scale) - frame;
        LogicalSize::new(least.width.min(free(s.w, 16.0)), least.height.min(free(s.h, 48.0)))
    })
}

pub fn run(file: Option<PathBuf>) {
    // asked before there is a window: without WebView2 the program could not even show an error in it
    if let Err(e) = wry::webview_version() { return explain_missing(&e.to_string()); }
    let events = EventLoopBuilder::<Event>::with_user_event().build();
    let window = WindowBuilder::new().with_title("StatRacers").with_visible(false).with_theme(Some(Theme::Dark)).with_background_color((22, 22, 22, 255)).build(&events);
    let window = match window { Ok(w) => w, Err(e) => return desktop::alarm(&format!("StatRacers could not open its window.\n\n{e}")) };
    let (mut keeper, maximize) = Keeper::start(window.hwnd());
    window.set_min_inner_size(Some(smallest()));
    let api = Arc::new(Api::new(Native { window: Owner(window.hwnd()), events: events.create_proxy() }, file.as_deref()));

    let mut contexts = ["", "Beside"].map(|more| WebContext::new(storage::cache_dir().map(|d| if more.is_empty() { d } else { d.join(more) })));
    let [usual, beside] = &mut contexts;
    let make = |context| { let (answers, drops) = (api.clone(), events.create_proxy()); WebViewBuilder::new_with_web_context(context)
        .with_asynchronous_custom_protocol("statracers".into(), move |_, request, to| answer(&answers, request, to))
        .with_drag_drop_handler(move |e| {
            let _ = drops.send_event(match e { DragDropEvent::Enter { .. } => Event::Dragging(true), DragDropEvent::Drop { paths, position } => Event::Dropped(paths, position), DragDropEvent::Leave => Event::Dragging(false), _ => return true });
            true
        })
        // the interface never leaves the program: links to other places are ignored
        .with_navigation_handler(|url| url.starts_with(HOME))
        .with_background_color((22, 22, 22, 255))
        .with_general_autofill_enabled(false)
        .with_hotkeys_zoom(false)
        .with_browser_accelerator_keys(cfg!(debug_assertions))
        .with_devtools(cfg!(debug_assertions))
        .with_initialization_script(if cfg!(debug_assertions) { "" } else { NO_BROWSER_KEYS })
        .with_url(HOME)
        .build(&window) };
    // WebView2 shares a folder only among programs that start it in the same way. While an update is going on, the version before this
    // one is still there and may do it differently; then this one takes a folder of its own
    let view = match make(usual).or_else(|e| if e.to_string().to_uppercase().contains("8007139F") { make(beside) } else { Err(e) }) {
        Ok(v) => v,
        Err(e) => return explain_missing(&e.to_string()),
    };

    watch_page(&view, events.create_proxy());

    let (started, proxy) = (Instant::now(), events.create_proxy());
    let (mut shown, mut close_asked, mut crashed) = (false, None::<Instant>, None::<Instant>);
    events.run(move |event, _, flow| {
        let mut wake = if shown { None } else { Some(started + PATIENCE) };
        let mut show = false;
        let tell = |what: serde_json::Value| { let _ = view.evaluate_script(&format!("window.statracers?.({what})")); };
        match event {
            Tao::NewEvents(StartCause::ResumeTimeReached { .. }) => { show = !shown && started.elapsed() >= PATIENCE; wake = wake.or(keeper.write_if_still()); }
            Tao::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                // the interface asks about unsaved changes; if nothing has come of it two seconds later, ask here
                if close_asked.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(2) { leave_without_page(&api, proxy.clone()); }
                if window.is_minimized() { window.set_minimized(false); }
                tell(serde_json::json!({ "type": "close" }));
            }
            Tao::WindowEvent { event: WindowEvent::Moved(_) | WindowEvent::Resized(_), .. } if shown => { wake = keeper.moved(); }
            Tao::WindowEvent { event: WindowEvent::ScaleFactorChanged { .. }, .. } => native::dress(window.hwnd()),
            Tao::UserEvent(Event::Window(WindowAction::Show)) => show = !shown,
            Tao::UserEvent(Event::Window(WindowAction::Asking)) => close_asked = None,
            Tao::UserEvent(Event::Window(WindowAction::Close)) => { *flow = ControlFlow::Exit; return; }
            Tao::UserEvent(Event::PageCrashed) => {
                // a page that crashes again at once would do so forever
                if crashed.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) || view.reload().is_err() { leave_without_page(&api, proxy.clone()); }
                crashed = Some(Instant::now());
            }
            Tao::UserEvent(Event::Dropped(paths, (x, y))) => { for p in &paths { api.trust(p); } let s = window.scale_factor(); tell(serde_json::json!({ "type": "drop", "paths": paths, "x": f64::from(x) / s, "y": f64::from(y) / s })); }
            Tao::UserEvent(Event::Dragging(on)) => tell(serde_json::json!({ "type": "drag", "on": on })),
            Tao::LoopDestroyed => { keeper.write(); api.finish(); }
            _ => {}
        }
        if show {
            shown = true;
            if maximize { window.set_maximized(true); }
            window.set_visible(true);
            window.set_focus();
            let _ = view.focus();
            keeper.moved();
        }
        if *flow != ControlFlow::Exit { *flow = wake.or(keeper.write_if_still()).map_or(ControlFlow::Wait, ControlFlow::WaitUntil); }
    });
}
