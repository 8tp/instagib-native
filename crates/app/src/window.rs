//! The main thread: the window, its messages and the mouse. It never waits for the game thread, and
//! the game thread never waits for it. After aimperion's `window.rs`.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aim_gpu::{Gpu, Presenter};
use aim_input::{Backend, Capture, Mode, Receiver};
use aim_rt::thread::{Role, prepare_process, prioritize};
use aim_ui::input::{Cursor, Event};
use ig_desk::Desk;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle};
use winit::window::{CursorGrabMode, CursorIcon, Fullscreen, Window, WindowAttributes, WindowId};

use crate::discord::{self, Discord};
use crate::event::Translator;
use crate::link::Link;
use crate::media::Media;
use crate::menu::Ask;
use crate::others::Others;
use crate::picture::{assets, ears};
use crate::settings::Settings;
use crate::settings::auto::Card;
use crate::ship::{self, End, Ship};
use crate::stage::{Stage, Wish};

/// How the program starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Start {
    #[default]
    Menu,
    Bots,
    Online,
    /// Where a link leads.
    At(Link),
}

pub struct Launch {
    pub settings: Settings,
    pub file: Option<std::path::PathBuf>,
    pub start: Start,
    /// Runs this long with a window nobody sees, and leaves the real mouse alone.
    pub hidden: Option<Duration>,
    /// Throws the graphics card away after so long, to see whether we come back.
    pub lose: Option<Duration>,
    /// A pipe to talk to instead of Discord's.
    pub discord: Option<std::path::PathBuf>,
    pub ship: Ship,
}

enum ToGame {
    /// And when it happened.
    Event(Event, u64),
    /// And what the system multiplies sizes with.
    Resized(u32, u32, f32),
    Seen(bool),
    Focused(bool),
    Screen(f64),
    /// We asked for the mouse and did not get it, or had to give it back.
    NoMouse,
    /// From outside, while we run.
    Link(Link),
    /// The answer to [`ToWindow::NewGpu`].
    Gpu(Box<Gpu>, wgpu::Surface<'static>),
    Close,
}

enum ToWindow {
    Show,
    /// Another start of the game has called for this one.
    Front,
    Wish(Wish),
    /// The system or another start has one for us, as it was written.
    Link(String),
    /// The card was lost: open it again, or another. How many were lost before they showed a picture.
    NewGpu(u32),
    Over(Option<String>),
}

/// How often to see whether we may keep the mouse.
const CHECK: Duration = Duration::from_millis(250);
/// A new driver needs a few seconds before it answers.
const GPU_AGAIN: Duration = Duration::from_millis(500);
const GPU_TRIES: u32 = 30;
/// So many cards one after the other without a single picture, and it is no use.
const LOSSES: u32 = 5;
const STACK: usize = 8 << 20;

/// Until the window is closed. Main thread only.
pub fn run(launch: Launch, end: &mut End) -> Result<(), String> {
    prepare_process();
    let mut events = EventLoop::<ToWindow>::with_user_event();
    #[cfg(target_os = "macos")]
    if launch.hidden.is_some() {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // No icon in the Dock, and whoever is working keeps the focus.
        events.with_activation_policy(ActivationPolicy::Prohibited).with_activate_ignoring_other_apps(false);
    }
    let events = events.build().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Wait);
    // We read the mouse ourselves. On Windows a process has one raw mouse registration, and winit's
    // would fight ours.
    events.listen_device_events(DeviceEvents::Never);
    #[cfg(target_os = "macos")]
    let _ears = {
        let proxy = events.create_proxy();
        links::listen(move |link| drop(proxy.send_event(ToWindow::Link(link))))
    };
    let caller = events.create_proxy();
    end.listen(move |link| drop(caller.send_event(link.map_or(ToWindow::Front, ToWindow::Link))));
    let mut app = App { proxy: events.create_proxy(), launch: Some(launch), open: None, result: Ok(()), end };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.result
}

struct App<'a> {
    proxy: EventLoopProxy<ToWindow>,
    launch: Option<Launch>,
    open: Option<Open>,
    result: Result<(), String>,
    end: &'a mut End,
}

/// The system's clipboard, for the pages. Opened when it is first needed, and kept: on Linux what was copied
/// is gone with it.
#[derive(Default)]
struct Clipboard(Option<arboard::Clipboard>);

impl Clipboard {
    fn open(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }
}

impl aim_ui::input::Clipboard for Clipboard {
    fn get(&mut self) -> Option<String> {
        self.open()?.get_text().ok()
    }
    fn set(&mut self, text: String) -> bool {
        let took = self.open().is_some_and(|c| c.set_text(text).is_ok());
        if !took {
            // What it was is nobody's business: it may be a code or an address.
            eprintln!("The system's clipboard takes nothing now");
        }
        took
    }
    // We copy no pictures.
    fn set_picture(&mut self, _: Vec<u8>) {}
    fn picture_is_there(&mut self) -> Option<bool> {
        None
    }
}

struct Open {
    window: Arc<Window>,
    capture: Box<dyn Capture>,
    holding: bool,
    translator: Translator,
    game: mpsc::Sender<ToGame>,
    checked: Instant,
    /// The end of a hidden run.
    hidden: Option<Instant>,
    no_gpu: Option<NoGpu>,
    thread: JoinHandle<()>,
}

/// The card is gone. When to look for one again, how often we did, and how many were lost before.
struct NoGpu {
    next: Instant,
    tries: u32,
    failed: u32,
}

struct Work {
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    size: (u32, u32),
    dpr: f32,
    refresh: f64,
    mouse: Receiver,
    inbox: mpsc::Receiver<ToGame>,
    /// What Windows knows it by, and 0 elsewhere.
    window: isize,
}

/// The game thread's whole life.
fn play(work: Work, launch: Launch, tell: &dyn Fn(ToWindow)) -> Result<(), String> {
    let Work { gpu, surface, size, dpr, refresh, mouse, inbox, window } = work;
    prioritize(Role::Game);
    let hidden = launch.hidden.is_some();
    let policy = launch.settings.policy(refresh);
    // Meanwhile, for the recordings take a moment to unpack. A hidden run opens the speakers, too,
    // but nobody hears it.
    let mut heard = launch.settings.clone();
    if hidden {
        heard.volume = 0.0;
    }
    let sound = std::thread::spawn(move || ears(&heard));
    let presenter = Presenter::window(&gpu, surface, size, policy).map_err(|e| e.to_string())?;
    let mut settings = launch.settings;
    settings.settle(None, Card::of(&gpu.info));
    // With the first picture, so that it never flashes white.
    let shown = Cell::new(false);
    let show = || {
        if !shown.replace(true) {
            tell(ToWindow::Show);
        }
    };
    let seed = aim_rt::clock::now_ns();
    let mut stage = Stage::new(gpu, presenter, assets()?, settings, mouse, (refresh, seed), Some(&show))?;
    if !hidden {
        // What we are to the server lies beside the settings.
        let folder = launch.file.as_deref().and_then(std::path::Path::parent);
        let session = folder.map(|f| f.join("session.json"));
        stage.meet(Others::new(Desk::new(&stage.settings.server, session), folder));
        stage.pads.listen();
        stage.ui.clipboard = Box::new(Clipboard::default());
    }
    stage.file = launch.file;
    stage.ship = launch.ship;
    stage.resize(size.0, size.1, dpr);
    stage.lobby = !hidden;
    if !hidden || launch.discord.is_some() {
        stage.discord = Discord::start(launch.discord);
    }
    // Kept to the end of the match: dropping it closes the speakers.
    let audio = match sound.join() {
        Ok(Ok((audio, ears))) => {
            stage.ears = Some(ears);
            stage.media = (!hidden).then(|| Media::new(window));
            Some(audio)
        }
        Ok(Err(e)) => {
            eprintln!("There is no sound: {e}");
            None
        }
        Err(_) => None,
    };
    match launch.start {
        Start::Menu => {}
        Start::Bots => stage.obey(Ask::Bots(ig_net::message::Mode::Ffa))?,
        Start::Online => stage.online(None)?,
        Start::At(link) => stage.follow(link)?,
    }
    if hidden {
        stage.measure();
    }
    let (begun, mut lose) = (Instant::now(), launch.lose);
    let mut frames = 0u64;
    // Without a card the match goes on, and nobody sees it.
    let (mut blind, mut losses) = (false, 0);
    loop {
        if lose.is_some_and(|after| begun.elapsed() >= after) {
            lose = None;
            stage.gpu.device.destroy();
        }
        let frame = match stage.wait() {
            _ if blind => {
                std::thread::sleep(Duration::from_millis(10));
                None
            }
            Ok(frame) => frame,
            Err(_) if stage.gpu.is_lost() && losses < LOSSES => {
                (blind, losses) = (true, losses + 1);
                // A window takes one card at a time.
                stage.presenter.let_go();
                tell(ToWindow::NewGpu(losses));
                None
            }
            Err(e) => return Err(e),
        };
        while let Ok(message) = inbox.try_recv() {
            match message {
                ToGame::Event(event, t) => stage.hear(event, t),
                ToGame::Resized(w, h, dpr) if w > 0 && h > 0 => stage.resize(w, h, dpr),
                ToGame::Resized(..) => {}
                ToGame::Seen(yes) => stage.seen(yes),
                ToGame::Focused(yes) => stage.focus(yes),
                ToGame::Screen(refresh) => stage.screen(refresh),
                ToGame::NoMouse => stage.lost_hold(),
                ToGame::Link(link) => stage.follow(link)?,
                ToGame::Gpu(gpu, surface) => {
                    let policy = stage.presenter.policy();
                    let presenter = Presenter::window(&gpu, surface, stage.presenter.size(), policy);
                    stage.new_gpu(*gpu, presenter.map_err(|e| e.to_string())?);
                    blind = false;
                }
                ToGame::Close => {
                    stage.close();
                    if hidden {
                        let ms = |q| stage.times.cpu.quantile(q) as f64 / 1e6;
                        if let Some(info) = audio.as_ref().and_then(|a| a.info()) {
                            println!("{} Hz, {} samples at a time ({})", info.rate, info.buffer, info.backend);
                        }
                        println!("{frames} frames, processor {:.2} ms, 1 of 100 {:.2} ms", ms(0.5), ms(0.99));
                        if launch.lose.is_some() {
                            println!("{} since the last card was lost", if blind { "nothing" } else { "pictures" });
                        }
                    }
                    return Ok(());
                }
            }
        }
        let drawn = stage.frame(frame)?;
        frames += u64::from(drawn);
        if drawn {
            losses = 0;
        }
        if stage.make_way(drawn) {
            stage.close();
            return Ok(());
        }
        show();
        for wish in stage.wishes.drain(..) {
            tell(ToWindow::Wish(wish));
        }
    }
}

fn refresh_of(window: &Window) -> f64 {
    let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
    rate.map_or(60.0, |r| f64::from(r) / 1000.0)
}

fn open(launch: Launch, events: &ActiveEventLoop, proxy: EventLoopProxy<ToWindow>) -> Result<Open, String> {
    let hidden = launch.hidden;
    let full = launch.settings.fullscreen && hidden.is_none();
    let look = WindowAttributes::default()
        .with_title("Instagib Arena")
        .with_inner_size(PhysicalSize::new(1600, 900))
        .with_min_inner_size(PhysicalSize::new(960, 540))
        .with_active(hidden.is_none())
        .with_fullscreen(full.then_some(Fullscreen::Borderless(None)))
        .with_window_icon(ship::icon())
        .with_visible(false);
    // By this name a desktop finds the entry in its menu, and with it the icon.
    #[cfg(target_os = "linux")]
    let look = winit::platform::wayland::WindowAttributesExtWayland::with_name(look, "instagib-arena", "");
    let window = Arc::new(events.create_window(look).map_err(|e| e.to_string())?);
    window.set_ime_allowed(false);
    let (gpu, surface) = Gpu::for_window(window.clone(), 0).map_err(|e| e.to_string())?;
    ship::on_card(&gpu.info);
    let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
    if hidden.is_some() && matches!(display, winit::raw_window_handle::RawDisplayHandle::Wayland(_)) {
        // There a window is seen as soon as something is drawn on it.
        return Err("Wayland shows every window. Run this under Xwayland, or without --hidden".into());
    }
    let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
    let (mut capture, mouse) = aim_input::open(handle, display, Backend::Auto).map_err(|e| e.to_string())?;
    capture.scale(window.scale_factor());
    let (game, inbox) = mpsc::channel();
    let size = window.inner_size();
    let work = Work {
        gpu,
        surface,
        size: (size.width, size.height),
        dpr: window.scale_factor() as f32,
        refresh: refresh_of(&window),
        mouse,
        inbox,
        window: match handle {
            RawWindowHandle::Win32(h) => h.hwnd.get(),
            _ => 0,
        },
    };
    let work = move || {
        // Refused only when the main thread is gone, and then we are leaving.
        let tell = |message| drop(proxy.send_event(message));
        let result = play(work, launch, &tell);
        tell(ToWindow::Over(result.err()));
    };
    let thread = std::thread::Builder::new().name("game".into()).stack_size(STACK).spawn(work);
    Ok(Open {
        window,
        capture,
        holding: false,
        translator: Translator::default(),
        game,
        checked: Instant::now(),
        hidden: hidden.map(|d| Instant::now() + d),
        no_gpu: None,
        thread: thread.map_err(|e| e.to_string())?,
    })
}

impl Open {
    fn tell(&self, message: ToGame) {
        // Fails only when the game thread has ended; `Over` follows.
        let _ = self.game.send(message);
    }

    /// Lock and hide the pointer, and take every report of the mouse.
    fn hold(&mut self) -> Result<(), String> {
        if !self.window.has_focus() {
            return Err("the window is not in front".into());
        }
        // Not every system can lock. Confined and hidden is the same to us: the counts do not come
        // from the pointer.
        self.window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
            .map_err(|e| e.to_string())?;
        self.window.set_cursor_visible(false);
        self.capture.set_mode(Mode::Hold).map_err(|e| e.to_string())?;
        (self.holding, self.checked) = (true, Instant::now());
        Ok(())
    }

    fn release(&mut self) {
        // Refusals leave nothing to undo.
        let _ = self.capture.set_mode(Mode::Off);
        let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        self.window.set_cursor_visible(true);
        self.holding = false;
    }

    /// Something else needs the player.
    fn disturbed(&mut self) {
        if self.holding {
            self.release();
            self.tell(ToGame::NoMouse);
        }
    }

    /// A card for this window, once one answers again.
    fn try_gpu(&mut self) -> Result<(), String> {
        let Some(no) = self.no_gpu.as_mut().filter(|no| no.next <= Instant::now()) else { return Ok(()) };
        match Gpu::for_window(self.window.clone(), no.failed) {
            Ok((gpu, surface)) => {
                ship::on_card(&gpu.info);
                self.no_gpu = None;
                self.tell(ToGame::Gpu(Box::new(gpu), surface));
            }
            Err(e) if no.tries >= GPU_TRIES => return Err(format!("The graphics card does not come back: {e}")),
            Err(_) => (no.next, no.tries) = (Instant::now() + GPU_AGAIN, no.tries + 1),
        }
        Ok(())
    }

    fn obey(&mut self, wish: Wish) {
        match wish {
            _ if self.hidden.is_some() => {}
            Wish::Hold(true) => {
                if self.hold().is_err() {
                    self.release();
                    self.tell(ToGame::NoMouse);
                }
            }
            Wish::Hold(false) => self.release(),
            // Without it the page only doesn't say how often the mouse reports.
            Wish::Watch(on) if !self.holding => _ = self.capture.set_mode(if on { Mode::Watch } else { Mode::Off }),
            Wish::Watch(_) => {}
            Wish::Fullscreen(on) if on != self.window.fullscreen().is_some() => {
                self.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            }
            Wish::Fullscreen(_) => {}
            Wish::Cursor(cursor) => self.window.set_cursor(match cursor {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
                Cursor::ResizeX => CursorIcon::EwResize,
                Cursor::Forbidden => CursorIcon::NotAllowed,
            }),
            Wish::Browse(url) => {
                if let Err(e) = crate::browser::open(&url) {
                    eprintln!("{url} could not be opened: {e}");
                }
            }
            Wish::Front => {
                self.window.set_minimized(false);
                self.window.focus_window();
            }
            Wish::Quit => self.tell(ToGame::Close),
        }
    }

    fn event(&mut self, event: &WindowEvent) {
        // A hidden pointer is no pointer. The mouse's own reports go straight to the game thread.
        let pointer = matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::CursorEntered { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
        );
        if pointer && self.holding {
            return;
        }
        let now = aim_rt::clock::now_ns();
        for event in self.translator.read(event).into_iter().flatten() {
            self.tell(ToGame::Event(event, now));
        }
    }
}

impl ApplicationHandler<ToWindow> for App<'_> {
    /// While the connection to the window system still stands: the game and the mouse thread both
    /// use it.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut open) = self.open.take() {
            open.release();
            open.tell(ToGame::Close);
            let Open { window, capture, game, thread, .. } = open;
            drop(game);
            let _ = thread.join();
            drop(capture);
            drop(window);
        }
        // Here, for macOS ends the process after this when somebody quits from its menu or the Dock.
        self.end.end(&self.result);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        let Some(launch) = self.launch.take() else { return };
        match open(launch, events, self.proxy.clone()) {
            Ok(open) => self.open = Some(open),
            Err(e) => {
                self.result = Err(e);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        match &event {
            // The game thread draws when it likes.
            WindowEvent::RedrawRequested => return,
            WindowEvent::CloseRequested => return open.tell(ToGame::Close),
            WindowEvent::Focused(yes) => {
                open.tell(ToGame::Focused(*yes));
                if !yes {
                    open.disturbed();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                open.capture.scale(*scale_factor);
                let size = open.window.inner_size();
                open.tell(ToGame::Resized(size.width, size.height, *scale_factor as f32));
            }
            WindowEvent::Occluded(hidden) => open.tell(ToGame::Seen(!hidden)),
            WindowEvent::Moved(_) => open.tell(ToGame::Screen(refresh_of(&open.window))),
            WindowEvent::Resized(size) => {
                open.tell(ToGame::Resized(size.width, size.height, open.window.scale_factor() as f32));
            }
            _ => {}
        }
        open.event(&event);
    }

    fn user_event(&mut self, events: &ActiveEventLoop, message: ToWindow) {
        match (message, &mut self.open) {
            (ToWindow::Over(error), _) => {
                self.result = error.map_or(Ok(()), Err);
                events.exit();
            }
            (ToWindow::Show, Some(open)) if open.hidden.is_none() => {
                open.window.set_visible(true);
                open.window.focus_window();
            }
            (ToWindow::Front, Some(open)) if open.hidden.is_none() => {
                open.window.set_minimized(false);
                open.window.focus_window();
            }
            (ToWindow::Wish(wish), Some(open)) => open.obey(wish),
            (ToWindow::NewGpu(failed), Some(open)) => {
                // Nobody plays without a picture: the match gets its pause page.
                open.disturbed();
                open.no_gpu = Some(NoGpu { next: Instant::now(), tries: 0, failed });
            }
            (ToWindow::Link(raw), open) => match (Link::read(&raw, &discord::application()), open) {
                (Some(link), Some(open)) => open.tell(ToGame::Link(link)),
                // It is what started us.
                (Some(link), None) => self.launch.iter_mut().for_each(|l| l.start = Start::At(link.clone())),
                (None, _) => eprintln!("This link leads nowhere: {raw:?}"),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        if open.holding && open.checked.elapsed() >= CHECK {
            open.checked = Instant::now();
            if !open.window.has_focus() {
                open.disturbed();
            }
        }
        if let Err(e) = open.try_gpu() {
            self.result = Err(e);
            return events.exit();
        }
        if open.hidden.is_some_and(|end| Instant::now() >= end) {
            open.tell(ToGame::Close);
            open.hidden = Some(Instant::now() + Duration::from_secs(60));
        }
        let check = open.holding.then(|| open.checked + CHECK);
        let next = [check, open.hidden, open.no_gpu.as_ref().map(|no| no.next)].into_iter().flatten().min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Links on macOS do not come with the start but as an event, to the app that runs already, too. winit
/// wants to be the app's only delegate, so they are asked for one step earlier.
#[cfg(target_os = "macos")]
mod links {
    use objc2::rc::Retained;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObject, NSObjectProtocol};

    /// "Open this address": both its class and its kind.
    const GET_URL: u32 = u32::from_be_bytes(*b"GURL");
    /// What such an event is about.
    const DIRECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        // SAFETY: NSObject asks nothing of who comes after it, and there is no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "InstagibLinks"]
        #[ivars = Box<dyn Fn(String)>]
        pub struct Ears;

        unsafe impl NSObjectProtocol for Ears {}

        impl Ears {
            #[unsafe(method(hear:reply:))]
            fn hear(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                // SAFETY: it takes one such number, and gives a descriptor or nothing.
                let of: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT] };
                let link = of.and_then(|of| of.stringValue());
                if let Some(link) = link {
                    (self.ivars())(link.to_string());
                }
            }
        }
    );

    /// `each` is called for as long as the result lives: nobody else keeps it. On the main thread.
    pub fn listen(each: impl Fn(String) + 'static) -> Option<Retained<Ears>> {
        let main = MainThreadMarker::new()?;
        let ears = main.alloc::<Ears>().set_ivars(Box::new(each) as Box<dyn Fn(String)>);
        // SAFETY: NSObject's own `init`, and a method with the two arguments that the manager gives it.
        unsafe {
            let ears: Retained<Ears> = msg_send![super(ears), init];
            let manager = NSAppleEventManager::sharedAppleEventManager();
            let hear = sel!(hear:reply:);
            let _: () = msg_send![
                &manager, setEventHandler: &*ears, andSelector: hear, forEventClass: GET_URL, andEventID: GET_URL
            ];
            Some(ears)
        }
    }
}
