use std::collections::HashMap;

use gpui::{Context, EventEmitter, SharedString};
use pulse_design::*;

pub const PLACES: [(&str, &str, &str); 4] = [
    ("This computer", "Following /var/log/checkout", ""),
    (
        "prod-web-02",
        "Streaming over SSH as deploy",
        "Disconnected",
    ),
    (
        "prod-web-03",
        "Streaming over SSH as deploy",
        "Connection lost at 13:58",
    ),
    (
        "staging",
        "Streaming over SSH as ops",
        "Not connected since yesterday",
    ),
];

#[derive(Clone)]
pub struct Project {
    pub id: usize,
    pub name: SharedString,
    pub levels: LevelSet,
    pub roles: HashMap<(usize, SharedString), FieldRole>,
    pub pattern: SharedString,
}

#[derive(Clone)]
pub struct Source {
    pub id: usize,
    pub project: usize,
    pub place: usize,
    pub name: SharedString,
    pub files: usize,
    pub format: SharedString,
    pub filters: Vec<SharedString>,
    pub live: bool,
    pub dropped: bool,
    pub ticked: bool,
}

impl Source {
    pub fn place_name(&self) -> &'static str {
        PLACES[self.place].0
    }

    pub fn status(&self) -> &'static str {
        let (_, up, down) = PLACES[self.place];
        match (self.live, self.dropped) {
            (true, _) => up,
            (false, true) => "Disconnected",
            (false, false) => down,
        }
    }
}

pub const UNMAPPED: usize = 0;

struct Past {
    projects: Vec<Project>,
    sources: Vec<Source>,
    current: usize,
    view: Option<Vec<usize>>,
    text: SharedString,
}

pub struct Opened;

pub struct Store {
    pub projects: Vec<Project>,
    pub sources: Vec<Source>,
    current: usize,
    view: Option<Vec<usize>>,
    past: Option<Past>,
    next_id: usize,
}

impl EventEmitter<Opened> for Store {}

pub const PATTERN: &str = r"^(?<time>\S+ \S+) \[(?<thread>[^\]]+)\] (?<level>\w+) (?<message>.*)$";

impl Store {
    pub fn new() -> Self {
        let source = |id,
                      project,
                      place,
                      name: &'static str,
                      files,
                      format: &'static str,
                      filters: &[&'static str]| Source {
            id,
            project,
            place,
            name: name.into(),
            files,
            format: format.into(),
            filters: filters.iter().map(|f| (*f).into()).collect(),
            live: place < 2,
            dropped: false,
            ticked: project == 1,
        };
        let mut store = Self {
            projects: Vec::new(),
            sources: vec![
                source(
                    11,
                    1,
                    0,
                    "checkout-api",
                    4,
                    "JSON",
                    &["level=Error", "gateway=north"],
                ),
                source(
                    12,
                    1,
                    1,
                    "payments",
                    2,
                    "Logfmt",
                    &["reason=gateway_timeout"],
                ),
                source(13, 1, 1, "syslog", 2, "Syslog", &[]),
                source(
                    14,
                    2,
                    2,
                    "payments",
                    2,
                    "Logfmt",
                    &["level=Warn", "attempt=2"],
                ),
                source(15, 2, 1, "syslog", 3, "Syslog", &["process=sshd"]),
                source(16, 3, 3, "checkout-api", 1, "JSON", &[]),
            ],
            current: 1,
            view: None,
            past: None,
            next_id: 100,
        };
        for (id, name) in [
            (1, "Checkout incident"),
            (2, "Payment retries"),
            (3, "Staging"),
            (UNMAPPED, "UnMapped"),
        ] {
            store.projects.push(Self::project(id, name.into()));
        }
        store
    }

    fn project(id: usize, name: SharedString) -> Project {
        Project {
            id,
            name,
            levels: LevelSet::default(),
            roles: HashMap::new(),
            pattern: PATTERN.into(),
        }
    }

    pub fn current(&self) -> Option<&Project> {
        self.projects
            .iter()
            .find(|p| p.id == self.current)
            .or(self.projects.first())
    }

    pub fn current_mut(&mut self) -> Option<&mut Project> {
        let id = self.current()?.id;
        self.projects.iter_mut().find(|p| p.id == id)
    }

    pub fn current_name(&self) -> SharedString {
        self.current()
            .map_or_else(|| "No project".into(), |p| p.name.clone())
    }

    pub fn name_of(&self, project: usize) -> SharedString {
        self.projects
            .iter()
            .find(|p| p.id == project)
            .map(|p| p.name.clone())
            .unwrap_or_default()
    }

    pub fn sources_of(&self, project: usize) -> impl Iterator<Item = &Source> {
        self.sources.iter().filter(move |s| s.project == project)
    }

    pub fn shown(&self) -> (Vec<&Source>, bool) {
        let Some(project) = self.current() else {
            return (Vec::new(), false);
        };
        let whole: Vec<_> = self.sources_of(project.id).collect();
        let Some(ids) = &self.view else {
            return (whole, false);
        };
        let shown: Vec<_> = self
            .sources
            .iter()
            .filter(|s| ids.contains(&s.id))
            .collect();
        let partial = whole.iter().any(|s| !ids.contains(&s.id));
        (shown, partial)
    }

    pub fn use_project(&mut self, id: usize, cx: &mut Context<Self>) {
        self.current = id;
        if let Some(project) = self.current() {
            cx.set_global(project.levels.clone());
        }
        cx.notify();
    }

    pub fn open(&mut self, project: usize, sources: Option<Vec<usize>>, cx: &mut Context<Self>) {
        self.view = sources;
        self.use_project(project, cx);
        cx.emit(Opened);
    }

    pub fn names(&self, except: Option<usize>) -> Vec<SharedString> {
        self.projects
            .iter()
            .filter(|p| Some(p.id) != except)
            .map(|p| p.name.clone())
            .collect()
    }

    pub fn create_project(&mut self, name: SharedString, cx: &mut Context<Self>) {
        self.next_id += 1;
        self.past = None;
        self.projects.insert(0, Self::project(self.next_id, name));
        self.use_project(self.next_id, cx);
    }

    pub fn change(&mut self, what: String, cx: &mut Context<Self>, edit: impl FnOnce(&mut Self)) {
        self.past = Some(Past {
            projects: self.projects.clone(),
            sources: self.sources.clone(),
            current: self.current,
            view: self.view.clone(),
            text: what.into(),
        });
        edit(self);
        self.share_links();
        cx.notify();
    }

    fn share_links(&mut self) {
        let mut links = HashMap::new();
        for source in &mut self.sources {
            let link = (source.live, source.dropped);
            let (live, dropped) = *links.entry((source.project, source.place)).or_insert(link);
            (source.live, source.dropped) = (live, dropped);
        }
    }

    pub fn connect(&mut self, project: usize, place: usize, on: bool, cx: &mut Context<Self>) {
        for source in &mut self.sources {
            if source.project == project && source.place == place {
                (source.live, source.dropped) = (on, !on);
            }
        }
        cx.notify();
    }

    pub fn undo_text(&self) -> Option<SharedString> {
        self.past.as_ref().map(|past| past.text.clone())
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(past) = self.past.take() {
            self.projects = past.projects;
            self.sources = past.sources;
            self.view = past.view;
            self.use_project(past.current, cx);
        }
    }

    pub fn forget(&mut self, cx: &mut Context<Self>) {
        self.past = None;
        cx.notify();
    }

    pub fn home_name(&self) -> SharedString {
        self.name_of(UNMAPPED)
    }

    pub fn is_blank(&self) -> bool {
        self.sources.is_empty() && self.projects.iter().all(|p| p.id == UNMAPPED)
    }

    pub fn rename(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        self.projects
            .iter_mut()
            .filter(|p| p.id == id)
            .for_each(|p| p.name = name.clone());
        cx.notify();
    }

    pub fn duplicate(&mut self, id: usize, cx: &mut Context<Self>) -> Option<SharedString> {
        let at = self.projects.iter().position(|p| p.id == id)?;
        let names = self.names(None);
        self.next_id += 1;
        let copy = Project {
            id: self.next_id,
            name: copy_name(&self.projects[at].name, names.iter().map(|n| n.as_ref())).into(),
            ..self.projects[at].clone()
        };
        let (new, name) = (copy.id, copy.name.clone());
        let at = if id == UNMAPPED { at } else { at + 1 };
        self.projects.insert(at, copy);
        let sources: Vec<_> = self.sources_of(id).cloned().collect();
        for source in sources {
            self.next_id += 1;
            self.sources.push(Source {
                id: self.next_id,
                project: new,
                ticked: false,
                ..source
            });
        }
        self.past = None;
        cx.notify();
        Some(name)
    }

    pub fn delete(&mut self, id: usize, cx: &mut Context<Self>) {
        if id == UNMAPPED {
            return;
        }
        self.change("The project was deleted.".into(), cx, |store| {
            store.projects.retain(|p| p.id != id);
            for source in store.sources.iter_mut().filter(|s| s.project == id) {
                source.project = UNMAPPED;
            }
            store.view = None;
        });
        if let Some(first) = self.projects.first().map(|p| p.id) {
            self.use_project(first, cx);
        }
    }

    pub fn add_remote(
        &mut self,
        name: SharedString,
        files: usize,
        format: SharedString,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.current().map(|p| p.id) else {
            return;
        };
        self.past = None;
        if let Some(source) = self
            .sources
            .iter_mut()
            .find(|s| s.project == project && s.place == 1 && s.name == name)
        {
            source.files = files;
        } else {
            self.next_id += 1;
            self.sources.push(Source {
                id: self.next_id,
                project,
                place: 1,
                name,
                files,
                format,
                filters: Vec::new(),
                live: true,
                dropped: false,
                ticked: false,
            });
        }
        self.connect(project, 1, true, cx);
    }
}
