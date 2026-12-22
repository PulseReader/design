mod demo;
mod formats;
mod home;
mod screens;
mod store;
mod viewer;

use std::borrow::Cow;

use gpui::{
    App, Bounds, Context, Entity, KeyBinding, TitlebarOptions, Window, WindowBounds, WindowOptions,
    actions, div, prelude::*, px, size,
};
use pulse_design::*;

use formats::Settings;
use home::Home;
use screens::{Connect, Files, States};
use store::Store;
use viewer::Viewer;

actions!(gallery, [Quit]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Connect,
    Files,
    Viewer,
    Settings,
    States,
}

impl Screen {
    const ALL: [(Self, &str); 6] = [
        (Self::Home, "home"),
        (Self::Connect, "connect"),
        (Self::Files, "files"),
        (Self::Viewer, "viewer"),
        (Self::Settings, "settings"),
        (Self::States, "states"),
    ];
}

pub struct Go(pub Screen);

struct Gallery {
    screen: Screen,
    home: Entity<Home>,
    connect: Entity<Connect>,
    files: Entity<Files>,
    viewer: Entity<Viewer>,
    settings: Entity<Settings>,
    states: Entity<States>,
    _go: Vec<gpui::Subscription>,
}

impl Gallery {
    fn new(screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = cx.new(|_| Store::new());
        let home = cx.new(|cx| Home::new(store.clone(), window, cx));
        let connect = cx.new(|cx| Connect::new(store.clone(), window, cx));
        let files = cx.new(|cx| Files::new(store.clone(), window, cx));
        let viewer = cx.new(|cx| Viewer::new(store.clone(), window, cx));
        let settings = cx.new(|cx| Settings::new(store.clone(), window, cx));
        let states = cx.new(|_| States);
        let go = vec![
            cx.subscribe(&home, Self::go),
            cx.subscribe(&connect, Self::go),
            cx.subscribe(&files, Self::go),
            cx.subscribe(&viewer, Self::go),
            cx.subscribe(&settings, Self::go),
            cx.subscribe(&states, Self::go),
        ];
        Self {
            screen,
            home,
            connect,
            files,
            viewer,
            settings,
            states,
            _go: go,
        }
    }

    fn go<T>(&mut self, _: Entity<T>, event: &Go, cx: &mut Context<Self>) {
        self.screen = event.0;
        cx.notify();
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        AppFrame::new().child(div().size_full().min_h_0().map(|this| match self.screen {
            Screen::Home => this.child(self.home.clone()),
            Screen::Connect => this.child(self.connect.clone()),
            Screen::Files => this.child(self.files.clone()),
            Screen::Viewer => this.child(self.viewer.clone()),
            Screen::Settings => this.child(self.settings.clone()),
            Screen::States => this.child(self.states.clone()),
        }))
    }
}

fn load_fonts(cx: &App) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts");
    let fonts: Vec<Cow<'static, [u8]>> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "ttf" || ext == "otf")
        })
        .filter_map(|path| std::fs::read(path).ok())
        .map(Cow::Owned)
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("Couldn't load the fonts in {folder}: {error}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dark = args.iter().any(|arg| arg == "--dark");
    let screen = Screen::ALL
        .iter()
        .find(|(_, name)| args.iter().any(|arg| arg == name))
        .map_or(Screen::Home, |s| s.0);

    gpui_platform::application().run(move |cx: &mut App| {
        load_fonts(cx);
        pulse_design::init(dark, cx);
        cx.bind_keys([KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-q"
            } else {
                "ctrl-q"
            },
            Quit,
            None,
        )]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("PulseReader".into()),
                    ..Default::default()
                }),
                app_id: Some("PulseReader".into()),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Gallery::new(screen, window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
