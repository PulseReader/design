use std::{rc::Rc, time::Duration};

use gpui::{
    App, ClipboardItem, FontWeight, HighlightStyle, IntoElement, KeyBinding, Pixels, RenderOnce,
    ScrollHandle, SharedString, StyledText, Window, actions, div, prelude::*, px,
};

use super::{
    Button, Handler, IconButton, IconName, LogLine, Scrollbar, Splitter, column, enter, level_name,
    log_table::clip, log_table::element_key, note, row,
};
use crate::{ActiveTheme, Clock, format_json, has_term};

actions!(pulse_detail, [CloseDetail]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseDetail, Some("PulseDetail"))]);
}

const COPIED_FOR: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Copied {
    line: Option<u128>,
    turn: usize,
}

type FieldHandler = Rc<dyn Fn(&str, &str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct DetailPanel {
    line: Rc<LogLine>,
    clock: Clock,
    query: SharedString,
    width: Pixels,
    most: Pixels,
    on_filter: Option<FieldHandler>,
    on_around: Option<Handler<Rc<LogLine>>>,
    on_close: Option<Handler<()>>,
    on_resize: Option<Handler<Pixels>>,
}

impl DetailPanel {
    pub const LEAST: Pixels = px(240.);
    pub const MOST: Pixels = px(800.);

    pub fn new(line: Rc<LogLine>, clock: Clock) -> Self {
        Self {
            line,
            clock,
            query: SharedString::default(),
            width: px(320.),
            most: Self::MOST,
            on_filter: None,
            on_around: None,
            on_close: None,
            on_resize: None,
        }
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    pub fn most(mut self, most: Pixels) -> Self {
        self.most = most.min(Self::MOST).max(Self::LEAST);
        self
    }

    pub fn on_close(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn on_resize(mut self, f: impl Fn(&Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }

    pub fn query(mut self, query: impl Into<SharedString>) -> Self {
        self.query = query.into();
        self
    }

    pub fn on_filter(mut self, f: impl Fn(&str, &str, &mut Window, &mut App) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    pub fn on_show_around(
        mut self,
        f: impl Fn(&Rc<LogLine>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_around = Some(Rc::new(f));
        self
    }
}

const SHOWN: usize = 20_000;
const HEADING: usize = 300;
const VALUE: usize = 4_000;

impl RenderOnce for DetailPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let original = window.use_keyed_state("detail-original", cx, |_, _| false);
        let show_original = *original.read(cx);
        let t = cx.theme().clone();
        let line = self.line;
        let json = format_json(&line.raw);
        let pretty = json.is_some() && !show_original;
        let body = match json.as_ref().filter(|_| pretty) {
            None => StyledText::new(clip(&line.raw, SHOWN).to_string()),
            Some(parts) => {
                let mut text = String::new();
                let mut keys = Vec::new();
                for part in parts {
                    if text.len() >= SHOWN {
                        break;
                    }
                    let part_text = clip(&part.text, SHOWN);
                    let start = text.len();
                    text.push_str(part_text);
                    if part.is_key {
                        keys.push((
                            start..text.len(),
                            HighlightStyle {
                                color: Some(t.muted),
                                ..Default::default()
                            },
                        ));
                    }
                }
                StyledText::new(text).with_highlights(keys)
            }
        };
        let level = level_name(&line, cx).map(|name| ("level".into(), name));
        let fields: Vec<(SharedString, SharedString)> = level
            .into_iter()
            .chain(line.fields.iter().cloned())
            .collect();
        let (time, zone) = (self.clock.time(line.at), self.clock.zone_name(line.at));
        let place = if self.clock.is_local() {
            let day = self.clock.day(line.at);
            format!("{} at {day}, {time} {zone}", line.file)
        } else {
            format!("{} at {time} {zone}", line.file)
        };
        let raw = line.raw.clone();
        let cut = raw.len() > SHOWN;
        let id = line.id;
        let copied = window.use_keyed_state("detail-copied", cx, |_, _| Copied::default());
        let just_copied = copied.read(cx).line == Some(id);
        let sideways = window
            .use_keyed_state(("detail-sideways", element_key(id)), cx, |_, _| {
                ScrollHandle::new()
            })
            .read(cx)
            .clone();

        let width = self.width.max(Self::LEAST).min(self.most);
        let inner = width - px(32.);
        let wide = inner >= px(520.);
        let stacked = inner <= px(240.);
        let on_close = self.on_close;
        let resizes = self.on_resize.is_some();
        let half = if wide { (inner - px(24.)) / 2. } else { inner };
        let name_width = (half * 0.26).max(px(76.)).min(px(140.));

        let heading = div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(21.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(clip(&line.message, HEADING).to_string()),
                    )
                    .child(note(place, cx)),
            )
            .when_some(on_close.clone(), |this, on_close| {
                this.child(
                    div().flex_none().mt(px(-4.)).mr(px(-6.)).child(
                        IconButton::new("close-detail", IconName::Close, "Close line details")
                            .plain()
                            .on_click(move |_, window, cx| on_close(&(), window, cx)),
                    ),
                )
            });
        let fields =
            column().children(fields.into_iter().enumerate().map(|(ix, (name, value))| {
                let applied = has_term(&self.query, &name, &value);
                let on_filter = self.on_filter.clone();
                let label = div()
                    .flex_none()
                    .truncate()
                    .text_color(t.muted)
                    .child(name.clone());
                column()
                    .py(px(5.))
                    .border_b_1()
                    .border_color(t.line)
                    .when(stacked, |this| this.child(label.w_full()))
                    .child(
                        row()
                            .items_start()
                            .gap(px(8.))
                            .when(!stacked, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .w(name_width)
                                        .truncate()
                                        .text_color(t.muted)
                                        .child(name.clone()),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(t.mono_font.clone())
                                    .text_size(px(12.))
                                    .child(clip(&value, VALUE).to_string()),
                            )
                            .when_some(on_filter, |this, on_filter| {
                                let action = if applied { "Remove" } else { "Filter" };
                                this.child(
                                    div().my(px(-3.)).child(
                                        Button::new(("filter", ix), action)
                                            .link()
                                            .aria_label(format!("{action} {name}={value}"))
                                            .on_click(move |_, window, cx| {
                                                on_filter(&name, &value, window, cx)
                                            }),
                                    ),
                                )
                            }),
                    )
            }));
        let written = column()
            .gap(px(6.))
            .child(
                row()
                    .gap(px(4.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if pretty {
                        "JSON"
                    } else {
                        "Original line"
                    }))
                    .child(
                        IconButton::new(
                            "copy",
                            if just_copied {
                                IconName::Check
                            } else {
                                IconName::Copy
                            },
                            "Copy original line",
                        )
                        .plain()
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(raw.to_string()));
                            let copied = copied.clone();
                            let turn = copied.update(cx, |copied, cx| {
                                cx.notify();
                                copied.turn += 1;
                                copied.line = Some(id);
                                copied.turn
                            });
                            cx.spawn(async move |cx| {
                                cx.background_executor().timer(COPIED_FOR).await;
                                copied.update(cx, |copied, cx| {
                                    if copied.turn == turn {
                                        copied.line = None;
                                        cx.notify();
                                    }
                                })
                            })
                            .detach();
                        }),
                    )
                    .when(just_copied, |this| {
                        this.child(enter(
                            note("Copied", cx).text_size(px(12.)),
                            "copied",
                            px(0.),
                            px(0.),
                        ))
                    })
                    .child(div().flex_1())
                    .when(json.is_some(), |this| {
                        this.child(
                            Button::new(
                                "format",
                                if pretty {
                                    "Show original"
                                } else {
                                    "Format JSON"
                                },
                            )
                            .link()
                            .on_click(move |_, _, cx| {
                                original.update(cx, |original, cx| {
                                    *original = !*original;
                                    cx.notify();
                                })
                            }),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .bg(t.band)
                    .child(
                        div()
                            .id("written")
                            .w_full()
                            .overflow_x_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&sideways)
                            .flex()
                            .px(px(10.))
                            .pt(px(10.))
                            .pb(px(16.))
                            .font_family(t.mono_font.clone())
                            .text_size(px(12.))
                            .line_height(px(19.))
                            .whitespace_nowrap()
                            .child(div().flex_none().child(body)),
                    )
                    .child(Scrollbar::new("written-bar", sideways.clone()).horizontal()),
            )
            .when(cut, |this| {
                this.child(note(
                    "Only the start of this line is shown. Copy gives all of it.",
                    cx,
                ))
            });
        let around = self.on_around.map(|on_around| {
            row().child(
                Button::new("around", "Show 1 minute around this")
                    .on_click(move |_, window, cx| on_around(&line, window, cx)),
            )
        });

        let panel = column()
            .id("detail")
            .key_context("PulseDetail")
            .when_some(on_close, |this, on_close| {
                this.on_action(move |_: &CloseDetail, window, cx| on_close(&(), window, cx))
            })
            .flex_none()
            .h_full()
            .w(width)
            .overflow_y_scroll()
            .px(px(16.))
            .py(px(14.))
            .gap(px(16.))
            .bg(t.ground)
            .when(!resizes, |this| this.border_l_1().border_color(t.line))
            .text_size(px(13.))
            .line_height(px(18.))
            .child(heading)
            .map(|this| {
                if wide {
                    this.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(24.))
                            .child(
                                column()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(16.))
                                    .child(fields)
                                    .children(around),
                            )
                            .child(written.flex_1().min_w_0()),
                    )
                } else {
                    this.child(fields).child(written).children(around)
                }
            });
        div()
            .flex()
            .flex_none()
            .h_full()
            .when_some(self.on_resize, |this, f| {
                this.child(
                    Splitter::new(
                        "detail-edge",
                        "Resize line details",
                        width,
                        Self::LEAST,
                        self.most,
                        move |width, window, cx| f(width, window, cx),
                    )
                    .panel_on_right(),
                )
            })
            .child(panel)
    }
}
