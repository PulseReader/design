use std::path::{Path, PathBuf};

use gpui::{
    App, Context, Entity, EventEmitter, ExternalPaths, FontWeight, PathPromptOptions, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use pulse_design::*;

use crate::{Go, Screen, store::Store};

pub fn page(cx: &App) -> gpui::Div {
    div().size_full().flex().flex_col().bg(cx.theme().ground)
}

pub fn stack(gap: f32) -> gpui::Div {
    div().flex().flex_col().gap(px(gap))
}

pub fn theme_button(cx: &App) -> IconButton {
    let dark = cx.theme().dark;
    let (icon, label) = if dark {
        (IconName::Sun, "Switch to light theme")
    } else {
        (IconName::Moon, "Switch to dark theme")
    };
    IconButton::new("theme", icon, label)
        .header()
        .on_click(move |_, _, cx| Theme::set_dark(!dark, cx))
}

const HOSTS: [(&str, &str, &str, &str, usize); 3] = [
    (
        "prod-web-02",
        "prod-web-02.internal",
        "deploy",
        "deploy, from SSH config",
        0,
    ),
    (
        "prod-web-03",
        "prod-web-03.internal",
        "deploy",
        "deploy, from SSH config",
        0,
    ),
    (
        "staging",
        "staging.internal",
        "ops",
        "ops, uses a key file",
        1,
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Local,
    Host(usize),
    New,
}

fn short_path(path: &Path) -> String {
    std::env::home_dir()
        .and_then(|home| Some(Path::new("~").join(path.strip_prefix(home).ok()?)))
        .unwrap_or_else(|| path.to_path_buf())
        .display()
        .to_string()
}

pub struct Connect {
    store: Entity<Store>,
    creating: Option<Entity<ProjectForm>>,
    _form: Option<Subscription>,
    _store: Subscription,
    mode: Mode,
    host: Entity<TextInput>,
    port: Entity<TextInput>,
    user: Entity<TextInput>,
    key: Entity<TextInput>,
    folder: Entity<TextInput>,
    auth: usize,
    asking: bool,
    problem: SharedString,
    chosen: Vec<PathBuf>,
    _inputs: Vec<Subscription>,
}

impl EventEmitter<Go> for Connect {}

impl Connect {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |label: &'static str, text: &'static str| {
            cx.new(|cx| TextInput::new(label, window, cx).mono().with_text(text))
        };
        let host = input("Host", HOSTS[0].1);
        let port = input("Port", "22");
        let user = input("User", HOSTS[0].2);
        let key = input("Private key file", "~/.ssh/id_ed25519");
        let folder = input("Folder to look in", "/var/log");
        let inputs = [&host, &port, &user, &key, &folder]
            .map(|input| {
                cx.subscribe(input, |this, _, event, cx| {
                    if *event == TextInputEvent::Changed {
                        this.asking = false;
                        this.problem = SharedString::default();
                        cx.notify();
                    }
                })
            })
            .into();
        Self {
            _store: cx.observe(&store, |_, _, cx| cx.notify()),
            store,
            creating: None,
            _form: None,
            mode: Mode::Host(0),
            host,
            port,
            user,
            key,
            folder,
            auth: 0,
            asking: true,
            problem: SharedString::default(),
            chosen: Vec::new(),
            _inputs: inputs,
        }
    }

    fn browse(
        &mut self,
        options: PathPromptOptions,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Context<Self>) + 'static,
    ) {
        let picked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(picked) = picked.await else { return };
            this.update(cx, |this, cx| {
                match picked {
                    Ok(Some(paths)) => {
                        this.problem = SharedString::default();
                        done(this, paths, cx);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        this.problem = format!("The file picker couldn’t open: {error}").into()
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn browse_key(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use this key".into()),
        };
        self.browse(options, cx, |this, paths, cx| {
            if let Some(path) = paths.first() {
                this.key
                    .update(cx, |input, cx| input.set_text(short_path(path), cx));
                this.asking = false;
            }
        });
    }

    fn browse_logs(&mut self, folders: bool, cx: &mut Context<Self>) {
        let options = PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some("Choose".into()),
        };
        self.browse(options, cx, |this, paths, _| this.choose(paths));
    }

    fn choose(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if !self.chosen.contains(&path) {
                self.chosen.push(path);
            }
        }
    }

    fn start_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names = self.store.read(cx).names(None);
        let form = cx.new(|cx| ProjectForm::new(names, window, cx));
        self._form = Some(cx.subscribe(&form, |this, _, event, cx| {
            if let ProjectFormEvent::Submitted(name) = event {
                this.store
                    .update(cx, |store, cx| store.create_project(name.clone(), cx));
            }
            this.creating = None;
            this._form = None;
            cx.notify();
        }));
        self.creating = Some(form);
        cx.notify();
    }

    fn project_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let store = self.store.read(cx);
        let current = store.current().map(|p| p.id);
        let selected = store
            .projects
            .iter()
            .position(|p| Some(p.id) == current)
            .unwrap_or(0);
        let this = cx.entity();
        stack(10.)
            .child(Field::new(
                "Add to project",
                div().flex().child(
                    Select::new("project", "Add to project", store.names(None), selected)
                        .field(px(320.))
                        .on_change(cx.listener(|this, ix: &usize, _, cx| {
                            this.store.update(cx, |store, cx| {
                                if let Some(id) = store.projects.get(*ix).map(|p| p.id) {
                                    store.use_project(id, cx);
                                }
                            })
                        }))
                        .command("New project", move |_, window, cx| {
                            this.update(cx, |this, cx| this.start_project(window, cx))
                        }),
                ),
            ))
            .children(self.creating.clone())
    }

    fn pick(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.asking = false;
        self.problem = SharedString::default();
        let (host, user) = match mode {
            Mode::Local => return cx.notify(),
            Mode::Host(ix) => {
                self.auth = HOSTS[ix].4;
                (HOSTS[ix].1, HOSTS[ix].2)
            }
            Mode::New => ("", ""),
        };
        self.host.update(cx, |input, cx| input.set_text(host, cx));
        self.user.update(cx, |input, cx| input.set_text(user, cx));
        cx.notify();
    }
}

impl Render for Connect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let mode = self.mode;
        let host = self.host.read(cx).text().clone();
        let picker = self.project_picker(cx);
        let servers = HOSTS.iter().enumerate().map(|(ix, item)| {
            NavItem::new(("host", ix), item.0, mode == Mode::Host(ix))
                .note(item.3)
                .on_select(cx.listener(move |this, _: &(), _, cx| this.pick(Mode::Host(ix), cx)))
        });
        let body = if mode == Mode::Local {
            stack(20.).child(PageTitle::new("Open logs on this computer")).child(
                stack(14.)
                    .items_start()
                    .px(px(32.))
                    .py(px(56.))
                    .border_2()
                    .border_dashed()
                    .border_color(t.muted)
                    .rounded(px(8.))
                    .drag_over::<ExternalPaths>({
                        let band = t.band;
                        move |style, _, _, _| style.bg(band)
                    })
                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| {
                        this.choose(dropped.paths().to_vec());
                        cx.notify();
                    }))
                    .child(div().text_size(px(17.)).font_weight(FontWeight::MEDIUM).child("Drop log files or a folder here"))
                    .child(div().text_color(t.muted).child(
                        "Pick any one file from a set. Its rotated siblings, such as app.log.1 and app.log.2.gz, are found for you.",
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(Button::new("files", "Choose files").primary().size(ButtonSize::Medium).on_click(cx.listener(|this, _, _, cx| this.browse_logs(false, cx))))
                            .child(Button::new("folder", "Choose folder").size(ButtonSize::Medium).on_click(cx.listener(|this, _, _, cx| this.browse_logs(true, cx)))),
                    ),
            )
            .children((!self.problem.is_empty()).then(|| div().text_color(t.error).child(self.problem.clone())))
            .children((!self.chosen.is_empty()).then(|| {
                stack(0.).child(div().pb(px(6.)).font_weight(FontWeight::SEMIBOLD).child("Chosen")).children(self.chosen.iter().enumerate().map(
                    |(ix, path)| {
                        let name = short_path(path);
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .py(px(6.))
                            .border_t_1()
                            .border_color(t.line)
                            .child(div().flex_1().min_w_0().font_family(t.mono_font.clone()).text_size(px(13.)).child(name.clone()))
                            .child(Button::new(("chosen", ix), "Remove").link().muted().aria_label(format!("Remove {name}")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.chosen.remove(ix);
                                    cx.notify();
                                }),
                            ))
                    },
                ))
            }))
        } else {
            let title = match mode {
                Mode::Host(ix) => format!("Connect to {}", HOSTS[ix].0),
                _ => "Connect to a new server".to_string(),
            };
            stack(24.)
                .child(PageTitle::new(title).about("Lines stream over SSH. Nothing is installed or changed on the server."))
                .child(
                    div()
                        .flex()
                        .gap(px(14.))
                        .child(div().flex_1().child(Field::new("Host", self.host.clone())))
                        .child(div().w(px(90.)).child(Field::new("Port", self.port.clone())))
                        .child(div().w(px(180.)).child(Field::new("User", self.user.clone()))),
                )
                .child(
                    Field::new(
                        "Sign in with",
                        stack(10.)
                            .pt(px(3.))
                            .child(div().flex().gap(px(6.)).children(["SSH agent", "Key file", "Password"].into_iter().enumerate().map(
                                |(ix, name)| {
                                    Radio::new(("auth", ix), name, self.auth == ix).boxed().on_select(cx.listener(move |this, _: &(), _, cx| {
                                        this.auth = ix;
                                        this.asking = false;
                                        cx.notify();
                                    }))
                                },
                            )))
                            .child(match self.auth {
                                0 => div().text_color(t.muted).child("Uses the keys already unlocked in your SSH agent."),
                                1 => stack(6.)
                                    .child(div().flex().gap(px(8.)).child(self.key.clone()).child(
                                        Button::new("browse", "Browse")
                                            .size(ButtonSize::Medium)
                                            .aria_label("Browse for a private key file")
                                            .on_click(cx.listener(|this, _, _, cx| this.browse_key(cx))),
                                    ))
                                    .when(cfg!(target_os = "macos"), |this| {
                                        this.child(div().text_size(px(13.)).text_color(t.muted).child(
                                            "The .ssh folder is hidden. Press Command-Shift-Period in the file picker to show it.",
                                        ))
                                    }),
                                _ => div()
                                    .text_color(t.muted)
                                    .child("You’ll be asked for the password when you connect. You can save it in your system keychain."),
                            }),
                    ),
                )
                .child(Field::new("Folder to look in", self.folder.clone()))
                .child(if self.asking {
                    Message::new(
                        "Is this the right server?",
                        format!(
                            "You haven’t connected to {host} from this computer before. Compare this fingerprint with one from whoever runs the server."
                        ),
                    )
                    .tone(Tone::Callout)
                    .child(CodeBox::new("SHA256:[HOST KEY FINGERPRINT]").label("ED25519"))
                    .action(
                        Button::new("trust", "Trust and connect")
                            .primary()
                            .size(ButtonSize::Medium)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Screen::Files)))),
                    )
                    .action(Button::new("stop", "Don’t connect").size(ButtonSize::Medium).on_click(cx.listener(|this, _, _, cx| {
                        this.asking = false;
                        cx.notify();
                    })))
                    .into_any_element()
                } else {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .child(Button::new("connect", "Connect").primary().size(ButtonSize::Large).on_click(cx.listener(|this, _, _, cx| {
                            let blank = |input: &Entity<TextInput>| input.read(cx).text().trim().is_empty();
                            this.problem = match (blank(&this.host), blank(&this.user)) {
                                (true, _) => "Enter a host to connect to.".into(),
                                (_, true) => "Enter a user to sign in as.".into(),
                                _ => SharedString::default(),
                            };
                            this.asking = this.problem.is_empty();
                            cx.notify();
                        })))
                        .child(div().text_color(t.error).child(self.problem.clone()))
                        .into_any_element()
                })
        };

        page(cx)
            .child(
                Header::new("Add source").child(
                    Button::new("cancel", "Cancel")
                        .cancel()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Screen::Home)))),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        side_panel(cx)
                            .w(px(320.))
                            .px(px(20.))
                            .py(px(28.))
                            .gap(px(24.))
                            .child(
                                NavItem::new("local", "This computer", mode == Mode::Local)
                                    .note("Open files or a folder")
                                    .on_select(cx.listener(|this, _: &(), _, cx| {
                                        this.pick(Mode::Local, cx)
                                    })),
                            )
                            .child(
                                stack(2.)
                                    .child(
                                        div()
                                            .ml(px(12.))
                                            .mb(px(6.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("SSH servers"),
                                    )
                                    .children(servers)
                                    .child(
                                        NavItem::new("new", "New server", mode == Mode::New)
                                            .accent()
                                            .on_select(cx.listener(|this, _: &(), _, cx| {
                                                this.pick(Mode::New, cx)
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .mx(px(12.))
                                    .text_size(px(13.))
                                    .text_color(t.muted)
                                    .child(
                                        "Servers in your ~/.ssh/config appear here automatically.",
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("form")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .px(px(56.))
                            .py(px(36.))
                            .child(stack(28.).max_w(px(600.)).child(picker).child(body)),
                    ),
            )
    }
}

pub struct Files {
    store: Entity<Store>,
    path: Entity<TextInput>,
    find: Entity<TextInput>,
    sets: Vec<(FileSet, Vec<u32>)>,
    span: usize,
    follow: bool,
    reconnect: bool,
    _find: Subscription,
}

impl EventEmitter<Go> for Files {}

impl Files {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = cx.new(|cx| {
            TextInput::new("Folder", window, cx)
                .mono()
                .with_text("/var/log")
        });
        let find = cx.new(|cx| {
            TextInput::new("Find a log by name", window, cx)
                .icon(IconName::Search)
                .placeholder("Find a log by name")
        });
        let set =
            |name: &str, format: &str, covers: &str, open: bool, files: &[(&str, &str, u32)]| {
                let sizes: Vec<u32> = files.iter().map(|f| f.2).collect();
                let set = FileSet {
                    name: name.to_string().into(),
                    covers: covers.to_string().into(),
                    size: format!("{} MB", sizes.iter().sum::<u32>()).into(),
                    format: format.to_string().into(),
                    open,
                    files: files
                        .iter()
                        .map(|(name, covers, size)| RemoteFile {
                            name: name.to_string().into(),
                            covers: covers.to_string().into(),
                            size: format!("{size} MB").into(),
                            note: if name.ends_with(".gz") {
                                "Compressed"
                            } else {
                                ""
                            }
                            .into(),
                            on: open && !name.ends_with(".gz"),
                        })
                        .collect(),
                };
                (set, sizes)
            };
        Self {
            store,
            _find: cx.subscribe(&find, |_, _, _, cx| cx.notify()),
            path,
            find,
            sets: vec![
                set(
                    "payments",
                    "Logfmt",
                    "19 Dec to now",
                    true,
                    &[
                        ("payments.log", "12:48 to now", 48),
                        ("payments.log.1", "Today 03:10 to 12:48", 100),
                        ("payments.log.2.gz", "20 Dec to today 03:10", 9),
                        ("payments.log.3.gz", "19 to 20 Dec", 9),
                    ],
                ),
                set(
                    "syslog",
                    "Syslog",
                    "20 Dec to now",
                    true,
                    &[
                        ("syslog", "12:00 to now", 6),
                        ("syslog.1", "Yesterday 12:00 to 12:00", 14),
                        ("syslog.2.gz", "20 to 21 Dec", 2),
                    ],
                ),
                set(
                    "nginx access",
                    "Access log",
                    "21 Dec to now",
                    false,
                    &[
                        ("access.log", "Today", 212),
                        ("access.log.1", "Yesterday", 340),
                    ],
                ),
                set(
                    "nginx error",
                    "Not recognised",
                    "21 Dec to now",
                    false,
                    &[("error.log", "Today", 1), ("error.log.1", "Yesterday", 3)],
                ),
                set(
                    "auth",
                    "Syslog",
                    "20 Dec to now",
                    false,
                    &[("auth.log", "Today", 4)],
                ),
            ],
            span: 0,
            follow: true,
            reconnect: true,
        }
    }
}

impl Files {
    fn add(&mut self, cx: &mut Context<Self>) {
        let sets: Vec<_> = self
            .sets
            .iter()
            .map(|(set, _)| {
                (
                    set.name.clone(),
                    set.files.iter().filter(|f| f.on).count(),
                    set.format.clone(),
                )
            })
            .filter(|(_, files, _)| *files > 0)
            .collect();
        self.store.update(cx, |store, cx| {
            for (name, files, format) in sets {
                let format = if format == "Not recognised" {
                    "format not recognised".into()
                } else {
                    format
                };
                store.add_remote(name, files, format, cx);
            }
            if let Some(project) = store.current().map(|p| p.id) {
                store.open(project, None, cx);
            }
        });
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let find = self.find.read(cx).text().to_lowercase();
        let seen: Vec<usize> = (0..self.sets.len())
            .filter(|ix| {
                let set = &self.sets[*ix].0;
                std::iter::once(&set.name)
                    .chain(set.files.iter().map(|f| &f.name))
                    .any(|name| name.to_lowercase().contains(find.trim()))
            })
            .collect();
        let shown: Vec<_> = seen.iter().map(|ix| self.sets[*ix].0.clone()).collect();
        let picked: Vec<u32> = self
            .sets
            .iter()
            .flat_map(|(set, sizes)| {
                set.files
                    .iter()
                    .zip(sizes)
                    .filter(|(file, _)| file.on)
                    .map(|(_, size)| *size)
            })
            .collect();
        let megabytes: u32 = picked.iter().sum();
        let (summary, about) = match picked.len() {
            0 => (
                "Select a log to load".to_string(),
                "Rotated files are grouped with the log they came from.".to_string(),
            ),
            1 => (
                "1 file selected".to_string(),
                format!("{megabytes} MB on the server"),
            ),
            n => (
                format!("{n} files selected"),
                format!("{megabytes} MB on the server"),
            ),
        };
        let spans = [
            (
                "Last 10,000 lines",
                "Starts quickly. Older lines load as you scroll up".to_string(),
            ),
            (
                "Last 24 hours",
                "Reads only the files that cover this time".to_string(),
            ),
            (
                "Everything selected",
                if picked.is_empty() {
                    "Reads every selected file".to_string()
                } else {
                    format!("Reads all {megabytes} MB")
                },
            ),
        ];

        page(cx)
            .child(
                Header::new("Choose logs on prod-web-02")
                    .subtitle("Connected as deploy")
                    .leading(
                        Button::new("back", "Back")
                            .link()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Screen::Connect)))),
                    )
                    .child(
                        Button::new("cancel", "Cancel")
                            .cancel()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Screen::Home)))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        stack(18.)
                            .id("sets")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .px(px(28.))
                            .py(px(24.))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(10.))
                                    .child(div().flex_1().child(self.path.clone()))
                                    .child(div().w(px(300.)).child(self.find.clone())),
                            )
                            .child(if shown.is_empty() {
                                div()
                                    .child(format!(
                                        "No log in this folder has “{}” in its name.",
                                        self.find.read(cx).text()
                                    ))
                                    .into_any_element()
                            } else {
                                FileSetTable::new(shown)
                                    .on_event(cx.listener(
                                        move |this, event: &FileSetEvent, _, cx| {
                                            match *event {
                                                FileSetEvent::Expand { set, open } => {
                                                    this.sets[seen[set]].0.open = open
                                                }
                                                FileSetEvent::ToggleAll { on } => {
                                                    for &ix in &seen {
                                                        this.sets[ix]
                                                            .0
                                                            .files
                                                            .iter_mut()
                                                            .for_each(|f| f.on = on);
                                                    }
                                                }
                                                FileSetEvent::ToggleSet { set, on } => this.sets
                                                    [seen[set]]
                                                    .0
                                                    .files
                                                    .iter_mut()
                                                    .for_each(|f| f.on = on),
                                                FileSetEvent::ToggleFile { set, file, on } => {
                                                    this.sets[seen[set]].0.files[file].on = on
                                                }
                                            }
                                            cx.notify();
                                        },
                                    ))
                                    .into_any_element()
                            }),
                    )
                    .child(
                        stack(26.)
                            .flex_none()
                            .w(px(340.))
                            .h_full()
                            .p(px(28.))
                            .bg(t.chrome)
                            .border_l_1()
                            .border_color(t.line)
                            .child(
                                stack(4.)
                                    .child(
                                        div()
                                            .text_size(px(22.))
                                            .line_height(px(27.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(summary),
                                    )
                                    .child(div().text_color(t.muted).child(about)),
                            )
                            .child(
                                stack(14.)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("How far back to load"),
                                    )
                                    .children(spans.into_iter().enumerate().map(
                                        |(ix, (name, about))| {
                                            Radio::new(("span", ix), name, self.span == ix)
                                                .note(about)
                                                .on_select(cx.listener(
                                                    move |this, _: &(), _, cx| {
                                                        this.span = ix;
                                                        cx.notify();
                                                    },
                                                ))
                                        },
                                    )),
                            )
                            .child(
                                stack(10.)
                                    .child(
                                        Checkbox::new("follow", self.follow)
                                            .label("Follow new lines")
                                            .note("Keeps following when the log rotates")
                                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                                this.follow = *on;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Checkbox::new("reconnect", self.reconnect)
                                            .label("Reconnect if the connection drops")
                                            .note("Fetches the lines missed in between")
                                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                                this.reconnect = *on;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .when(!picked.is_empty(), |this| {
                                this.child(
                                    div().flex().child(
                                        Button::new(
                                            "load",
                                            format!(
                                                "Add to {}",
                                                self.store.read(cx).current_name()
                                            ),
                                        )
                                        .primary()
                                        .icon(IconName::Plus)
                                        .size(ButtonSize::Large)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.add(cx);
                                                cx.emit(Go(Screen::Viewer))
                                            }),
                                        ),
                                    ),
                                )
                            }),
                    ),
            )
    }
}

pub struct States;

impl EventEmitter<Go> for States {}

fn case(title: &'static str, content: impl IntoElement) -> gpui::Div {
    stack(10.)
        .flex_1()
        .min_w_0()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(content)
}

fn log(
    rows: &[(&'static str, Option<u16>, &'static str, &'static str, bool)],
    cx: &App,
) -> gpui::Div {
    let t = cx.theme().clone();
    let levels = cx.global::<LevelSet>().clone();
    stack(0.)
        .font_family(t.mono_font.clone())
        .text_size(px(12.5))
        .children(rows.iter().map(|(time, severity, message, fields, band)| {
            let badge = match severity.and_then(|n| levels.resolve(&Severity::Number(n)).cloned()) {
                Some(level) => LevelBadge::new(&level, &t),
                None => LevelBadge::unknown("Plain"),
            };
            div()
                .flex()
                .items_center()
                .h(px(26.))
                .px(px(12.))
                .when(*band, |this| this.bg(t.band))
                .child(
                    div()
                        .w(px(92.))
                        .when(severity.is_none(), |this| this.text_color(t.muted))
                        .child(*time),
                )
                .child(div().flex().w(px(74.)).pl(px(5.)).child(badge))
                .child(
                    div()
                        .when(severity.is_none(), |this| this.pl(px(18.)))
                        .child(*message),
                )
                .child(div().pl(px(12.)).text_color(t.muted).child(*fields))
        }))
}

impl Render for States {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let boxed = || {
            stack(0.)
                .w_full()
                .bg(t.ground)
                .border_1()
                .border_color(t.line)
        };
        let pair = |a: gpui::Div, b: gpui::Div| div().flex().gap(px(40.)).child(a).child(b);
        let noop = |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| {};
        let go =
            |screen: Screen| cx.listener(move |_, _: &gpui::ClickEvent, _, cx| cx.emit(Go(screen)));
        div()
            .id("states")
            .size_full()
            .overflow_y_scroll()
            .bg(t.chrome)
            .px(px(48.))
            .py(px(40.))
            .child(
                stack(36.)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .child(div().flex_1().child(PageTitle::new("When things change or fail")))
                            .child(Button::new("home", "All sources").on_click(go(Screen::Home))),
                    )
                    .child(pair(
                        case(
                            "The SSH connection drops",
                            boxed()
                                .child(
                                    Banner::new("Lost connection to prod-web-02.")
                                        .detail("Trying again in 8 seconds.")
                                        .child(Button::new("retry", "Try now").on_click(noop))
                                        .child(Button::new("stop", "Stop following").quiet().on_click(noop)),
                                )
                                .child(log(
                                    &[
                                        ("14:31:50", Some(20), "job finished", "job=capture-702 took=211ms", false),
                                        ("14:32:04", Some(20), "job finished", "job=capture-455 took=96ms", true),
                                    ],
                                    cx,
                                )),
                        ),
                        case(
                            "The log rotates while you follow it",
                            boxed()
                                .child(log(&[("14:59:58", Some(20), "payment authorized", "order=88512 gateway=south ms=188", false)], cx))
                                .child(Marker::new("checkout-api.log became checkout-api.log.1 at 15:00:00"))
                                .child(log(
                                    &[
                                        ("15:00:01", Some(20), "payment authorized", "order=88513 gateway=north ms=240", true),
                                        ("15:00:06", Some(10), "price cache hit", "cart=c4410 items=3", true),
                                    ],
                                    cx,
                                )),
                        ),
                    ))
                    .child(pair(
                        case(
                            "Some lines don’t fit the format",
                            boxed()
                                .child(log(
                                    &[
                                        ("14:10:42", Some(40), "payment gateway timed out", "order=88450", false),
                                        ("14:10:42", None, "at Gateway.charge (gateway.js:118)", "", false),
                                        ("14:10:42", None, "at Checkout.submit (checkout.js:64)", "", false),
                                    ],
                                    cx,
                                ))
                                .child(
                                    Footnote::new("2 lines aren’t JSON. They’re kept as plain text with the line above.")
                                        .child(Button::new("unfit", "Show these lines").on_click(noop))
                                        .child(Button::new("format", "Change format").link().on_click(go(Screen::Settings))),
                                ),
                        ),
                        case(
                            "The server’s identity has changed",
                            Message::new(
                                "Not connected: prod-web-02 has a different key",
                                "The server may have been rebuilt, or something may be intercepting the connection. Check with whoever runs it, then remove the old key from ~/.ssh/known_hosts to connect again.",
                            )
                            .tone(Tone::Danger)
                            .action(Button::new("compare", "Compare keys").primary().size(ButtonSize::Medium).on_click(noop))
                            .action(Button::new("close", "Close").size(ButtonSize::Medium).on_click(noop)),
                        ),
                    ))
                    .child(pair(
                        case(
                            "You can’t read the file",
                            Message::new(
                                "deploy can’t read auth.log",
                                "On prod-web-02, this file is open only to the adm group. Sign in as a user in that group, or ask an administrator to add deploy to it.",
                            )
                            .action(Button::new("other", "Use another sign-in").primary().size(ButtonSize::Medium).on_click(go(Screen::Connect)))
                            .action(Button::new("skip", "Skip this file").size(ButtonSize::Medium).on_click(noop)),
                        ),
                        case(
                            "Nothing is open yet",
                            Message::new(
                                "Open a log to start",
                                "Drop files here, or stream them from a server. Rotated files join up into one timeline.",
                            )
                            .action(Button::new("open", "Open files").primary().size(ButtonSize::Medium).on_click(noop))
                            .action(Button::new("ssh", "Connect over SSH").size(ButtonSize::Medium).on_click(go(Screen::Connect))),
                        ),
                    )),
            )
    }
}
