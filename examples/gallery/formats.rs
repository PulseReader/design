use gpui::{
    Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use pulse_design::*;
use regex::Regex;

use crate::{
    Go, Screen,
    screens::{page, stack},
    store::{PATTERN, Store, UNMAPPED},
};

struct Format {
    name: &'static str,
    about: &'static str,
    sample: &'static str,
    parser: Parser,
}

enum Parser {
    Json,
    Logfmt,
    Pattern(&'static str),
    Custom,
}

const CUSTOM: usize = 6;

const FORMATS: [Format; 7] = [
    Format {
        name: "JSON lines",
        about: "One JSON object per line. Nested objects open up in the detail panel.",
        sample: r#"{"ts":"2026-12-22T14:10:42Z","level":40,"msg":"payment gateway timed out","order":"88450","ms":30000}"#,
        parser: Parser::Json,
    },
    Format {
        name: "Logfmt",
        about: "Pairs of key=value, with quotes around values that contain spaces.",
        sample: r#"ts=2026-12-22T14:10:44Z level=warn msg="retry scheduled" job=capture-612 attempt=2 wait=15s"#,
        parser: Parser::Logfmt,
    },
    Format {
        name: "Syslog, RFC 5424",
        about: "The newer syslog format, with a full date, time zone and structured data.",
        sample: "<165>1 2026-12-22T14:10:45.003Z prod-web-02 sshd 2211 ID47 - Accepted publickey for deploy from 10.0.4.17",
        parser: Parser::Pattern(
            r"^<(?<priority>\d{1,3})>\d+ (?<timestamp>\S+) (?<host>\S+) (?<process>\S+) (?<pid>\S+) (?<id>\S+) (?:-|(?:\[.*?\])+) ?(?<message>.*)$",
        ),
    },
    Format {
        name: "Syslog, RFC 3164",
        about: "The classic syslog format. It has no year, so the year comes from the file’s modified date.",
        sample: "Dec 22 14:10:45 prod-web-02 sshd[2211]: Accepted publickey for deploy from 10.0.4.17",
        parser: Parser::Pattern(
            r"^(?:<\d+>)?(?<timestamp>[A-Z][a-z]{2} [ \d]\d \d\d:\d\d:\d\d) (?<host>\S+) (?<process>[^\s:\[]+)(?:\[(?<pid>\d+)\])?: (?<message>.*)$",
        ),
    },
    Format {
        name: "Access logs",
        about: "Apache and nginx access logs, in the common and combined formats. Server errors show as Error and client errors as Warn.",
        sample: r#"10.0.4.17 - - [22/Dec/2026:14:10:46 +0000] "POST /checkout HTTP/1.1" 504 182 "-" "curl/8.5.0""#,
        parser: Parser::Pattern(
            r#"^(?<client>\S+) \S+ \S+ \[(?<time>[^\]]+)\] "(?<request>[^"]*)" (?<status>\d{3}) (?<bytes>\d+|-)(?: "(?<referrer>[^"]*)" "(?<agent>[^"]*)")?$"#,
        ),
    },
    Format {
        name: "Console logs",
        about: "What an app prints to the terminal: a time, a level and a message. A thread or logger name in brackets before the level becomes its own field.",
        sample: "2026-12-22 14:10:46.502 [main] INFO Server listening on port 8080",
        parser: Parser::Pattern(
            r"(?i)^\[?(?<time>\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d)?|\d\d:\d\d:\d\d(?:[.,]\d+)?)\]? +(?:\[(?<thread>[^\]]+)\] +)?\[?(?<level>TRACE|DEBUG|INFO|NOTICE|WARN|WARNING|ERROR|FATAL|CRITICAL)\]?:? +(?<message>.*)$",
        ),
    },
    Format {
        name: "Custom pattern",
        about: "Describe your own format once, then use it for any source.",
        sample: "2026-12-22 14:10:47,118 [worker-3] WARN queue depth above limit",
        parser: Parser::Custom,
    },
];

fn parse(format: &Format, pattern: &str, line: &str) -> Result<Option<Vec<ParsedField>>, ()> {
    let field = |name: &str, range: std::ops::Range<usize>, value: String| ParsedField {
        name: name.to_string().into(),
        value: value.into(),
        range,
        role: FieldRole::guess(name),
    };
    let by_regex = |regex: &Regex| {
        let found = regex.captures(line)?;
        let fields: Vec<_> = regex
            .capture_names()
            .flatten()
            .filter_map(|name| {
                found
                    .name(name)
                    .map(|m| field(name, m.range(), m.as_str().to_string()))
            })
            .collect();
        (!fields.is_empty()).then_some(fields)
    };
    Ok(match format.parser {
        Parser::Pattern(pattern) => by_regex(&Regex::new(pattern).map_err(|_| ())?),
        Parser::Custom => by_regex(&Regex::new(pattern).map_err(|_| ())?),
        Parser::Logfmt => {
            let regex =
                Regex::new(r#"([\w.\-]+)=(?:"((?:[^"\\]|\\.)*)"|(\S*))"#).map_err(|_| ())?;
            let fields: Vec<_> = regex
                .captures_iter(line)
                .filter_map(|found| {
                    let value = found.get(2).or(found.get(3))?;
                    Some(field(&found[1], value.range(), value.as_str().to_string()))
                })
                .collect();
            let starts = regex.find(line).is_some_and(|m| m.start() == 0);
            (fields.len() > 1 && starts).then_some(fields)
        }
        Parser::Json => json_fields(line).map(|fields| {
            fields
                .into_iter()
                .map(|(name, range, value)| field(&name, range, value))
                .collect()
        }),
    })
}

fn json_fields(line: &str) -> Option<Vec<(String, std::ops::Range<usize>, String)>> {
    use serde_json::{Deserializer, Map, Value};
    serde_json::from_str::<Map<String, Value>>(line).ok()?;
    let mut fields = Vec::new();
    let mut at = line.find('{')? + 1;
    let skip = |at: usize| {
        at + line[at..]
            .find(|c: char| !c.is_whitespace() && c != ',' && c != ':')
            .unwrap_or(0)
    };
    let read = |at: usize| {
        let mut values = Deserializer::from_str(&line[at..]).into_iter::<Value>();
        let value = values.next()?.ok()?;
        Some((value, at + values.byte_offset()))
    };
    loop {
        at = skip(at);
        if line[at..].starts_with('}') {
            break;
        }
        let (name, end) = read(at)?;
        let start = skip(end);
        let (value, end) = read(start)?;
        at = end;
        fields.push(match value {
            Value::String(text) => (name.as_str()?.to_string(), start + 1..end - 1, text),
            other => (name.as_str()?.to_string(), start..end, other.to_string()),
        });
    }
    (!fields.is_empty()).then_some(fields)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Details,
    Format,
    Levels,
}

struct Gone {
    name: SharedString,
    sources: usize,
}

pub struct Settings {
    store: Entity<Store>,
    section: Section,
    details: Entity<ProjectDetails>,
    gone: Option<Gone>,
    editor: Entity<LevelEditor>,
    project: Option<usize>,
    selected: usize,
    sample: Entity<TextInput>,
    pattern: Entity<TextInput>,
    _subscriptions: [Subscription; 6],
}

fn info(store: &Store) -> ProjectInfo {
    let id = store.current().map_or(UNMAPPED, |p| p.id);
    ProjectInfo {
        name: store.current_name(),
        others: store.names(Some(id)),
        sources: store.sources_of(id).count(),
        home: (id != UNMAPPED).then(|| store.home_name()),
    }
}

impl EventEmitter<Go> for Settings {}

impl Settings {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sample = cx.new(|cx| {
            TextInput::new("Try a line", window, cx)
                .rows(2)
                .mono()
                .with_text(FORMATS[0].sample)
        });
        let pattern = cx.new(|cx| {
            TextInput::new("Pattern", window, cx)
                .rows(2)
                .mono()
                .with_text(PATTERN)
        });
        let editor = cx.new(|cx| LevelEditor::new(window, cx));
        let info = info(store.read(cx));
        let details = cx.new(|cx| ProjectDetails::new(info, window, cx));
        let subscriptions = [
            cx.subscribe(&details, |this, _, event, cx| this.on_details(event, cx)),
            cx.subscribe(&sample, |_, _, _, cx| cx.notify()),
            cx.subscribe(&pattern, |this, pattern, event, cx| {
                if *event == TextInputEvent::Changed {
                    let text = pattern.read(cx).text().clone();
                    this.store.update(cx, |store, cx| {
                        if let Some(project) = store.current_mut() {
                            project.pattern = text;
                        }
                        cx.notify();
                    });
                }
            }),
            cx.observe_in(&store, window, |this, store, window, cx| {
                if let Some(text) = store.read(cx).current().map(|p| p.pattern.clone()) {
                    this.pattern
                        .update(cx, |input, cx| input.set_text(text, cx));
                }
                this.follow_project(window, cx);
                cx.notify();
            }),
            cx.observe(&editor, |_, _, cx| cx.notify()),
            cx.subscribe(&editor, |this, _, LevelEditorEvent::Saved(levels), cx| {
                this.store.update(cx, |store, _| {
                    if let Some(project) = store.current_mut() {
                        project.levels = levels.clone();
                    }
                })
            }),
        ];
        let mut this = Self {
            store,
            section: Section::Format,
            details,
            gone: None,
            editor,
            project: None,
            selected: 0,
            sample,
            pattern,
            _subscriptions: subscriptions,
        };
        this.follow_project(window, cx);
        this
    }

    fn follow_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, name)) = self
            .store
            .read(cx)
            .current()
            .map(|p| (p.id, p.name.clone()))
        else {
            return;
        };
        let info = info(self.store.read(cx));
        let same = self.project == Some(id);
        self.details.update(cx, |details, cx| {
            if same {
                details.set_info(info, cx)
            } else {
                details.set_project(info, cx)
            }
        });
        if !same {
            self.project = Some(id);
            self.editor
                .update(cx, |editor, cx| editor.set_project(name, window, cx));
        } else {
            self.editor
                .update(cx, |editor, _| editor.set_project_name(name));
        }
    }

    fn on_details(&mut self, event: &ProjectDetailsEvent, cx: &mut Context<Self>) {
        let Some(id) = self.project else { return };
        match event {
            ProjectDetailsEvent::Renamed(name) => self
                .store
                .update(cx, |store, cx| store.rename(id, name.clone(), cx)),
            ProjectDetailsEvent::Duplicate => {
                let copy = self.store.update(cx, |store, cx| store.duplicate(id, cx));
                if let Some(copy) = copy {
                    self.details.update(cx, |details, cx| {
                        details.say(format!("{copy} was added to Your sources."), cx)
                    });
                }
            }
            ProjectDetailsEvent::Delete => {
                let sources = self.store.read(cx).sources_of(id).count();
                let name = self.store.read(cx).name_of(id);
                self.gone = Some(Gone { name, sources });
                self.store.update(cx, |store, cx| store.delete(id, cx));
            }
        }
        cx.notify();
    }

    fn undo_delete(&mut self, cx: &mut Context<Self>) {
        let Some(gone) = self.gone.take() else { return };
        self.section = Section::Details;
        self.store.update(cx, |store, cx| store.undo(cx));
        let details = self.details.clone();
        cx.defer(move |cx| {
            details.update(cx, |details, cx| {
                details.say(format!("{} is back.", gone.name), cx)
            })
        });
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.editor.update(cx, |editor, cx| {
            !editor.is_unsaved() || editor.save(window, cx)
        });
        if saved {
            cx.emit(Go(Screen::Viewer));
        } else {
            self.section = Section::Levels;
            cx.notify();
        }
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.gone.take().is_some() {
            self.section = Section::Format;
            self.store.update(cx, |store, cx| store.forget(cx));
        }
        cx.emit(Go(Screen::Home));
    }

    fn render_gone(&self, gone: &Gone, cx: &mut Context<Self>) -> gpui::Div {
        let home = self.store.read(cx).home_name();
        let note = match gone.sources {
            0 => "It had no sources to move.".to_string(),
            1 => format!(
                "Its source is now in {home}, with the same filters. The log files are untouched."
            ),
            n => format!(
                "Its {n} sources are now in {home}, with the same filters. The log files are untouched."
            ),
        };
        stack(12.)
            .child(PageTitle::new(format!("{} was deleted", gone.name)).about(note))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        Button::new("sources", "Go to all sources")
                            .primary()
                            .size(ButtonSize::Medium)
                            .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
                    )
                    .child(
                        Button::new("undo", "Undo")
                            .size(ButtonSize::Medium)
                            .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx))),
                    ),
            )
    }

    fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.selected != ix {
            self.selected = ix;
            self.sample
                .update(cx, |input, cx| input.set_text(FORMATS[ix].sample, cx));
        }
        self.section = Section::Format;
        cx.notify();
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let selected = self.selected;
        let format = &FORMATS[selected];
        let store = self.store.read(cx);
        let line: SharedString = self.sample.read(cx).text().trim().to_string().into();
        let pattern = self.pattern.read(cx).text().clone();
        let result = parse(format, &pattern, &line);
        let project = store.current();
        let (status, bad) = match &result {
            Ok(Some(fields)) => (
                format!("This line fits, with {}", count(fields.len(), "field")),
                false,
            ),
            _ if line.is_empty() => ("Paste a line from your log to test it".to_string(), false),
            Ok(None) => (format!("This line doesn’t fit {}", format.name), true),
            Err(()) => (
                "The pattern has a mistake in it. Check for unclosed brackets.".to_string(),
                true,
            ),
        };
        let other = (bad && !line.is_empty())
            .then(|| {
                FORMATS.iter().position(|f| {
                    !matches!(f.parser, Parser::Custom)
                        && matches!(parse(f, "", &line), Ok(Some(_)))
                })
            })
            .flatten();
        let fields = result.ok().flatten().map(|mut fields| {
            for field in &mut fields {
                if let Some(role) =
                    project.and_then(|p| p.roles.get(&(selected, field.name.clone())))
                {
                    field.role = *role;
                }
            }
            fields
        });

        let section = self.section;
        let gone = self.gone.is_some();
        let editor = self.editor.read(cx);
        let levels_note = if editor.is_unsaved() {
            "Changes not saved yet".to_string()
        } else {
            count(editor.count(), "level")
        };
        let details_note = if self.project == Some(UNMAPPED) {
            "Rename or duplicate"
        } else {
            "Rename, duplicate or delete"
        };
        let title = |text: &'static str| {
            div()
                .mb(px(6.))
                .ml(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let rule = || {
            div()
                .flex_none()
                .h(px(1.))
                .mt(px(20.))
                .mb(px(18.))
                .bg(t.line)
        };
        let content = if let Some(gone) = &self.gone {
            self.render_gone(gone, cx)
        } else if section == Section::Details {
            stack(0.).child(self.details.clone())
        } else if section == Section::Levels {
            stack(24.)
                .child(PageTitle::new("Log levels").about(
                    "Every source in this project uses these levels. A higher number is more severe. When a log uses a number that isn’t listed, the line takes the closest level below it.",
                ))
                .child(self.editor.clone())
        } else {
            stack(24.)
                .max_w(px(904.))
                .child(PageTitle::new(format.name).about(format.about))
                .when(selected == CUSTOM, |this| {
                    this.child(
                        Field::new("Pattern", self.pattern.clone())
                            .note("A regular expression. Each named group becomes a field."),
                    )
                })
                .child(Field::new("Try a line", self.sample.clone()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if bad { t.error } else { t.ink })
                                .child(status),
                        )
                        .when_some(other, |this, ix| {
                            this.child(
                                Button::new("instead", format!("Use {} instead", FORMATS[ix].name))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected = ix;
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .when_some(fields, |this, fields| {
                    let names: Vec<_> = fields.iter().map(|f| f.name.clone()).collect();
                    let store = self.store.clone();
                    this.child(FormatSample::new(line, fields.clone())).child(
                        FieldTable::new(fields).on_change(move |ix, role, _, cx| {
                            store.update(cx, |store, cx| {
                                if let Some(project) = store.current_mut() {
                                    project.roles.insert((selected, names[ix].clone()), role);
                                }
                                cx.notify();
                            })
                        }),
                    )
                })
        };

        page(cx)
            .child(
                Header::new("Project settings")
                    .when(!gone, |this| this.subtitle(self.store.read(cx).current_name()))
                    .leading(
                        Button::new("home", "All sources")
                            .link()
                            .underlined()
                            .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
                    )
                    .when(!gone, |this| {
                        this.child(
                            Button::new("viewer", "Done")
                                .primary()
                                .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        side_panel(cx)
                            .id("sections")
                            .overflow_y_scroll()
                            .w(px(320.))
                            .px(px(20.))
                            .py(px(24.))
                            .gap(px(2.))
                            .when(!gone, |this| {
                                this.child(title("Project"))
                                    .child(
                                        NavItem::new("details", "Project details", section == Section::Details)
                                            .note(details_note)
                                            .on_select(cx.listener(|this, _: &(), _, cx| {
                                                this.section = Section::Details;
                                                cx.notify();
                                            })),
                                    )
                                    .child(rule())
                                    .child(title("Formats"))
                                    .children(FORMATS.iter().enumerate().map(|(ix, format)| {
                                        NavItem::new(("format", ix), format.name, section == Section::Format && ix == selected)
                                            .when(ix == CUSTOM, |this| this.note("For anything else"))
                                            .on_select(cx.listener(move |this, _: &(), _, cx| this.pick(ix, cx)))
                                    }))
                                    .child(div().mt(px(10.)).mx(px(12.)).text_size(px(13.)).text_color(t.muted).child(
                                        "Each file’s first lines are tested against these formats, top to bottom. The first one that fits is used, and you can change it for any source in this project.",
                                    ))
                                    .child(rule())
                                    .child(title("Levels"))
                                    .child(NavItem::new("levels", "Log levels", section == Section::Levels).note(levels_note).on_select(
                                        cx.listener(|this, _: &(), _, cx| {
                                            this.section = Section::Levels;
                                            cx.notify();
                                        }),
                                    ))
                            }),
                    )
                    .child(
                        div()
                            .id(("section", section as usize))
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .px(px(48.))
                            .py(px(36.))
                            .child(content.max_w(px(904.))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sample_fits_its_own_format() {
        for (format, expected) in FORMATS.iter().zip([5, 6, 7, 5, 7, 4, 4]) {
            let fields = parse(format, PATTERN, format.sample)
                .unwrap()
                .unwrap_or_default();
            assert_eq!(fields.len(), expected, "{}", format.name);
            for field in fields {
                assert_eq!(
                    &format.sample[field.range],
                    field.value.as_ref(),
                    "{}",
                    format.name
                );
            }
        }
    }

    #[test]
    fn json_values_are_found_even_when_nested_or_escaped() {
        let line = r#" { "a" : {"b":[1,2]} , "msg":"say \"hi\"", "n":null }"#;
        let fields = json_fields(line).unwrap();
        assert_eq!(&line[fields[0].1.clone()], r#"{"b":[1,2]}"#);
        assert_eq!(fields[1].2, r#"say "hi""#);
        assert_eq!(fields[2].2, "null");
        assert!(json_fields("[1]").is_none());
        assert!(json_fields("{}").is_none());
    }
}
