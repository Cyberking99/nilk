//! Notes: native navigation. A tab bar with the notes and an About tab.
//! The notes tab is a `Navigator` with the platform's header: a note's
//! editor is pushed for a result, a new note is presented as a modal, back
//! asks before dropping edits, `notes://edit/<id>` opens a note, and the
//! open screens come back after Android stops the app.

use nilk::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub id: u32,
    pub title: String,
    pub body: String,
}

/// Serializable for `saved`, which keeps the stack's routes.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Route {
    List,
    Edit(u32),
    /// A new note, presented as a modal.
    New,
}

/// What the editor did: its result, which the list confirms.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edited {
    Saved,
    Deleted,
}

impl Edited {
    fn message(self) -> &'static str {
        match self {
            Edited::Saved => "Note saved.",
            Edited::Deleted => "Note deleted.",
        }
    }
}

/// The notes, for every screen (see `provide_context`).
#[derive(Clone, Copy)]
pub struct Notes(pub Signal<Vec<Note>>);

impl Notes {
    fn get(&self, id: u32) -> Option<Note> {
        self.0.with(|n| n.iter().find(|n| n.id == id).cloned())
    }

    fn save(&self, id: Option<u32>, title: String, body: String) {
        self.0.update(
            |notes| match id.and_then(|id| notes.iter_mut().find(|n| n.id == id)) {
                Some(note) => {
                    note.title = title;
                    note.body = body;
                }
                None => {
                    let id = notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
                    notes.push(Note { id, title, body });
                }
            },
        );
    }

    fn delete(&self, id: u32) {
        self.0.update(|notes| notes.retain(|n| n.id != id));
    }
}

/// `notes://edit/<id>`: that note's editor, over the list.
pub fn parse_link(url: &str) -> Option<Vec<Route>> {
    let id = url.strip_prefix("notes://edit/")?.parse().ok()?;
    Some(vec![Route::List, Route::Edit(id)])
}

// No colour on the main text: the theme's follows dark mode.
const MUTED: Color = Color::new(0xFF75_7575);

fn note_title() -> TextStyle {
    TextStyle::new().font_size(17).font_weight(FontWeight::W600)
}

fn preview() -> TextStyle {
    TextStyle::new().font_size(14).color(MUTED)
}

#[component]
pub fn App() -> Widget {
    let notes = use_signal(|| {
        vec![Note {
            id: 1,
            title: "Welcome".into(),
            body: "Tap a note to edit it; back comes back here.".into(),
        }]
    });
    provide_context(Notes(notes));
    ui! {
        Tabs(children: [
            Tab(title: "Notes", child: Navigator(
                initial: Route::List,
                header: true,
                deep_link: parse_link,
                saved: "notes",
                builder: |route: &Route| match route {
                    Route::List => ui! { NoteList() },
                    Route::Edit(id) => ui! { Editor(id: *id) },
                    Route::New => ui! { Editor() },
                },
            )),
            Tab(title: "About", child: About()),
        ])
    }
}

#[component]
pub fn NoteList() -> Widget {
    use_screen_options(ScreenOptions::new().title("Notes"));
    let nav = use_navigator::<Route>();
    let notes = use_context::<Notes>().expect("App provides the notes");
    // Back from the editor gives `None`, which clears the confirmation.
    let edited = use_signal(|| None::<Edited>);
    let report = move |result: Option<Edited>| edited.set(result);
    let all = notes.0.get();
    let count = all.len();
    ui! {
        SafeArea(child: Padding(padding: EdgeInsets::all(16), child: Column(
            cross_axis_alignment: CrossAxisAlignment::Stretch,
            spacing: 12,
            children: [
                Row(main_axis_alignment: MainAxisAlignment::SpaceBetween, children: [
                    Text("{count} notes", style: preview()),
                    Button(label: "New", on_pressed: move |_| {
                        spawn_then(nav.present_for_result::<Edited>(Route::New), report);
                    }),
                ]),
                if let Some(done) = edited() {
                    Text(done.message())
                },
                Expanded(child: ListView(
                    item_count: count,
                    item_builder: move |i| {
                        let note = all[i].clone();
                        let id = note.id;
                        let first_line = note.body.lines().next().unwrap_or_default().to_string();
                        ui! {
                            GestureDetector(
                                key: id,
                                on_tap: move |_| {
                                    spawn_then(nav.push_for_result::<Edited>(Route::Edit(id)), report);
                                },
                                child: Padding(padding: EdgeInsets::symmetric(0, 10), child: Column(
                                    cross_axis_alignment: CrossAxisAlignment::Start,
                                    spacing: 2,
                                    children: [
                                        Text(note.title, style: note_title()),
                                        Text(first_line, style: preview(), max_lines: 1),
                                    ],
                                )),
                            )
                        }
                    },
                )),
            ],
        )))
    }
}

/// Edits note `id`, or writes a new one (`None`, or no such note).
#[component]
pub fn Editor(id: Option<u32>) -> Widget {
    let nav = use_navigator::<Route>();
    let notes = use_context::<Notes>().expect("App provides the notes");
    let saved = id.and_then(|id| notes.get(id));
    // A link, or a stack restored after the notes were lost, can name a
    // note that isn't there: write a new one instead.
    let id = saved.as_ref().map(|n| n.id);
    use_screen_options(ScreenOptions::new().title(if id.is_some() {
        "Edit note"
    } else {
        "New note"
    }));
    let (title0, body0) = saved.map(|n| (n.title, n.body)).unwrap_or_default();
    let title = use_signal(|| title0.clone());
    let body = use_signal(|| body0.clone());
    let asking = use_signal(|| false);

    // Every back (the header's, the system's, the gesture) comes here
    // first, and asks before losing edits.
    let dirty = use_memo(move || title() != title0 || body() != body0);
    use_back_handler(move || {
        if dirty() && !asking() {
            asking.set(true);
            true
        } else {
            false
        }
    });
    let save = move |_| {
        notes.save(id, title.peek(), body.peek());
        nav.pop_with(Edited::Saved);
    };

    ui! {
        SafeArea(child: Padding(padding: EdgeInsets::all(16), child: Column(
            cross_axis_alignment: CrossAxisAlignment::Stretch,
            spacing: 12,
            children: [
                if asking() {
                    Row(spacing: 8, children: [
                        Expanded(child: Text("Discard your changes?", style: preview())),
                        Button(label: "Keep editing", on_pressed: move |_| asking.set(false)),
                        Button(label: "Discard", on_pressed: move |_| { nav.pop(); }),
                    ])
                },
                TextField(
                    value: title(),
                    on_changed: move |s| title.set(s),
                    decoration: InputDecoration::new().hint_text("Title"),
                ),
                TextField(
                    value: body(),
                    on_changed: move |s| body.set(s),
                    max_lines: 8,
                    decoration: InputDecoration::new().hint_text("Write something"),
                ),
                Row(main_axis_alignment: MainAxisAlignment::End, spacing: 8, children: [
                    if let Some(id) = id {
                        Button(label: "Delete", on_pressed: move |_| {
                            notes.delete(id);
                            nav.pop_with(Edited::Deleted);
                        })
                    },
                    Button(label: "Save", enabled: dirty() && !title().trim().is_empty(), on_pressed: save),
                ]),
            ],
        )))
    }
}

#[component]
pub fn About() -> Widget {
    ui! {
        SafeArea(child: Padding(padding: EdgeInsets::all(16), child: Column(
            cross_axis_alignment: CrossAxisAlignment::Start,
            spacing: 12,
            children: [
                Text("Nilk notes", style: note_title()),
                Text("A demo of native navigation: a header, results, a modal, back handling, tabs and deep links.", style: preview()),
                Text("notes://edit/1 opens the first note.", style: preview()),
            ],
        )))
    }
}

#[cfg(target_os = "android")]
nilk_android::export_app!(App);

#[cfg(target_os = "ios")]
nilk_ios::export_app!(App);
