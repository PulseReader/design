use std::{collections::HashSet, rc::Rc};

use gpui::{App, IntoElement, RenderOnce, SharedString, Window, prelude::*, px};

use super::{Handler, LevelToggle, Select, row};
use crate::{Level, OTHER_LEVEL};

/// A lowest-severity menu, then one switch per level. The menu is a shortcut
/// for the switches, so both always describe the same set of hidden levels.
#[derive(IntoElement)]
pub struct LevelFilter {
    levels: Vec<(Level, usize)>,
    other: usize,
    hidden: HashSet<String>,
    on_change: Option<Handler<HashSet<String>>>,
}

impl LevelFilter {
    /// Levels come highest first. `other` counts lines without a known level.
    pub fn new(levels: Vec<(Level, usize)>, other: usize, hidden: HashSet<String>) -> Self {
        Self {
            levels,
            other,
            hidden,
            on_change: None,
        }
    }

    pub fn on_change(
        mut self,
        f: impl Fn(&HashSet<String>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

fn below(names: &[String], floor: usize) -> HashSet<String> {
    if floor == 0 {
        return HashSet::new();
    }
    let other = std::iter::once(OTHER_LEVEL.to_string());
    names[..floor].iter().cloned().chain(other).collect()
}

fn floor(names: &[String], hidden: &HashSet<String>) -> Option<usize> {
    if hidden.is_empty() {
        return Some(0);
    }
    let floor = names
        .iter()
        .take_while(|name| hidden.contains(*name))
        .count();
    let rest = names[floor..].iter().any(|name| hidden.contains(name));
    (floor > 0 && floor < names.len() && !rest).then_some(floor)
}

impl RenderOnce for LevelFilter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let names: Vec<String> = self.levels.iter().rev().map(|l| l.0.name.clone()).collect();
        let now = floor(&names, &self.hidden);
        let mut options: Vec<SharedString> = vec!["Any severity".into()];
        options.extend(names.iter().enumerate().skip(1).map(|(ix, name)| {
            if ix + 1 == names.len() {
                format!("{name} only").into()
            } else {
                format!("{name} and above").into()
            }
        }));
        let selected = now.unwrap_or(options.len());
        if now.is_none() {
            options.push("Custom".into());
        }
        let menu = (names.len() > 1).then(|| {
            let on_change = self.on_change.clone();
            Select::new("severity", "Lowest severity to show", options, selected).on_change(
                move |ix, window, cx| {
                    if let Some(on_change) = on_change.as_ref().filter(|_| *ix < names.len()) {
                        on_change(&below(&names, *ix), window, cx);
                    }
                },
            )
        });
        let (hidden, on_change) = (self.hidden, self.on_change);
        let toggle = |toggle: LevelToggle, name: String| {
            let mut next = hidden.clone();
            if !next.remove(&name) {
                next.insert(name);
            }
            toggle.when_some(on_change.clone(), |this, f| {
                this.on_change(move |_, window, cx| f(&next, window, cx))
            })
        };
        let other = (self.other > 0).then(|| {
            let on = !hidden.contains(OTHER_LEVEL);
            toggle(LevelToggle::other(self.other, on), OTHER_LEVEL.into())
        });
        row()
            .flex_wrap()
            .gap(px(6.))
            .text_size(px(13.))
            .children(menu)
            .children(self.levels.into_iter().map(|(level, count)| {
                let name = level.name.clone();
                let on = !hidden.contains(&name);
                toggle(LevelToggle::new(level, count, on), name)
            }))
            .children(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_and_the_switches_agree() {
        let names = ["Debug", "Info", "Warn", "Error"].map(String::from);
        for ix in 0..names.len() {
            assert_eq!(floor(&names, &below(&names, ix)), Some(ix));
        }
        let hidden = |list: &[&str]| list.iter().map(|name| name.to_string()).collect();
        assert_eq!(floor(&names, &hidden(&["Debug", "Info"])), Some(2));
        assert_eq!(floor(&names, &hidden(&["Info"])), None);
        assert_eq!(floor(&names, &hidden(&["Debug", "Warn"])), None);
        assert_eq!(floor(&names, &hidden(&[OTHER_LEVEL])), None);
        assert_eq!(floor(&names, &names.iter().cloned().collect()), None);
    }
}
