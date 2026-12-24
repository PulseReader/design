use std::collections::HashSet;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, FontWeight, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use pulse_design::*;

use crate::{
    Go, Screen,
    screens::{page, stack, theme_button},
    store::{PLACES, Source, Store, UNMAPPED},
};

const REPOSITORY: &str = "[YOUR REPO]";

pub struct Home {
    store: Entity<Store>,
    find: Entity<TextInput>,
    folded: HashSet<usize>,
    folded_sources: HashSet<(usize, usize)>,
    creating: Option<Entity<ProjectForm>>,
    asking: Option<Entity<ConfirmDialog>>,
    reporting: Option<Entity<FeedbackDialog>>,
    draft: Feedback,
    sent: Option<SharedString>,
    undo: FocusHandle,
    moving: Option<usize>,
    _form: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<Go> for Home {}

impl Home {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = "Find a project, source or log";
        let find = cx.new(|cx| {
            TextInput::new(hint, window, cx)
                .icon(IconName::Search)
                .placeholder(hint)
        });
        let subscriptions = [
            cx.subscribe(&find, |_, _, _, cx| cx.notify()),
            cx.observe(&store, |_, _, cx| cx.notify()),
        ];
        Self {
            store,
            find,
            folded: HashSet::new(),
            folded_sources: HashSet::new(),
            creating: None,
            asking: None,
            reporting: None,
            draft: Feedback::default(),
            sent: None,
            undo: cx.focus_handle(),
            moving: None,
            _form: None,
            _subscriptions: subscriptions,
        }
    }

    fn close_forms(&mut self, cx: &mut Context<Self>) {
        self.creating = None;
        self.asking = None;
        self.reporting = None;
        self.moving = None;
        self._form = None;
        cx.notify();
    }

    fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_forms(cx);
        let names = self.store.read(cx).names(None);
        let form = cx.new(|cx| ProjectForm::new(names, window, cx));
        self._form = Some(
            cx.subscribe_in(&form, window, |this, _, event, window, cx| {
                if let ProjectFormEvent::Submitted(name) = event {
                    this.store
                        .update(cx, |store, cx| store.create_project(name.clone(), cx));
                    this.find.update(cx, |find, cx| find.set_text("", cx));
                }
                this.close_forms(cx);
                window.blur(cx);
            }),
        );
        self.creating = Some(form);
    }

    fn ask_to_remove(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_forms(cx);
        let store = self.store.read(cx);
        let Some(source) = store.sources.iter().find(|s| s.id == id) else {
            return;
        };
        let (name, place) = (source.name.clone(), source.place_name());
        let project = store.name_of(source.project);
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                format!("Remove {name} from {project}?"),
                format!("This removes the log on {place} and its filters from the project. Its files are not deleted."),
                "Remove log",
                window,
                cx,
            )
        });
        self._form = Some(cx.subscribe_in(&dialog, window, move |this, _, event, window, cx| {
            if *event == ConfirmDialogEvent::Confirmed {
                this.store.update(cx, |store, cx| {
                    store.change(
                        format!("{name} on {place} was removed from {project}. Its files are untouched."),
                        cx,
                        |store| store.sources.retain(|s| s.id != id),
                    )
                });
                window.focus(&this.undo, cx);
            }
            this.close_forms(cx);
        }));
        self.asking = Some(dialog);
    }

    fn ask_to_remove_source(
        &mut self,
        project: usize,
        place: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_forms(cx);
        let store = self.store.read(cx);
        let logs = store.sources_of(project).filter(|s| s.place == place);
        let (name, logs) = (PLACES[place].0, count(logs.count(), "log"));
        let from = store.name_of(project);
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                format!("Remove {name} from {from}?"),
                format!("This removes the source, its {logs} and their filters from the project. The files on {name} are not deleted."),
                format!("Remove source and {logs}"),
                window,
                cx,
            )
        });
        self._form = Some(
            cx.subscribe_in(&dialog, window, move |this, _, event, window, cx| {
                if *event == ConfirmDialogEvent::Confirmed {
                    this.store.update(cx, |store, cx| {
                        store.change(
                            format!("{name} and its {logs} were removed from {from}. The files are untouched."),
                            cx,
                            |store| {
                                store
                                    .sources
                                    .retain(|s| s.project != project || s.place != place)
                            },
                        )
                    });
                    window.focus(&this.undo, cx);
                }
                this.close_forms(cx);
            }),
        );
        self.asking = Some(dialog);
    }

    fn start_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_forms(cx);
        let draft = self.draft.clone();
        let dialog = cx.new(|cx| FeedbackDialog::new(REPOSITORY, draft, window, cx));
        self._form = Some(cx.subscribe(&dialog, |this, _, event, cx| {
            match event {
                FeedbackDialogEvent::Submitted(feedback) => {
                    let (kind, title) = (feedback.kind, &feedback.title);
                    let text = format!(
                        "{} “{title}” was created as issue [#NUMBER] in {REPOSITORY} on GitHub.",
                        kind.name()
                    );
                    this.sent = Some(text.into());
                    this.draft = Feedback {
                        kind,
                        include_details: feedback.include_details,
                        ..Feedback::default()
                    };
                }
                FeedbackDialogEvent::Cancelled(draft) => this.draft = draft.clone(),
            }
            this.close_forms(cx);
        }));
        self.reporting = Some(dialog);
    }

    fn on_project(&mut self, project: usize, event: ProjectEvent, cx: &mut Context<Self>) {
        match event {
            ProjectEvent::Fold { open: true } => _ = self.folded.remove(&project),
            ProjectEvent::Fold { open: false } => _ = self.folded.insert(project),
            ProjectEvent::Open => {
                self.store
                    .update(cx, |store, cx| store.open(project, None, cx));
                cx.emit(Go(Screen::Viewer));
            }
            ProjectEvent::Settings => {
                self.store
                    .update(cx, |store, cx| store.use_project(project, cx));
                cx.emit(Go(Screen::Settings));
            }
        }
        cx.notify();
    }

    fn on_source(
        &mut self,
        project: usize,
        place: usize,
        event: SourceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SourceEvent::Fold { open: true } => _ = self.folded_sources.remove(&(project, place)),
            SourceEvent::Fold { open: false } => _ = self.folded_sources.insert((project, place)),
            SourceEvent::Remove => self.ask_to_remove_source(project, place, window, cx),
            _ => {}
        }
        cx.notify();
        self.store.update(cx, |store, cx| match event {
            SourceEvent::Fold { .. } | SourceEvent::Remove => {}
            SourceEvent::Connect(on) => store.connect(project, place, on, cx),
            SourceEvent::Select(on) => {
                for log in &mut store.sources {
                    if log.project == project && log.place == place {
                        log.ticked = on;
                    }
                }
                cx.notify();
            }
        });
    }

    fn on_log(&mut self, id: usize, event: &LogEvent, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let Some(source) = store.sources.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        let targets: Vec<_> = store
            .projects
            .iter()
            .filter(|p| p.id != source.project)
            .map(|p| (p.id, p.name.clone()))
            .collect();
        self.store.update(cx, |store, cx| match event {
            LogEvent::Select(on) => store
                .sources
                .iter_mut()
                .filter(|s| s.id == id)
                .for_each(|s| s.ticked = *on),
            LogEvent::Open => store.open(source.project, Some(vec![id]), cx),
            LogEvent::MoveTo(ix) => {
                if let Some((target, name)) = targets.get(*ix) {
                    store.change(
                        format!("{} was moved to {name}.", source.name),
                        cx,
                        |store| {
                            store
                                .sources
                                .iter_mut()
                                .filter(|s| s.id == id)
                                .for_each(|s| s.project = *target)
                        },
                    );
                }
            }
            LogEvent::Move | LogEvent::Remove => {}
        });
        match event {
            LogEvent::Open => cx.emit(Go(Screen::Viewer)),
            LogEvent::Move => {
                let moving = (self.moving != Some(id)).then_some(id);
                self.close_forms(cx);
                self.moving = moving;
            }
            LogEvent::MoveTo(_) => self.close_forms(cx),
            LogEvent::Remove => self.ask_to_remove(id, window, cx),
            _ => {}
        }
        cx.notify();
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let store = self.store.read(cx);
        let find = self.find.read(cx).text().trim().to_lowercase();
        let any = !store.is_blank();
        let sources_and_logs = |logs: &[&Source]| {
            let sources: HashSet<_> = logs.iter().map(|s| (s.project, s.place)).collect();
            format!(
                "{}, {}",
                count(sources.len(), "source"),
                count(logs.len(), "log")
            )
        };
        let kept: Vec<_> = store.sources.iter().collect();
        let summary = format!(
            "{}, {}",
            count(store.projects.len(), "project"),
            sources_and_logs(&kept)
        );
        let picked: Vec<usize> = store
            .sources
            .iter()
            .filter(|s| s.live && s.ticked)
            .map(|s| s.id)
            .collect();
        let picked_project = store
            .sources
            .iter()
            .find(|s| s.live && s.ticked)
            .map(|s| s.project);

        let mut sections = Vec::new();
        for project in store.projects.iter().filter(|_| any) {
            let matches = |text: &str| find.is_empty() || text.to_lowercase().contains(&find);
            let all: Vec<_> = store.sources_of(project.id).collect();
            let seen: Vec<_> = all
                .iter()
                .filter(|s| matches(&format!("{} {} {}", s.name, s.place_name(), project.name)))
                .collect();
            if !matches(&project.name) && seen.is_empty() {
                continue;
            }
            let id = project.id;
            let up = all.iter().filter(|s| s.live).count();
            let open = !find.is_empty() || !self.folded.contains(&id);
            let status = if all.is_empty() {
                "Empty".to_string()
            } else {
                sources_and_logs(&all)
            };
            let down: HashSet<_> = all.iter().filter(|s| !s.live).map(|s| s.place).collect();
            let trouble = (!down.is_empty())
                .then(|| format!("{} disconnected", count(down.len(), "source")).into());
            let targets: Vec<SharedString> = store.names(Some(id));
            sections.push(
                stack(0.)
                    .child(
                        ProjectHeading::new(format!("project-{id}"), project.name.clone(), status)
                            .trouble(trouble)
                            .open(open)
                            .settings(id != UNMAPPED)
                            .can_open(up > 0)
                            .on_event(cx.listener(move |this, event: &ProjectEvent, _, cx| this.on_project(id, *event, cx))),
                    )
                    .when(open && all.is_empty(), |this| {
                        this.child(
                            div()
                                .py(px(14.))
                                .pl(px(12.))
                                .text_color(t.muted)
                                .child(if id == UNMAPPED {
                                    "No sources here. When you delete a project, its sources move here."
                                } else {
                                    "No sources yet. Use Add source at the top, or move a log here from another project."
                                }),
                        )
                    })
                    .when(open, |this| {
                        this.children((0..PLACES.len()).filter_map(|place| {
                            let logs: Vec<_> = seen.iter().filter(|s| s.place == place).collect();
                            let first = logs.first()?;
                            let link = if first.live {
                                LinkState::Connected
                            } else {
                                LinkState::Disconnected
                            };
                            let whole = all.iter().filter(|s| s.place == place);
                            let ticked = whole.clone().filter(|s| s.ticked).count();
                            let unfolded = !find.is_empty()
                                || !self.folded_sources.contains(&(id, place));
                            let heading = SourceHeading::new(
                                format!("source-{id}-{place}"),
                                first.place_name(),
                                first.status(),
                                link,
                            )
                            .open(unfolded)
                            .logs(whole.clone().count())
                            .remote(place > 0)
                            .selected(Check::of(ticked, whole.count()))
                            .on_event(cx.listener(move |this, event: &SourceEvent, window, cx| {
                                this.on_source(id, place, *event, window, cx)
                            }));
                            let count_here = logs.len();
                            let logs = if unfolded { logs } else { Vec::new() };
                            Some(stack(0.).pt(px(12.)).child(heading).children(
                                logs.into_iter().enumerate().map(|(ix, log)| {
                                    let log_id = log.id;
                                    LogEntry::new(
                                        format!("log-{log_id}"),
                                        log.name.clone(),
                                        format!("{}, {}", count(log.files, "file"), log.format),
                                    )
                                    .source(log.place_name(), link)
                                    .status(match (link.is_down(), place) {
                                        (true, _) => "Disconnected",
                                        (false, 0) => "Following",
                                        (false, _) => "Streaming",
                                    })
                                    .last(ix + 1 == count_here)
                                    .selected(log.ticked)
                                    .can_move(!targets.is_empty())
                                    .when(self.moving == Some(log_id), |this| {
                                        this.moving(targets.clone())
                                    })
                                    .filters(log.filters.clone())
                                    .on_event(cx.listener(
                                        move |this, event: &LogEvent, window, cx| {
                                            this.on_log(log_id, event, window, cx)
                                        },
                                    ))
                                }),
                            ))
                        }))
                    }),
            );
        }
        let none = any && sections.is_empty();
        let undo = store.undo_text();
        let go =
            |screen: Screen| cx.listener(move |_, _: &gpui::ClickEvent, _, cx| cx.emit(Go(screen)));

        page(cx)
            .child(
                Header::new("PulseReader")
                    .leading(Logo::new())
                    .child(Button::new("states", "Problems").quiet().on_click(go(Screen::States)))
                    .child(
                        div().font_weight(FontWeight::MEDIUM).child(
                            Button::new("help", "Help and feedback")
                                .quiet()
                                .icon(IconName::Help)
                                .on_click(cx.listener(|this, _, window, cx| this.start_report(window, cx))),
                        ),
                    )
                    .child(theme_button(cx))
                    .when(any, |this| this.child(Button::new("add", "Add source").icon(IconName::Plus).primary().on_click(go(Screen::Connect)))),
            )
            .child(
                div().id("page").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().items_center().child(
                    stack(26.)
                        .w_full()
                        .max_w(px(1280.))
                        .px(px(48.))
                        .py(px(32.))
                        .when(any, |this| {
                            this.child(
                                div()
                                    .flex()
                                    .items_end()
                                    .gap(px(14.))
                                    .child(div().flex_1().child(PageTitle::new("Your sources").about(summary)))
                                    .child(div().w(px(280.)).child(self.find.clone()))
                                    .child(
                                        Button::new("new", "New project")
                                            .icon(IconName::Plus)
                                            .size(ButtonSize::Medium)
                                            .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
                                    )
                                    .child(match picked_project {
                                        None => div().py(px(8.)).text_color(t.muted).child("Tick logs to open them together").into_any_element(),
                                        Some(project) => {
                                            let label = if picked.len() == 1 { "Open 1 log".to_string() } else { format!("Open {} logs together", picked.len()) };
                                            Button::new("open", label)
                                                .primary()
                                                .size(ButtonSize::Medium)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.store.update(cx, |store, cx| store.open(project, Some(picked.clone()), cx));
                                                    cx.emit(Go(Screen::Viewer));
                                                }))
                                                .into_any_element()
                                        }
                                    }),
                            )
                        })
                        .children(self.creating.clone())
                        .when_some(undo, |this, text| {
                            this.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .px(px(14.))
                                    .py(px(8.))
                                    .bg(t.band)
                                    .rounded(px(6.))
                                    .child(text)
                                    .child(Button::new("undo", "Undo").link().focus_handle(&self.undo).on_click(cx.listener(|this, _, _, cx| {
                                        this.store.update(cx, |store, cx| store.undo(cx))
                                    }))),
                            )
                        })
                        .when_some(self.sent.clone(), |this, text| {
                            this.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .px(px(14.))
                                    .py(px(8.))
                                    .bg(t.band)
                                    .rounded(px(6.))
                                    .child(div().flex_1().min_w_0().child(text))
                                    .child(Button::new("dismiss", "Dismiss").link().on_click(cx.listener(|this, _, _, cx| {
                                        this.sent = None;
                                        cx.notify();
                                    }))),
                            )
                        })
                        .children(sections)
                        .when(none, |this| {
                            this.child(format!("No project, source or log has “{}” in its name.", self.find.read(cx).text()))
                        })
                        .when(!any && self.creating.is_none(), |this| {
                            this.child(PageTitle::new("Create a project to start").about(
                                "A project keeps related logs together, with its own formats and levels. Add files from this computer or a server to it.",
                            ))
                            .child(
                                div().flex().child(
                                    Button::new("first", "New project")
                                        .icon(IconName::Plus)
                                        .primary()
                                        .size(ButtonSize::Medium)
                                        .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
                                ),
                            )
                        }),
                ),
            )
            .children(self.asking.clone())
            .children(self.reporting.clone())
    }
}
