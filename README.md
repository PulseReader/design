<p align="center">
  <img src="assets/logo/pulsereader-icon.svg" alt="PulseReader logo" width="96">
</p>

<h1 align="center">pulse_design</h1>

<p align="center">GPUI components for the PulseReader log viewer, matching the design canvas. Built for GPUI 0.3.0.</p>

<p align="center">
  <img src="docs/gallery-viewer.png" alt="The component gallery's log viewer: sources, search, level filters, a timeline for each log, the log table and a detail panel" width="100%">
</p>

<p align="center">
  <img src="docs/gallery-sources.png" alt="The gallery's Your sources screen, with projects, servers and saved filters" width="100%">
</p>

Both pictures are the gallery below, running on made-up logs. The app built from these components is [PulseReader](https://github.com/PulseReader/pulse_app).

## Try it

```sh
rustup update stable
cd design
cargo run --example gallery
cargo run --example gallery -- viewer --dark
```

The gallery rebuilds each screen of the design from these components with made-up logs. Screens: `home`, `connect`, `files`, `viewer`, `settings`, `states`.

It follows the system's light or dark setting. `--light` or `--dark` keeps one.

## On a Mac

`app::install(cx)` adds the menu bar and these shortcuts. Elsewhere Ctrl stands in for ⌘.

| Shortcut | Does |
|---|---|
| ⌘F | Find |
| ⌘, | Settings |
| ⌘W | Close the window; the app stays in the Dock |
| ⌘Q | Quit |
| ⌘M | Minimize |
| ⌘H, ⌥⌘H | Hide PulseReader, hide the others |
| ⌃⌘F | Full screen |

GPUI follows the latest stable Rust; Rust 1.97 is too old for 0.3.0. If the Mac build says the Metal compiler is missing, install Xcode, or add `runtime_shaders` to the `gpui_platform` features in `Cargo.toml`.

For the design's fonts, see [assets/fonts](assets/fonts/README.md).

## Use it

```toml
[dependencies]
pulse_design = { git = "ssh://git@github.com/PulseReader/design.git", branch = "main" }
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["font-kit"] }
```

```rust,ignore
gpui_platform::application().run(|cx| {
    pulse_design::app::load_fonts(cx);
    pulse_design::init(false, cx); // true for the dark theme
    pulse_design::app::install(cx);
    // open a window whose root view returns AppFrame::new().child(…)
});
```

Colors come from `cx.theme()`. `Theme::set_dark(true, cx)` switches every window.

## Logo

`Logo::new()` draws the mark in the theme's colors. The files in `assets/logo` are for everything outside the window:

| File | For |
|---|---|
| `pulsereader.icns` | the macOS app icon |
| `pulsereader.ico` | the Windows app icon |
| `pulsereader-icon.svg`, `pulsereader-icon.png` | the icon for Linux, a README or a website |
| `pulsereader-mark.svg`, `-dark`, `-black`, `-white` | the mark without its tile |

On a Mac, start the gallery with `./scripts/run-mac.sh` to see this icon and name in the Dock. It takes the same options as the gallery, such as `viewer --dark`. A plain `cargo run` shows a generic icon, because macOS reads both from an app package.

To make `cargo run --example gallery` do the same, create `design/.cargo/config.toml` with:

```toml
[target.'cfg(target_os = "macos")']
runner = "scripts/run-mac.sh"
```

Your own app needs packaging to get them. With `cargo bundle`, add this to your app's `Cargo.toml`:

```toml
[package.metadata.bundle]
name = "PulseReader"
identifier = "com.example.pulsereader" # use your own
icon = ["design/assets/logo/pulsereader.icns", "design/assets/logo/pulsereader-icon.png"]
```

`Theme::brand`, the header color, is the icon's green. The blue, red and gray in the logo are `accent`, `error` and `muted`.

## What's here

Elements are built fresh in `render`, take `on_…` handlers, and leave the state to you. Entities are made with `cx.new`, keep their own state, and report changes through `cx.subscribe`.

| For | Elements | Entities |
|---|---|---|
| Any screen | `AppFrame`, `Header` (with tabs), `StatusBar`, `PageTitle`, `Field`, `Button`, `IconButton`, `Checkbox`, `Radio`, `Select`, `Icon`, `Logo`, `Scrollbar`, `Splitter` | `TextInput` |
| Viewer | `Sidebar`, `SourceTree`, `LevelFilter`, `LevelToggle`, `LevelBadge`, `DetailPanel`, `SurroundingsBar`, `NoMatches`, `Marker` | `SearchBar`, `TimeRange`, `ZoneSwitch`, `Timeline`, `LogTable` |
| Your sources | `ProjectHeading`, `SourceHeading`, `LogEntry`, `Chip` | `ProjectForm`, `ConfirmDialog`, `FeedbackDialog` |
| Add source | `Select::field` with a New project command, `side_panel`, `NavItem`, `Message`, `CodeBox` | `ProjectForm` |
| Choose logs | `FileSetTable` | |
| Project settings | `FormatSample`, `FieldTable` | `ProjectDetails`, `LevelEditor`, `ColorPicker` |
| Problems | `Banner`, `Footnote`, `Message` | |

`model` holds the rules with no GPUI in them, and has tests: severity levels, project names, saved and recent searches, date ranges and calendar months, `field=value` search terms, match finding, timeline bars and labels, rotated file names, times, and JSON formatting.

`examples/gallery/viewer.rs` shows how the viewer's parts are wired together, and `store.rs` how projects tie the screens together.

## Left to the app

These draw and report; they don't read logs. Your app supplies file reading, SSH, format parsing, and regular expressions: `SearchOptions::regex` says when to use one, and `LogTable::set_highlighter` takes the matches.

Your app also keeps things between runs. The gallery only holds them in memory.

- **Levels:** each project has its own. Store them when `LevelEditorEvent::Saved` arrives. When a project is opened, set the `LevelSet` global to its levels, then call `LevelEditor::set_project`.
- **Searches:** store `SearchBar::history` when `SearchBarEvent::HistoryChanged` arrives, and give it back with `set_history` at startup.
- **Time zone:** when `ZoneSwitchEvent::Changed` arrives, pass its `Clock` to `set_clock` on `TimeRange`, `Timeline` and `LogTable`, and to `DetailPanel::new`. Store the choice and give it back to `ZoneSwitch::new`. `Clock::LOCAL` follows this computer's time zone, including summer time.
- **Panel and column sizes:** `Sidebar` and `DetailPanel` report the width they were dragged to, and you pass it back in. For the log's columns, store `LogTable::columns` when `LogTableEvent::ColumnsResized` arrives, and give it back with `set_columns`.
- **Projects and sources:** the components draw them and report what was clicked. The design keeps one project, UnMapped, that can't be deleted and takes in the sources of deleted projects; `store.rs` shows how. Ask with a `ConfirmDialog` when `LogEvent::Remove` or `SourceEvent::Remove` arrives.
- **Connections:** a project holds sources, and a source holds logs. A source is this computer or one server, and connects or disconnects as a whole. `SourceHeading` also folds its logs away and asks to be removed: `SourceEvent::Remove` means every log of that source in that project. When `SourceEvent::Connect` arrives, act on every log of that source, and give `SourceHeading` and each of its `LogEntry`s the same `LinkState`.
- **Feedback:** `FeedbackDialog` collects a bug report or a request for help; it sends nothing. Create the GitHub issue when `FeedbackDialogEvent::Submitted` arrives, with `FeedbackKind::label` as its label, and add version and system details only if `include_details` is on. `Cancelled` carries the draft, so you can open the dialog with it next time.

`TextInput::rows(5)` makes a text box that wraps and takes several lines. Enter adds a line there instead of submitting.
