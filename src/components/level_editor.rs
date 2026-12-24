use gpui::{
    Context, ElementId, Entity, EventEmitter, FontWeight, Hsla, Role, SharedString, Subscription,
    Window, div, prelude::*, px, transparent_black,
};

use super::{
    Button, ButtonSize, Checkbox, ColorPicker, ColorPickerEvent, Field, IconName, KeyboardFocus,
    LevelBadge, TextInput, TextInputEvent, column, level_swatch, note, row,
};
use crate::{ActiveTheme, Level, LevelSet, PALETTE, is_preset, paint, parse_severity};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelEditorEvent {
    Saved(LevelSet),
}

struct Row {
    id: usize,
    level: Level,
    built_in: bool,
    severity: Entity<TextInput>,
    name: Entity<TextInput>,
    picker: Entity<ColorPicker>,
    _inputs: [Subscription; 3],
}

pub struct LevelEditor {
    project: SharedString,
    rows: Vec<Row>,
    next_id: usize,
    open: Option<usize>,
    new_severity: Entity<TextInput>,
    new_name: Entity<TextInput>,
    add_error: Option<SharedString>,
    status: SharedString,
    failed: bool,
    unsaved: bool,
    _inputs: [Subscription; 2],
}

impl EventEmitter<LevelEditorEvent> for LevelEditor {}

impl LevelEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_severity =
            cx.new(|cx| TextInput::new("Severity of the new level", window, cx).mono());
        let new_name =
            cx.new(|cx| TextInput::new("Name of the new level", window, cx).placeholder("Notice"));
        let inputs = [&new_severity, &new_name].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                TextInputEvent::Changed => {
                    this.add_error = None;
                    cx.notify();
                }
                TextInputEvent::Submitted => this.add(window, cx),
                TextInputEvent::Blurred => {}
            })
        });
        let mut this = Self {
            project: SharedString::default(),
            rows: Vec::new(),
            next_id: 0,
            open: None,
            new_severity,
            new_name,
            add_error: None,
            status: SharedString::default(),
            failed: false,
            unsaved: false,
            _inputs: inputs,
        };
        let levels = cx.global::<LevelSet>().clone();
        this.load(&levels, window, cx);
        this
    }

    pub fn set_project(
        &mut self,
        name: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project = name.into();
        let levels = cx.global::<LevelSet>().clone();
        self.load(&levels, window, cx);
        self.status = SharedString::default();
        self.failed = false;
        self.add_error = None;
        cx.notify();
    }

    pub fn set_project_name(&mut self, name: impl Into<SharedString>) {
        self.project = name.into();
    }

    fn load(&mut self, levels: &LevelSet, window: &mut Window, cx: &mut Context<Self>) {
        self.rows = levels
            .iter()
            .cloned()
            .map(|level| self.row(level, window, cx))
            .collect();
        self.open = None;
        self.unsaved = false;
        self.suggest(cx);
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }

    pub fn is_unsaved(&self) -> bool {
        self.unsaved
    }

    fn row(&mut self, level: Level, window: &mut Window, cx: &mut Context<Self>) -> Row {
        let id = self.next_id;
        self.next_id += 1;
        let severity = cx.new(|cx| {
            TextInput::new(format!("Severity of {}", level.name), window, cx)
                .mono()
                .with_text(level.severity.to_string())
        });
        let name = cx.new(|cx| {
            TextInput::new(format!("Name of {}", level.name), window, cx)
                .with_text(level.name.clone())
        });
        let picker = cx.new(|cx| {
            ColorPicker::new(
                format!("Any other color for {}", level.name),
                level.color,
                window,
                cx,
            )
        });
        let on_edit = move |this: &mut Self,
                            _: Entity<TextInput>,
                            event: &TextInputEvent,
                            cx: &mut Context<Self>| {
            if *event == TextInputEvent::Changed {
                this.read_row(id, cx);
            }
        };
        let inputs = [
            cx.subscribe(&severity, on_edit),
            cx.subscribe(&name, on_edit),
            cx.subscribe(
                &picker,
                move |this, _, ColorPickerEvent::Changed(color), cx| {
                    this.edit(id, cx, |level| level.color = *color)
                },
            ),
        ];
        Row {
            id,
            built_in: level.is_built_in(),
            level,
            severity,
            name,
            picker,
            _inputs: inputs,
        }
    }

    fn read_row(&mut self, id: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter_mut().find(|row| row.id == id) else {
            return;
        };
        let typed = row.name.read(cx).text().clone();
        let tidy = tidy(&typed);
        if tidy != *typed {
            row.name
                .update(cx, |input, cx| input.set_text(tidy.clone(), cx));
        }
        row.level.name = tidy;
        if let Some(severity) = parse_severity(row.severity.read(cx).text()) {
            row.level.severity = severity;
        }
        self.edited(cx);
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        self.status = "Not saved yet".into();
        self.unsaved = true;
        self.failed = false;
        cx.notify();
    }

    fn edit(&mut self, id: usize, cx: &mut Context<Self>, change: impl FnOnce(&mut Level)) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            change(&mut row.level);
            let color = row.level.color;
            row.picker
                .update(cx, |picker, cx| picker.set_color(color, cx));
            self.edited(cx);
        }
    }

    fn fail(&mut self, problem: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = problem.into();
        self.failed = true;
        cx.notify();
    }

    fn checked(&self, cx: &Context<Self>) -> Result<LevelSet, String> {
        for row in &self.rows {
            if parse_severity(row.severity.read(cx).text()).is_none() {
                return Err(format!(
                    "{} needs a whole number from 0 to 999.",
                    row.level.name
                ));
            }
        }
        LevelSet::new(self.rows.iter().map(|row| row.level.clone()).collect())
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.checked(cx) {
            Err(problem) => {
                self.fail(problem, cx);
                false
            }
            Ok(levels) => {
                cx.set_global(levels.clone());
                self.load(&levels, window, cx);
                self.status = if self.project.is_empty() {
                    "Saved. Every source now uses these levels.".into()
                } else {
                    format!(
                        "Saved. Every source in {} now uses these levels.",
                        self.project
                    )
                    .into()
                };
                self.failed = false;
                cx.emit(LevelEditorEvent::Saved(levels));
                cx.refresh_windows();
                true
            }
        }
    }

    fn suggest(&mut self, cx: &mut Context<Self>) {
        let free = self
            .levels_so_far()
            .map_or(21, |levels| levels.free_severity());
        self.new_severity
            .update(cx, |input, cx| input.set_text(free.to_string(), cx));
    }

    fn levels_so_far(&self) -> Result<LevelSet, String> {
        LevelSet::new(self.rows.iter().map(|row| row.level.clone()).collect())
    }

    fn hint(&self, cx: &Context<Self>) -> Result<String, String> {
        if let Some(error) = &self.add_error {
            return Err(error.to_string());
        }
        self.levels_so_far()?
            .describe_place(self.new_severity.read(cx).text())
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = tidy(self.new_name.read(cx).text());
        let severity = parse_severity(self.new_severity.read(cx).text());
        let (Ok(_), Some(severity)) = (self.hint(cx), severity) else {
            return cx.notify();
        };
        if name.is_empty() {
            self.add_error = Some("Enter a name for the new level.".into());
            return cx.notify();
        }
        if self
            .rows
            .iter()
            .any(|row| row.level.name.eq_ignore_ascii_case(&name))
        {
            self.add_error = Some(format!("{name} already exists. Choose another name.").into());
            return cx.notify();
        }
        let color = PALETTE
            .iter()
            .map(|p| p.1)
            .find(|color| self.rows.iter().all(|row| row.level.color != *color))
            .unwrap_or(PALETTE[1].1);
        let row = self.row(Level::new(severity, name, color, false), window, cx);
        self.open = Some(row.id);
        self.rows.push(row);
        self.rows.sort_by_key(|row| row.level.severity);
        self.new_name.update(cx, |input, cx| input.set_text("", cx));
        self.suggest(cx);
        self.edited(cx);
    }
}

fn tidy(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = if c.is_whitespace() || c == '=' || c == '"' {
            '-'
        } else {
            c
        };
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    out
}

fn columns(cells: [gpui::AnyElement; 6]) -> gpui::Div {
    let [severity, name, color, filled, looks, last] = cells;
    row()
        .w_full()
        .gap(px(18.))
        .child(div().flex_none().w(px(84.)).child(severity))
        .child(div().flex_1().min_w(px(140.)).child(name))
        .child(div().flex_none().w(px(150.)).child(color))
        .child(div().flex_none().w(px(60.)).child(filled))
        .child(
            row()
                .flex_none()
                .w(px(130.))
                .pl(px(5.))
                .text_size(px(13.))
                .child(looks),
        )
        .child(div().flex_none().w(px(70.)).text_size(px(13.)).child(last))
}

impl Render for LevelEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let empty = || div().into_any_element();
        let text = |text: &'static str| text.into_any_element();
        for row in &self.rows {
            let changed = paint(row.level.color, t.dark) != row.level.color;
            let hint = (changed && !row.level.filled && !is_preset(row.level.color)).then(|| {
                let (is, shown) = if t.dark {
                    ("dark", "lighter")
                } else {
                    ("light", "darker")
                };
                format!(
                    "Too {is} for plain text, so it shows {shown}. Tick Filled to use it exactly."
                )
                .into()
            });
            row.picker.update(cx, |picker, _| picker.set_hint(hint));
        }
        let (hint, hint_color) = match self.hint(cx) {
            Ok(hint) => (hint, t.muted),
            Err(problem) => (problem, t.error),
        };
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|item| {
                let id = item.id;
                let level = &item.level;
                let color: Hsla = level_swatch(level, &t);
                let open = self.open == Some(id);
                let key = |part: &'static str| ElementId::from((part, id));
                let swatch = row()
                    .id(key("color"))
                    .role(Role::Button)
                    .aria_label(format!("Color of {}: {}", level.name, level.color_name()))
                    .aria_expanded(open)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .gap(px(9.))
                    .px(px(10.))
                    .py(px(6.))
                    .border_1()
                    .border_color(t.line)
                    .rounded(px(5.))
                    .child(div().flex_none().size(px(16.)).rounded(px(3.)).bg(color))
                    .child(level.color_name())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = (this.open != Some(id)).then_some(id);
                        cx.notify();
                    }));
                let fill = row().child(
                    Checkbox::new(key("fill"), level.filled)
                        .aria_label(format!("Fill {} with its color", level.name))
                        .on_change(cx.listener(move |this, on: &bool, _, cx| {
                            this.edit(id, cx, |level| level.filled = *on)
                        })),
                );
                let remove = if item.built_in {
                    empty()
                } else {
                    row()
                        .child(
                            Button::new(key("remove"), "Remove")
                                .link()
                                .muted()
                                .aria_label(format!("Remove {}", level.name))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.rows.retain(|row| row.id != id);
                                    this.suggest(cx);
                                    this.edited(cx);
                                })),
                        )
                        .into_any_element()
                };
                column()
                    .w_full()
                    .gap(px(8.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(columns([
                        item.severity.clone().into_any_element(),
                        item.name.clone().into_any_element(),
                        swatch.into_any_element(),
                        fill.into_any_element(),
                        LevelBadge::new(level, &t).into_any_element(),
                        remove,
                    ]))
                    .when(open, |this| {
                        this.child(
                            row()
                                .flex_wrap()
                                .gap(px(8.))
                                .px(px(12.))
                                .py(px(10.))
                                .bg(t.chrome)
                                .rounded(px(6.))
                                .children(PALETTE.iter().enumerate().map(
                                    |(ix, (name, light, dark))| {
                                        let on = *light == level.color;
                                        let shade: Hsla =
                                            gpui::rgb(if t.dark { *dark } else { *light }).into();
                                        div()
                                            .id(ElementId::from((*name, id * PALETTE.len() + ix)))
                                            .role(Role::Button)
                                            .aria_label(*name)
                                            .aria_selected(on)
                                            .keyboard_focus(&t)
                                            .cursor_pointer()
                                            .size(px(32.))
                                            .p(px(3.))
                                            .border_2()
                                            .border_color(if on {
                                                t.ink
                                            } else {
                                                transparent_black()
                                            })
                                            .rounded(px(6.))
                                            .child(div().size_full().rounded(px(3.)).bg(shade))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.edit(id, cx, |level| {
                                                    level.color = PALETTE[ix].1
                                                })
                                            }))
                                    },
                                ))
                                .child(div().ml(px(8.)).child(item.picker.clone())),
                        )
                    })
            })
            .collect();

        column()
            .w_full()
            .gap(px(24.))
            .child(
                column()
                    .w_full()
                    .child(
                        columns([
                            text("Severity"),
                            text("Name"),
                            text("Color"),
                            text("Filled"),
                            text("Looks like"),
                            empty(),
                        ])
                        .py(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted)
                        .border_b_1()
                        .border_color(t.muted),
                    )
                    .children(rows),
            )
            .child(
                column()
                    .w_full()
                    .gap(px(10.))
                    .px(px(20.))
                    .py(px(18.))
                    .bg(t.band)
                    .rounded(px(8.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Add a level"),
                    )
                    .child(
                        row()
                            .items_end()
                            .gap(px(12.))
                            .child(
                                div()
                                    .w(px(84.))
                                    .child(Field::new("Severity", self.new_severity.clone())),
                            )
                            .child(
                                div()
                                    .w(px(260.))
                                    .child(Field::new("Name", self.new_name.clone())),
                            )
                            .child(
                                Button::new("add", "Add level")
                                    .icon(IconName::Plus)
                                    .size(ButtonSize::Medium)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.add(window, cx)),
                                    ),
                            ),
                    )
                    .child(div().text_size(px(13.)).text_color(hint_color).child(hint)),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(
                        Button::new("save", "Save levels")
                            .primary()
                            .size(ButtonSize::Large)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save(window, cx);
                            })),
                    )
                    .child(
                        Button::new("reset", "Reset to defaults")
                            .size(ButtonSize::Large)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.load(&LevelSet::default(), window, cx);
                                this.edited(cx);
                            })),
                    )
                    .child(if self.failed {
                        div().text_color(t.error).child(self.status.clone())
                    } else {
                        note(self.status.clone(), cx)
                    }),
            )
    }
}
