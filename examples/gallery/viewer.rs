use std::{collections::HashSet, rc::Rc, time::Duration};

use gpui::{
    Context, Entity, EventEmitter, Focusable, Pixels, SharedString, Subscription, Task, Window,
    div, prelude::*, px,
};
use pulse_design::*;

use crate::{
    Go, Screen,
    demo::{Generator, LOGS, Log, START},
    screens::theme_button,
    store::{Opened, Store, UNMAPPED},
};

const BIN: Millis = 2 * MINUTE;

struct Open {
    log: &'static Log,
    place: &'static str,
}

struct Around {
    around: Surroundings,
    anchor: u128,
    origin: u128,
    back: Selection,
}

pub struct Viewer {
    store: Entity<Store>,
    open: Vec<Open>,
    lines: Vec<Rc<LogLine>>,
    generator: Generator,
    search: Entity<SearchBar>,
    range: Entity<TimeRange>,
    zone: Entity<ZoneSwitch>,
    timeline: Entity<Timeline>,
    table: Entity<LogTable>,
    hidden_files: HashSet<SharedString>,
    hidden_levels: HashSet<String>,
    counts: Vec<(Level, usize)>,
    shown: usize,
    matches: Vec<u128>,
    around: Option<Around>,
    missed: usize,
    side_width: Pixels,
    side_open: bool,
    detail_width: Pixels,
    _subscriptions: Vec<Subscription>,
    _stream: Task<()>,
}

impl EventEmitter<Go> for Viewer {}

impl Viewer {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut generator = Generator::new();
        let lines: Vec<_> = generator.history().into_iter().map(Rc::new).collect();
        let now = lines.last().map_or(START, |line| line.at);
        let range = cx.new(|cx| TimeRange::new(START, now, Clock::UTC, window, cx));
        let zone = cx.new(|_| ZoneSwitch::new(Clock::UTC, now));
        let search = cx.new(|cx| {
            SearchBar::new(window, cx)
                .leading(range.clone())
                .leading(zone.clone())
        });
        search.update(cx, |search, cx| {
            search.set_history(
                QueryHistory {
                    saved: vec![SavedQuery::new("level=Error gateway=north")],
                    recent: ["gateway", "reason=gateway_timeout", "level=Warn attempt=2"]
                        .map(SavedQuery::new)
                        .into(),
                },
                cx,
            )
        });
        let timeline = cx.new(|_| Timeline::new(Clock::UTC));
        let table = cx.new(|cx| LogTable::new(Clock::UTC, cx));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event, cx| match event {
                SearchBarEvent::Changed => this.filters_changed(cx),
                SearchBarEvent::Next => this.step(true, cx),
                SearchBarEvent::Previous => this.step(false, cx),
                SearchBarEvent::HistoryChanged => {}
            }),
            cx.subscribe(&range, |this, _, TimeRangeEvent::Changed(selection), cx| {
                this.around = None;
                this.timeline
                    .update(cx, |timeline, cx| timeline.set_selection(*selection, cx));
                this.refilter(cx);
            }),
            cx.subscribe(&timeline, |this, _, event: &TimelineEvent, cx| {
                if let TimelineEvent::Changed(selection) = event {
                    this.around = None;
                    this.range
                        .update(cx, |range, cx| range.set_selection(*selection, cx));
                    this.refilter(cx);
                }
            }),
            cx.subscribe(&zone, |this, _, ZoneSwitchEvent::Changed(clock), cx| {
                this.set_clock(*clock, cx)
            }),
            cx.subscribe(&table, |_, _, _, cx| cx.notify()),
            cx.subscribe(&store, |this, _, _: &Opened, cx| this.load(cx)),
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.observe_global::<LevelSet>(|this, cx| {
                this.refresh_timeline(cx);
                this.refilter(cx);
            }),
        ];
        let stream = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1_700))
                    .await;
                if this.update(cx, |this, cx| this.receive(cx)).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            store,
            open: Vec::new(),
            lines,
            generator,
            search,
            range,
            zone,
            timeline,
            table,
            hidden_files: HashSet::new(),
            hidden_levels: HashSet::new(),
            counts: Vec::new(),
            shown: 0,
            matches: Vec::new(),
            around: None,
            missed: 0,
            side_width: px(252.),
            side_open: true,
            detail_width: px(320.),
            _subscriptions: subscriptions,
            _stream: stream,
        };
        this.load(cx);
        this
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.start_search(window, cx));
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let (shown, partial) = self.store.read(cx).shown();
        let filters = if shown.len() == 1 {
            shown[0].filters.join(" ")
        } else {
            String::new()
        };
        let text = if partial {
            filters
        } else {
            "gateway".to_string()
        };
        self.open = Vec::new();
        for source in shown {
            if let Some(log) = LOGS.iter().find(|log| source.name == log.name)
                && self.open.iter().all(|open| open.log.name != log.name)
            {
                self.open.push(Open {
                    log,
                    place: source.place_name(),
                });
            }
        }
        self.missed = 0;
        self.around = None;
        self.hidden_files.clear();
        self.hidden_levels.clear();
        self.table
            .update(cx, |table, cx| table.set_following(false, cx));
        self.refresh_timeline(cx);
        self.select_range(
            Selection {
                from: LOGS[0].files[3].start,
                to: None,
            },
            cx,
        );
        self.search
            .update(cx, |search, cx| search.set_text(text, cx));
        self.refilter(cx);
        let late = |line: &&LogRow| matches!(line, LogRow::Line(line) if line.at > START + 14_900 * SECOND);
        let rows = self.table.read(cx).rows();
        let start_on = rows
            .iter()
            .filter(late)
            .filter(|row| matches!(row, LogRow::Line(line) if is_error(line, cx)))
            .nth(2)
            .or_else(|| rows.iter().filter(late).nth(2))
            .or(rows.last())
            .and_then(|row| match row {
                LogRow::Line(line) => Some(line.id),
                LogRow::Marker(_) => None,
            });
        if let Some(id) = start_on {
            self.table.update(cx, |table, cx| table.reveal(id, cx));
        }
        cx.notify();
    }

    fn is_open(&self, line: &LogLine) -> bool {
        self.open.iter().any(|open| line.source == open.log.name)
    }

    fn now(&self) -> Millis {
        self.lines.last().map_or(START, |line| line.at)
    }

    fn select_range(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.range
            .update(cx, |range, cx| range.set_selection(selection, cx));
        self.timeline
            .update(cx, |timeline, cx| timeline.set_selection(selection, cx));
    }

    fn show_around(&mut self, line: &LogLine, cx: &mut Context<Self>) {
        let around = Surroundings::new(line.at);
        match &mut self.around {
            Some(held) => held.anchor = line.id,
            None => {
                self.around = Some(Around {
                    around,
                    anchor: line.id,
                    origin: line.id,
                    back: self.range.read(cx).selection(),
                })
            }
        }
        self.resize_around(around, cx);
    }

    fn resize_around(&mut self, around: Surroundings, cx: &mut Context<Self>) {
        let Some(held) = &mut self.around else {
            return;
        };
        held.around = around;
        let table = self.table.read(cx);
        let line = table
            .selected()
            .filter(|line| around.selection().contains(line.at))
            .map_or(held.anchor, |line| line.id);
        self.select_range(around.selection(), cx);
        self.refilter(cx);
        self.table.update(cx, |table, cx| table.reveal(line, cx));
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.around.take() {
            self.select_range(held.back, cx);
            self.refilter(cx);
            self.table
                .update(cx, |table, cx| table.reveal(held.origin, cx));
        }
    }

    fn filters_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.around.take() {
            self.select_range(held.back, cx);
        }
        self.refilter(cx);
    }

    fn set_clock(&mut self, clock: Clock, cx: &mut Context<Self>) {
        self.range
            .update(cx, |range, cx| range.set_clock(clock, cx));
        self.timeline
            .update(cx, |timeline, cx| timeline.set_clock(clock, cx));
        self.table
            .update(cx, |table, cx| table.set_clock(clock, cx));
        cx.notify();
    }

    fn receive(&mut self, cx: &mut Context<Self>) {
        let line = Rc::new(self.generator.next());
        self.lines.push(line.clone());
        let now = self.now();
        self.range.update(cx, |range, _| range.set_span(START, now));
        self.zone.update(cx, |zone, cx| zone.set_now(now, cx));
        self.refresh_timeline(cx);
        if self.is_open(&line) && !self.table.read(cx).is_following() {
            self.missed += 1;
        }
        self.refilter(cx);
    }

    fn refresh_timeline(&mut self, cx: &mut Context<Self>) {
        let end = self.now() + SECOND;
        let lanes = self
            .open
            .iter()
            .map(|open| open.log)
            .map(|log| TimelineLane {
                name: log.name.into(),
                files: log
                    .files
                    .iter()
                    .enumerate()
                    .map(|(ix, file)| {
                        let stop = log.files.get(ix + 1).map_or(end, |next| next.start);
                        let lines = self.lines.iter().filter(|line| line.file == file.name);
                        TimelineFile {
                            label: file_label(file.name).to_string().into(),
                            start: file.start,
                            end: stop,
                            bins: bin_lines(
                                file.start,
                                stop,
                                BIN,
                                lines.map(|line| (line.at, is_error(line, cx))),
                            ),
                            enabled: !self.hidden_files.contains(file.name),
                        }
                    })
                    .collect(),
            })
            .collect();
        self.timeline
            .update(cx, |timeline, cx| timeline.set_lanes(lanes, cx));
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let options = self.search.read(cx).options().clone();
        let selection = self.range.read(cx).selection();
        let levels = cx.global::<LevelSet>().clone();
        let is_field = |name: &str| {
            name == "level"
                || about_message(name)
                || self
                    .lines
                    .iter()
                    .take(400)
                    .any(|line| line.fields.iter().any(|(k, _)| k == name))
        };
        let query = parse_query(&options.text, is_field);
        let ignored = self.around.is_some();

        let level_of = |line: &LogLine| {
            line.severity
                .as_ref()
                .and_then(|severity| levels.resolve(severity))
        };
        let fits = |line: &LogLine| {
            self.is_open(line)
                && selection.contains(line.at)
                && (ignored || !self.hidden_files.contains(&line.file))
                && (ignored || query.terms.iter().all(|term| match term.field.as_str() {
                    "level" => level_of(line).is_some_and(|level| {
                        if term.op.compares() {
                            levels
                                .resolve(&Severity::Name(term.value.clone()))
                                .is_some_and(|wanted| {
                                    term.op.allows(level.severity.cmp(&wanted.severity))
                                })
                        } else {
                            term.fits(&level.name)
                        }
                    }),
                    field if about_message(field) && !term.op.compares() => {
                        find_all(&line.message, &term.value, options.match_case).is_empty()
                            == (term.op == Op::Not)
                    }
                    field => line.fields.iter().any(|(k, v)| k == field && term.fits(v)),
                }))
        };
        let in_range: Vec<_> = self
            .lines
            .iter()
            .filter(|line| fits(line))
            .cloned()
            .collect();
        self.counts = levels
            .iter()
            .rev()
            .map(|level| {
                (
                    level.clone(),
                    in_range
                        .iter()
                        .filter(|line| level_of(line) == Some(level))
                        .count(),
                )
            })
            .collect();
        let visible: Vec<_> = in_range
            .into_iter()
            .filter(|line| {
                ignored || level_of(line).is_none_or(|level| !self.hidden_levels.contains(&level.name))
            })
            .collect();

        let needle = if options.regex {
            query.text.clone()
        } else {
            phrase(&query.text).into_owned()
        };
        let pattern = options.regex.then(|| {
            regex::RegexBuilder::new(&needle)
                .case_insensitive(!options.match_case)
                .build()
        });
        let invalid = matches!(pattern, Some(Err(_)));
        let pattern = pattern.and_then(Result::ok);
        let find = move |text: &str| match &pattern {
            Some(pattern) => pattern
                .find_iter(text)
                .map(|found| found.range())
                .filter(|r| !r.is_empty())
                .collect(),
            None if options.regex => Vec::new(),
            None => find_all(text, &needle, options.match_case),
        };
        let hit = |line: &LogLine| {
            !find(&line.message).is_empty() || !find(&line.fields_text()).is_empty()
        };
        self.matches = if ignored {
            Vec::new()
        } else if query.text.is_empty() {
            if query.terms.is_empty() {
                Vec::new()
            } else {
                visible.iter().map(|line| line.id).collect()
            }
        } else {
            visible
                .iter()
                .filter(|line| hit(line))
                .map(|line| line.id)
                .collect()
        };
        let matched = if invalid {
            MatchCount::InvalidPattern
        } else if ignored || options.text.trim().is_empty() {
            MatchCount::None
        } else {
            MatchCount::Found(self.matches.len())
        };
        let rows: Vec<_> = if options.only_matches && matches!(matched, MatchCount::Found(_)) {
            let matches: HashSet<_> = self.matches.iter().collect();
            visible
                .into_iter()
                .filter(|line| matches.contains(&line.id))
                .map(LogRow::Line)
                .collect()
        } else {
            visible.into_iter().map(LogRow::Line).collect()
        };
        self.shown = rows.len();
        self.search
            .update(cx, |search, cx| search.set_matches(matched, cx));
        self.table.update(cx, |table, cx| {
            table.set_highlighter((!query.text.is_empty()).then(|| Rc::new(find) as Rc<_>), cx);
            table.set_rows(rows, cx);
        });
        cx.notify();
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        let current = self.table.read(cx).last_selected();
        let next = match current {
            Some(id) if forward => self
                .matches
                .iter()
                .find(|m| **m > id)
                .or(self.matches.first()),
            Some(id) => self
                .matches
                .iter()
                .rev()
                .find(|m| **m < id)
                .or(self.matches.last()),
            None => self.matches.first(),
        };
        if let Some(id) = next.copied() {
            self.table.update(cx, |table, cx| table.reveal(id, cx));
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.around = None;
        self.hidden_files.clear();
        self.hidden_levels.clear();
        self.select_range(Selection::everything(START), cx);
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.refresh_timeline(cx);
    }

    fn places(&self) -> Vec<Place> {
        let mut places: Vec<Place> = Vec::new();
        for Open { log, place } in &self.open {
            let source = Source {
                id: log.name.into(),
                name: log.name.into(),
                format: log.format.into(),
                files: log
                    .files
                    .iter()
                    .rev()
                    .map(|file| SourceFile {
                        id: file.name.into(),
                        name: file.name.into(),
                        lines: self
                            .lines
                            .iter()
                            .filter(|line| line.file == file.name)
                            .count(),
                        on: !self.hidden_files.contains(file.name),
                    })
                    .collect(),
            };
            match places.iter_mut().find(|p| p.name == *place) {
                Some(place) => place.sources.push(source),
                None => places.push(Place {
                    name: (*place).into(),
                    status: if *place == "This computer" {
                        "/var/log/checkout"
                    } else {
                        "Streaming over SSH"
                    }
                    .into(),
                    down: false,
                    sources: vec![source],
                }),
            }
        }
        places
    }
}

fn is_error(line: &LogLine, cx: &gpui::App) -> bool {
    let levels = cx.global::<LevelSet>();
    line.severity
        .as_ref()
        .and_then(|severity| levels.resolve(severity))
        .is_some_and(|level| level.severity >= ERROR_SEVERITY)
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window_width = window.viewport_size().width;
        let side_most = (window_width - px(820.)).max(px(252.)).min(Sidebar::MOST);
        let side_width = self.side_width.min(side_most);
        let side_taken = if self.side_open {
            side_width + Splitter::WIDTH
        } else {
            px(45.)
        };
        self.table.update(cx, |table, _| {
            table.set_full_width(window_width - side_taken)
        });
        let detail_most = window_width - side_taken - px(369.);
        let following = self.table.read(cx).is_following();
        let selected = self.table.read(cx).selected().cloned();
        let go =
            |screen: Screen| cx.listener(move |_, _: &gpui::ClickEvent, _, cx| cx.emit(Go(screen)));
        let store = self.store.read(cx);
        let project = store.current_name();
        let editable = store.current().is_some_and(|p| p.id != UNMAPPED);
        let (sources, partial) = store.shown();
        let (heading, scope) = match sources.as_slice() {
            [only] => (
                only.name.clone(),
                format!("{}, in {project}", only.place_name()),
            ),
            all => {
                let files = all.iter().map(|s| s.files).sum();
                (project, {
                    let places: HashSet<_> = all.iter().map(|s| s.place).collect();
                    format!(
                        "{}, {}, {}",
                        count(places.len(), "source"),
                        count(all.len(), "log"),
                        count(files, "file")
                    )
                })
            }
        };
        let mine = self.lines.iter().filter(|line| self.is_open(line)).count();
        let status = match (following, self.missed) {
            (true, _) => "Following new lines".to_string(),
            (false, 0) => "Paused".to_string(),
            (false, n) => format!("{n} new since you paused"),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                Header::new(heading)
                    .subtitle(scope)
                    .when(partial, |this| {
                        this.tab(Button::new("whole", "Show whole project").link().on_click(
                            cx.listener(|this, _, _, cx| {
                                this.store.update(cx, |store, cx| {
                                    if let Some(project) = store.current().map(|p| p.id) {
                                        store.open(project, None, cx);
                                    }
                                })
                            }),
                        ))
                    })
                    .leading(
                        Button::new("home", "All sources")
                            .link()
                            .underlined()
                            .on_click(go(Screen::Home)),
                    )
                    .when(editable, |this| {
                        this.child(
                            IconButton::new("settings", IconName::Settings, "Project settings")
                                .header()
                                .on_click(go(Screen::Settings)),
                        )
                    })
                    .child(theme_button(cx))
                    .child(
                        Button::new("add", "Add source")
                            .icon(IconName::Plus)
                            .primary()
                            .on_click(go(Screen::Connect)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        Sidebar::new("Sources", side_width, self.side_open)
                            .most(side_most)
                            .on_open(cx.listener(|this, open: &bool, _, cx| {
                                this.side_open = *open;
                                cx.notify();
                            }))
                            .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
                                this.side_width = *width;
                                cx.notify();
                            }))
                            .child(
                                SourceTree::new(self.places())
                                    .on_toggle(cx.listener(|this, event: &FileToggled, _, cx| {
                                        if event.on {
                                            this.hidden_files.remove(&event.file);
                                        } else {
                                            this.hidden_files.insert(event.file.clone());
                                        }
                                        this.refresh_timeline(cx);
                                        this.filters_changed(cx);
                                    }))
                                    .when(editable, |this| {
                                        this.on_format(cx.listener(|_, _: &SharedString, _, cx| {
                                            cx.emit(Go(Screen::Settings))
                                        }))
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .gap(px(10.))
                                    .px(px(14.))
                                    .py(px(12.))
                                    .child(self.search.clone())
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(6.))
                                            .text_size(px(13.))
                                            .children(self.counts.iter().cloned().map(
                                                |(level, count)| {
                                                    let name = level.name.clone();
                                                    let on = !self.hidden_levels.contains(&name);
                                                    LevelToggle::new(level, count, on).on_change(
                                                        cx.listener(
                                                            move |this, on: &bool, _, cx| {
                                                                if *on {
                                                                    this.hidden_levels
                                                                        .remove(&name);
                                                                } else {
                                                                    this.hidden_levels
                                                                        .insert(name.clone());
                                                                }
                                                                this.filters_changed(cx);
                                                            },
                                                        ),
                                                    )
                                                },
                                            )),
                                    ),
                            )
                            .child(self.timeline.clone())
                            .children(self.around.as_ref().map(|held| {
                                SurroundingsBar::new(held.around, self.zone.read(cx).clock())
                                    .span(Some((START, self.now())))
                                    .on_change(cx.listener(|this, around: &Surroundings, _, cx| {
                                        this.resize_around(*around, cx)
                                    }))
                                    .on_back(cx.listener(|this, _: &(), _, cx| this.back(cx)))
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_h_0()
                                    .child(div().flex_1().min_w_0().h_full().map(|this| {
                                        if self.shown == 0 {
                                            this.child(NoMatches::new(
                                                cx.listener(|this, _: &(), _, cx| this.clear(cx)),
                                            ))
                                        } else {
                                            this.child(self.table.clone())
                                        }
                                    }))
                                    .when_some(selected, |this, line| {
                                        let (search, viewer) = (self.search.clone(), cx.entity());
                                        this.child(
                                            DetailPanel::new(line, self.zone.read(cx).clock())
                                                .width(self.detail_width)
                                                .most(detail_most)
                                                .on_resize(cx.listener(
                                                    |this, width: &Pixels, _, cx| {
                                                        this.detail_width = *width;
                                                        cx.notify();
                                                    },
                                                ))
                                                .on_close(cx.listener(
                                                    |this, _: &(), window, cx| {
                                                        let table = this.table.clone();
                                                        window.focus(&table.focus_handle(cx), cx);
                                                        table.update(cx, |table, cx| {
                                                            table.deselect(cx)
                                                        });
                                                    },
                                                ))
                                                .query(self.search.read(cx).options().text.clone())
                                                .on_filter(move |field, value, _, cx| {
                                                    search.update(cx, |search, cx| {
                                                        search.toggle_term(field, value, cx)
                                                    })
                                                })
                                                .on_show_around(move |line, _, cx| {
                                                    viewer.update(cx, |this, cx| {
                                                        this.show_around(line, cx)
                                                    })
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                StatusBar::new()
                                    .trailing(format!("{} of {} lines", self.shown, mine))
                                    .child(
                                        Button::new(
                                            "follow",
                                            if following {
                                                "Pause"
                                            } else {
                                                "Follow new lines"
                                            },
                                        )
                                        .kind(if following {
                                            ButtonKind::Outlined
                                        } else {
                                            ButtonKind::Primary
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.missed = 0;
                                                if !following {
                                                    if let Some(held) = this.around.take() {
                                                        this.select_range(held.back, cx);
                                                    }
                                                    let from = this.range.read(cx).selection().from;
                                                    this.select_range(
                                                        Selection { from, to: None },
                                                        cx,
                                                    );
                                                    this.refilter(cx);
                                                }
                                                this.table.update(cx, |table, cx| {
                                                    table.set_following(!following, cx)
                                                });
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(div().text_color(cx.theme().muted).child(status)),
                            ),
                    ),
            )
    }
}
