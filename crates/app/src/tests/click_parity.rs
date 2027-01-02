// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for how a quick run of clicks counts (#425): GPUI keeps counting 3, 4, 5... while
//! the clicks stay close in time and place, but only the even ones are double-clicks on Windows.

use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, point, px};

use super::kit::single_click;
use super::*;
use crate::press_guard::is_double_click;

/// One press and release of the left button with this click count.
fn click(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers, click_count: usize) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count,
    });
    cx.run_until_parked();
}

#[test]
fn only_even_counts_from_two_are_double_clicks() {
    let table = [
        (0, false),
        (1, false),
        (2, true),
        (3, false),
        (4, true),
        (5, false),
        (6, true),
        (7, false),
    ];
    for (count, expected) in table {
        assert_eq!(is_double_click(count), expected, "count {count}");
    }
}

/// Clicking again and again in one spot: the 2nd click opens the folder, the 3rd (a plain click
/// on whatever is under the cursor in the new folder) opens nothing, the 4th is a double-click.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn a_run_of_clicks_opens_on_the_even_ones_only(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![dir("one")]);
    fs.insert_dir(r"C:\t\one", vec![dir("inner")]);
    fs.insert_many(r"C:\t\one\inner", 1);
    let (ws, cx) = setup_workspace(cx, fs, r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);

    click(cx, at, Modifiers::none(), 1);
    assert!(
        view.update(cx, |v, _| loaded(r"C:\t")(v)),
        "1: only selects"
    );
    click(cx, at, Modifiers::none(), 2);
    wait_until(cx, &view, "2: opens", loaded(r"C:\t\one"));
    click(cx, at, Modifiers::none(), 3);
    assert!(
        view.update(cx, |v, _| loaded(r"C:\t\one")(v)),
        "3: a plain click, nothing opens"
    );
    click(cx, at, Modifiers::none(), 4);
    wait_until(cx, &view, "4: opens", loaded(r"C:\t\one\inner"));
}

/// Ctrl+double-click opens a new tab on the 2nd and the 4th click of a run, not on the 3rd.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn ctrl_double_click_opens_a_tab_on_even_counts_only(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![dir("a"), dir("b"), dir("c")]);
    for name in ["a", "b", "c"] {
        fs.insert_many(format!(r"C:\t\{name}"), 1);
    }
    let (ws, cx) = setup_workspace(cx, fs, r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let tabs = |cx: &mut VisualTestContext| ws.update(cx, |ws, cx| tab_paths(ws, cx).len());
    assert_eq!(tabs(cx), 1);

    click(cx, at(0.), ctrl, 1);
    click(cx, at(0.), ctrl, 2);
    assert_eq!(tabs(cx), 2, "count 2");
    click(cx, at(1.), ctrl, 3);
    assert_eq!(tabs(cx), 2, "count 3 is a plain Ctrl+click");
    click(cx, at(2.), ctrl, 4);
    assert_eq!(tabs(cx), 3, "count 4");
    let mut paths = ws.update(cx, |ws, cx| tab_paths(ws, cx));
    paths.sort();
    assert_eq!(
        paths,
        [
            Some(PathBuf::from(r"C:\t")),
            Some(PathBuf::from(r"C:\t\a")),
            Some(PathBuf::from(r"C:\t\c")),
        ]
    );
}

/// Turns "Open items with a single click" on in the settings store, not only in the list prefs:
/// the workspace applies the stored settings again whenever they change (navigating can change
/// them), which would switch a prefs-only setting back off in the middle of a test.
fn store_single_click(cx: &mut VisualTestContext) {
    use crate::settings::SettingsStore;
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| s.update(|st| st.single_click = true, cx));
        crate::prefs::apply(&SettingsStore::global(cx).read(cx).settings.clone(), cx);
    });
}

/// A folder tree where each level has one subfolder: `C:\t\a\b\c\d`.
fn nested_fs() -> Arc<FakeFs> {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![dir("a")]);
    fs.insert_dir(r"C:\t\a", vec![dir("b")]);
    fs.insert_dir(r"C:\t\a\b", vec![dir("c")]);
    fs.insert_dir(r"C:\t\a\b\c", vec![dir("d")]);
    fs.insert_dir(r"C:\t\a\b\c\d", Vec::new());
    fs
}

/// "Open items with a single click": every click of a quick run opens, so three clicks at one spot
/// go down three levels, as in File Explorer (#425).
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn single_click_mode_opens_on_every_click_of_a_run(cx: &mut TestAppContext) {
    let (ws, cx) = setup_workspace(cx, nested_fs(), r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    store_single_click(cx);
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);

    click(cx, at, Modifiers::none(), 1);
    wait_until(cx, &view, "1: a", loaded(r"C:\t\a"));
    click(cx, at, Modifiers::none(), 2);
    wait_until(cx, &view, "2: b", loaded(r"C:\t\a\b"));
    click(cx, at, Modifiers::none(), 3);
    wait_until(cx, &view, "3: c", loaded(r"C:\t\a\b\c"));
    single_click(false, cx);
}

/// Double-click mode: of a run of four clicks, the 2nd and the 4th open, two levels (#425).
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn double_click_mode_opens_on_even_counts_in_nested_folders(cx: &mut TestAppContext) {
    single_click(false, cx);
    let (ws, cx) = setup_workspace(cx, nested_fs(), r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);

    click(cx, at, Modifiers::none(), 1);
    assert!(
        view.update(cx, |v, _| loaded(r"C:\t")(v)),
        "1: only selects"
    );
    click(cx, at, Modifiers::none(), 2);
    wait_until(cx, &view, "2: a", loaded(r"C:\t\a"));
    click(cx, at, Modifiers::none(), 3);
    assert!(view.update(cx, |v, _| loaded(r"C:\t\a")(v)), "3: nothing");
    click(cx, at, Modifiers::none(), 4);
    wait_until(cx, &view, "4: b", loaded(r"C:\t\a\b"));
}

/// Single-click mode: the 2nd click of a run lands on the file the 1st one launched, which stays
/// under the cursor. It must not launch it again.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn single_click_mode_launches_a_file_once_per_run(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![file("f.bin", 1), file("g.bin", 1)]);
    let shell = Arc::new(FakeShell::default());
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::clone(&shell), r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    store_single_click(cx);
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));

    click(cx, at(0.), Modifiers::none(), 1);
    click(cx, at(0.), Modifiers::none(), 2);
    wait_shell_in(cx, "f.bin launched", || !shell.opened.lock().is_empty());
    // A later run on another file proves nothing else was launched in between.
    click(cx, at(1.), Modifiers::none(), 1);
    wait_shell_in(cx, "g.bin launched", || shell.opened.lock().len() >= 2);
    let mut opened = shell.opened.lock().clone();
    opened.sort();
    assert_eq!(
        opened,
        [PathBuf::from(r"C:\t\f.bin"), PathBuf::from(r"C:\t\g.bin")]
    );
    single_click(false, cx);
}

/// Normal image activation uses the same Quick Look card as Space, with no shell launch.
#[gpui::test]
fn opening_an_image_in_either_click_mode_shows_the_picture(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    let png = png_bytes(40, 30);
    fs.insert_dir(
        r"C:\q",
        vec![file("photo.PNG", png.len() as u64), file("text.bin", 1)],
    );
    let photo = Path::new(r"C:\q").join("photo.PNG");
    fs.set_content(&photo, png);
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));
    let image_loaded = |v: &Explorer, cx: &App| {
        v.quick_look.open
            && v.preview.read(cx).shown().is_some_and(|p| {
                p.path == photo && matches!(p.body, crate::explorer::PreviewBody::Image { .. })
            })
    };

    click(cx, at(0.), Modifiers::none(), 1);
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    click(cx, at(0.), Modifiers::none(), 2);
    wait_until_app(cx, &view, "double click opens image", image_loaded);
    assert!(shell.opened.lock().is_empty());

    cx.simulate_keystrokes("escape");
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    cx.executor().advance_clock(Duration::from_secs(1));
    single_click(true, cx);
    cx.run_until_parked();
    click(cx, at(0.), Modifiers::none(), 1);
    wait_until_app(cx, &view, "single click opens image", image_loaded);
    assert!(shell.opened.lock().is_empty());

    cx.simulate_keystrokes("escape");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    click(cx, at(1.), Modifiers::none(), 1);
    wait_shell_in(cx, "non-image opens externally", || {
        !shell.opened.lock().is_empty()
    });
    assert_eq!(*shell.opened.lock(), [Path::new(r"C:\q").join("text.bin")]);
    single_click(false, cx);
}

/// Keyboard activation opens the image in-place and leaves the existing external Open action
/// available from its card.
#[gpui::test]
fn enter_on_an_image_opens_quick_look_with_external_open_available(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    let png = png_bytes(40, 30);
    fs.insert_dir(r"C:\q", vec![file("photo.png", png.len() as u64)]);
    let photo = Path::new(r"C:\q").join("photo.png");
    fs.set_content(&photo, png);
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.simulate_keystrokes("down enter");
    wait_until_app(cx, &view, "image opens on Enter", |v, cx| {
        v.quick_look.open
            && v.preview.read(cx).shown().is_some_and(|p| {
                p.path == photo && matches!(p.body, crate::explorer::PreviewBody::Image { .. })
            })
    });
    assert!(shell.opened.lock().is_empty());
    cx.simulate_keystrokes("enter");
    wait_shell_in(cx, "Quick Look Enter opens external viewer", || {
        !shell.opened.lock().is_empty()
    });
    assert_eq!(*shell.opened.lock(), [photo]);
}

/// PDF activation follows the configured click count, like pictures, and never invokes the
/// shell until the user chooses the external viewer.
#[gpui::test]
fn opening_a_pdf_in_either_click_mode_shows_native_quick_look(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\q", vec![file("report.pdf", 100)]);
    let path = Path::new(r"C:\q").join("report.pdf");
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);
    let pdf_loaded = |v: &Explorer, cx: &App| {
        v.quick_look.open
            && v.preview.read(cx).shown().is_some_and(|p| {
                p.path == path && matches!(p.body, crate::explorer::PreviewBody::Pdf(_))
            })
    };

    click(cx, at, Modifiers::none(), 1);
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    click(cx, at, Modifiers::none(), 2);
    wait_until_app(cx, &view, "double click opens PDF", pdf_loaded);
    assert!(shell.opened.lock().is_empty());
    cx.simulate_keystrokes("escape");
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    cx.executor().advance_clock(Duration::from_secs(1));
    single_click(true, cx);
    cx.run_until_parked();
    click(cx, at, Modifiers::none(), 1);
    wait_until_app(cx, &view, "single click opens PDF", pdf_loaded);
    assert!(shell.opened.lock().is_empty());
    let open = cx
        .debug_bounds("ql-open")
        .expect("external Open is visible");
    cx.simulate_click(open.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    wait_shell_in(cx, "external Open", || !shell.opened.lock().is_empty());
    assert_eq!(*shell.opened.lock(), [path]);
    single_click(false, cx);
}

/// Office OOXML files open in the read-only viewer with ordinary activation; legacy Office
/// formats retain their external association.
#[gpui::test]
fn opening_office_files_uses_read_only_quick_look(cx: &mut TestAppContext) {
    use crate::explorer::PreviewBody;
    use arke_core::office::fixtures;
    single_click(false, cx);
    let fs = FakeFs::new();
    let files = [
        (
            "a.DOCX",
            fixtures::docx(r#"<w:p><w:r><w:t>Hi</w:t></w:r></w:p>"#),
        ),
        (
            "b.xlsx",
            fixtures::xlsx(
                &[("Data", r#"<row r="1"><c r="A1"><v>1</v></c></row>"#)],
                &[],
                "",
            ),
        ),
        ("c.pptx", fixtures::pptx(&[("One", &["a"])], None)),
        ("d.xls", b"old".to_vec()),
    ];
    let base = Path::new(r"C:\q");
    fs.insert_dir(
        r"C:\q",
        files
            .iter()
            .map(|(name, bytes)| file(name, bytes.len() as u64))
            .collect(),
    );
    for (name, bytes) in files {
        fs.set_content(base.join(name), bytes);
    }
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));
    for (ix, name) in ["a.DOCX", "b.xlsx", "c.pptx"].into_iter().enumerate() {
        let path = base.join(name);
        click(cx, at(ix as f32), Modifiers::none(), 1);
        assert!(!view.update(cx, |v, _| v.quick_look.open));
        click(cx, at(ix as f32), Modifiers::none(), 2);
        wait_until_app(cx, &view, "Office preview", |v, cx| {
            v.quick_look.open
                && v.preview.read(cx).shown().is_some_and(|p| {
                    p.path == path
                        && match ix {
                            0 => matches!(p.body, PreviewBody::Document(_)),
                            1 => matches!(p.body, PreviewBody::Workbook(_)),
                            _ => matches!(p.body, PreviewBody::Slides(_)),
                        }
                })
        });
        assert!(shell.opened.lock().is_empty());
        cx.simulate_keystrokes("escape");
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    click(cx, at(3.), Modifiers::none(), 2);
    wait_shell_in(cx, "legacy Excel opens externally", || {
        !shell.opened.lock().is_empty()
    });
    assert_eq!(*shell.opened.lock(), [base.join("d.xls")]);
}

/// Markdown uses the existing rendered document; bounded basic sequence diagrams use the
/// native image stage. Unsupported diagrams preserve their source without invoking PlantUML.
/// Text and source formats have their own reading-preview regression.
#[gpui::test]
fn opening_markdown_and_plantuml_uses_local_quick_look(cx: &mut TestAppContext) {
    use crate::explorer::PreviewBody;
    single_click(false, cx);
    let fs = FakeFs::new();
    let files = [
        ("a.MD", "# Markdown\n\n**Bold** body".as_bytes()),
        ("b.markdown", "# Other Markdown".as_bytes()),
        ("c.PUML", "@startuml\nA -> B: hello\n@enduml".as_bytes()),
        (
            "d.plantuml",
            "@startuml\n!include https://example.invalid/include.puml\nA -> B: hi\n@enduml"
                .as_bytes(),
        ),
    ];
    let base = Path::new(r"C:\q");
    fs.insert_dir(
        r"C:\q",
        files
            .iter()
            .map(|(name, body)| file(name, body.len() as u64))
            .collect(),
    );
    for (name, body) in files {
        fs.set_content(base.join(name), body.to_vec());
    }
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));
    for (ix, name) in ["a.MD", "b.markdown", "c.PUML", "d.plantuml"]
        .into_iter()
        .enumerate()
    {
        let path = base.join(name);
        click(cx, at(ix as f32), Modifiers::none(), 1);
        assert!(!view.update(cx, |v, _| v.quick_look.open));
        click(cx, at(ix as f32), Modifiers::none(), 2);
        wait_until_app(cx, &view, "native document preview", |v, cx| {
            v.quick_look.open
                && v.preview.read(cx).shown().is_some_and(|p| {
                    p.path == path
                        && match &p.body {
                            PreviewBody::Markdown(doc) if ix < 2 => {
                                doc.text_for_test().contains("Markdown")
                            }
                            PreviewBody::Image { width, height, .. } if ix == 2 => {
                                *width > 0 && *height > 0
                            }
                            PreviewBody::Text { doc, .. } if ix == 3 => doc
                                .line_for_test(1)
                                .is_some_and(|line| line.starts_with("!include")),
                            _ => false,
                        }
                })
        });
        assert!(shell.opened.lock().is_empty());
        cx.simulate_keystrokes("escape");
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }

    // Enter while Quick Look is open still launches the explicit external association.
    click(cx, at(3.), Modifiers::none(), 1);
    cx.simulate_keystrokes("enter");
    wait_until_app(cx, &view, "PlantUML opens on Enter", |v, cx| {
        v.quick_look.open
            && v.preview.read(cx).shown().is_some_and(|p| {
                p.path == base.join("d.plantuml") && matches!(p.body, PreviewBody::Text { .. })
            })
    });
    cx.simulate_keystrokes("enter");
    wait_shell_in(cx, "explicit external Open", || {
        !shell.opened.lock().is_empty()
    });
    assert_eq!(*shell.opened.lock(), [base.join("d.plantuml")]);
}

/// Unrecognized-file activation remains external, with an independent view. The explicit
/// external Open path may leave the preview's selection/focus active; do not reuse it
/// as the starting state of the ordinary-file regression.
#[gpui::test]
fn ordinary_file_activation_stays_external(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    let base = Path::new(r"C:\q");
    let body = b"external text";
    fs.insert_dir(r"C:\q", vec![file("notes.bin", body.len() as u64)]);
    fs.set_content(base.join("notes.bin"), body.to_vec());
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);
    click(cx, at, Modifiers::none(), 1);
    assert!(!view.update(cx, |v, _| v.quick_look.open));
    click(cx, at, Modifiers::none(), 2);
    wait_shell_in(cx, "ordinary file opens normally", || {
        !shell.opened.lock().is_empty()
    });
    assert_eq!(*shell.opened.lock(), [base.join("notes.bin")]);
    assert!(!view.update(cx, |v, _| v.quick_look.open));
}

/// TXT, JSON and common config/data formats use the same read-only source reader. JSON
/// source is preserved exactly even when malformed; opening it never invokes an editor.
#[gpui::test]
fn opening_text_json_and_common_formats_uses_read_only_quick_look(cx: &mut TestAppContext) {
    use crate::explorer::PreviewBody;
    single_click(false, cx);
    let files = [
        ("a.TXT", "first line\nsecond line"),
        ("b.JSON", r#"{"answer": 42}"#),
        ("c.json", r#"{"trailing": "#),
        ("d.csv", "name,quantity\nbook,2"),
        ("e.yaml", "name: aevra"),
    ];
    let base = Path::new(r"C:\q");
    let fs = FakeFs::new();
    fs.insert_dir(
        r"C:\q",
        files
            .iter()
            .map(|(name, body)| file(name, body.len() as u64))
            .collect(),
    );
    for (name, body) in files {
        fs.set_content(base.join(name), body.as_bytes().to_vec());
    }
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    for (ix, (name, body)) in files.into_iter().enumerate() {
        let path = base.join(name);
        let at = point(
            bounds.left() + px(60.),
            bounds.top() + row * (ix as f32 + 0.5),
        );
        click(cx, at, Modifiers::none(), 1);
        assert!(!view.update(cx, |v, _| v.quick_look.open));
        // Text/TXT via mouse activation, JSON via Enter, remaining types via mouse.
        if ix == 1 {
            cx.simulate_keystrokes("enter");
        } else {
            click(cx, at, Modifiers::none(), 2);
        }
        wait_until_app(cx, &view, "native text source", |v, cx| {
            v.quick_look.open
                && v.preview.read(cx).shown().is_some_and(|p| {
                    p.path == path
                        && matches!(&p.body, PreviewBody::Text { doc, .. }
                        if body.lines().enumerate().all(|(i, line)|
                            doc.line_for_test(i).as_deref() == Some(line)))
                })
        });
        assert!(shell.opened.lock().is_empty());
        assert!(
            shell.ops().is_empty(),
            "reader did not request any file writes"
        );
        if ix == files.len() - 1 {
            // The existing explicit Open keyboard action still opens it in its associated app.
            cx.simulate_keystrokes("enter");
            wait_shell_in(cx, "external Open remains available", || {
                !shell.opened.lock().is_empty()
            });
            assert_eq!(*shell.opened.lock(), [path]);
        } else {
            cx.simulate_keystrokes("escape");
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
        }
    }
}

#[gpui::test]
fn single_click_json_opens_native_text_preview(cx: &mut TestAppContext) {
    use crate::explorer::PreviewBody;
    single_click(true, cx);
    let body = br#"{"enabled":true}"#;
    let fs = FakeFs::new();
    let path = Path::new(r"C:\q").join("settings.JSON");
    fs.insert_dir(r"C:\q", vec![file("settings.JSON", body.len() as u64)]);
    fs.set_content(&path, body.to_vec());
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);
    click(cx, at, Modifiers::none(), 1);
    wait_until_app(cx, &view, "JSON preview", |v, cx| {
        v.quick_look.open
            && v.preview.read(cx).shown().is_some_and(|p| {
                p.path == path
                    && matches!(&p.body, PreviewBody::Text { doc, .. }
                    if doc.line_for_test(0).as_deref() == Some(r#"{"enabled":true}"#))
            })
    });
    assert!(shell.opened.lock().is_empty());
    assert!(shell.ops().is_empty());
    single_click(false, cx);
}

/// Single-click mode follows the same activation path without changing ordinary selection.
#[gpui::test]
fn single_click_markdown_opens_native_reading_preview(cx: &mut TestAppContext) {
    single_click(true, cx);
    let body = b"# Single-click Markdown";
    let fs = FakeFs::new();
    let base = Path::new(r"C:\q");
    fs.insert_dir(r"C:\q", vec![file("notes.md", body.len() as u64)]);
    fs.set_content(base.join("notes.md"), body.to_vec());
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\q");
    wait_until(cx, &view, "load", loaded(r"C:\q"));
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = point(bounds.left() + px(60.), bounds.top() + row * 0.5);
    click(cx, at, Modifiers::none(), 1);
    wait_until_app(cx, &view, "Markdown preview", |v, cx| {
        v.quick_look.open
            && v.preview
                .read(cx)
                .shown()
                .is_some_and(|p| matches!(p.body, crate::explorer::PreviewBody::Markdown(_)))
    });
    assert!(shell.opened.lock().is_empty());
    single_click(false, cx);
}

/// Middle click on a folder opens it in a background tab; with Ctrl it opens and switches to it
/// (#591).
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn ctrl_middle_click_opens_a_folder_tab_in_front(cx: &mut TestAppContext) {
    single_click(false, cx);
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![dir("a"), dir("b")]);
    for name in ["a", "b"] {
        fs.insert_many(format!(r"C:\t\{name}"), 1);
    }
    let (ws, cx) = setup_workspace(cx, fs, r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    cx.run_until_parked();
    let (bounds, row) = view.update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = |n: f32| point(bounds.left() + px(60.), bounds.top() + row * (n + 0.5));
    let middle = |cx: &mut VisualTestContext, n: f32, modifiers: Modifiers| {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Middle,
            position: at(n),
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Middle,
            position: at(n),
            modifiers,
            click_count: 1,
        });
        cx.run_until_parked();
    };
    let state =
        |cx: &mut VisualTestContext| ws.update(cx, |ws, cx| (tab_paths(ws, cx).len(), ws.active));

    middle(cx, 0., Modifiers::none());
    assert_eq!(
        state(cx),
        (2, 0),
        "plain middle click stays in the background"
    );

    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    middle(cx, 1., ctrl);
    let (tabs, active) = state(cx);
    assert_eq!(tabs, 3);
    assert_eq!(
        ws.update(cx, |ws, cx| tab_paths(ws, cx)[active].clone()),
        Some(PathBuf::from(r"C:\t\b")),
        "Ctrl+middle click switches to the new tab"
    );
}
