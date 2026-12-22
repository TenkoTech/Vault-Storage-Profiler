//! Arrange the Vault Storage Profiler: choose the details of its records, history and tracked files tables and the order of the Storage tab.
//! Tenko reads the journal, storage figures and cloud usage itself, keeps each total with its explanation and runs every refresh, diff and backup. Changing the layout never reads storage.
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

// Action, short caption and public icon. An empty icon keeps Tenko's glyph.
// Edit the last two values or reorder the layout below. Actions stay local.
const BUTTONS: &[(&str, &str, &str)] = &[
    ("entities", "Records", "file"),
    ("history", "Versions", "history"),
    ("storage", "Disk usage", "folder"),
    ("refresh", "Reload", "refresh"),
];

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "space" => &["storage", "entities", "refresh"],
        "timeline" => &["history", "entities", "refresh"],
        _ => &["entities", "history", "storage", "refresh"],
    }
}

// One profiler. Tenko fills every table, card and chart from its own reads, and its tabs keep their order.
// Each table opens with Tenko's Name column, then the details below, each at most once. A detail is a
// field and a caption of up to 36 characters that starts with a letter or digit. Its column keeps Tenko's
// header and unit. A caption other than Tenko's own name for it (the names in the first layout) is added
// to the header's tooltip.
struct View {
    // The Storage tab, top to bottom: "totals" (the summary cards) and "details" (each figure with its
    // explanation) are required. "charts" and "files" (tracked files by journal footprint) are optional,
    // and a section left out is hidden.
    storage: &'static [&'static str],
    // Entities: "path" (required), "kind", "status", "size", "updated".
    records: &'static [(&'static str, &'static str)],
    // History: "time" (required), "id" (header #), "origin", "operation", "actor", "detail".
    history: &'static [(&'static str, &'static str)],
    // Tracked files, shown when "files" is in the Storage tab: "file" (required), "status", "current",
    // "versions", "logical", "stored", "exclusive", "amplification" (header Logical ×). Tenko sorts these
    // by "stored", so that column is added at the end when it is left out.
    files: &'static [(&'static str, &'static str)],
}

// Tracked records: Tenko's own tables and Storage order.
const TRACKED: View = View {
    storage: &["totals", "charts", "details", "files"],
    records: &[("kind", "Kind"), ("path", "Path"), ("status", "Status"), ("size", "Size"), ("updated", "Updated")],
    history: &[("id", "Number"), ("time", "When"), ("origin", "Origin"), ("operation", "Operation"), ("actor", "Actor"), ("detail", "Detail")],
    files: &[
        ("file", "File"), ("status", "Status"), ("current", "Current"), ("versions", "Versions"), ("logical", "Logical history"),
        ("stored", "Journal stored"), ("exclusive", "Exclusive"), ("amplification", "Logical amplification"),
    ],
};

// Storage review: the totals, then the tracked files that take most space, then each figure with its
// explanation, without the charts. Records and tracked files show their sizes right after the path.
const SPACE: View = View {
    storage: &["totals", "files", "details"],
    records: &[("path", "Path"), ("size", "Size"), ("status", "Status"), ("updated", "Updated")],
    history: &[("time", "When"), ("operation", "Operation"), ("detail", "Detail")],
    files: &[("file", "File"), ("stored", "Journal stored"), ("exclusive", "Exclusive"), ("current", "Current"), ("versions", "Versions")],
};

// History review: records show when they changed right after the path, history leads with the time,
// and the Storage tab puts each figure with its explanation first, then the totals and charts, without
// the tracked files table.
const TIMELINE: View = View {
    storage: &["details", "totals", "charts"],
    records: &[("path", "Path"), ("updated", "Updated"), ("status", "Status"), ("kind", "Kind")],
    history: &[("time", "When"), ("origin", "Origin"), ("operation", "Operation"), ("actor", "Actor"), ("detail", "Detail")],
    files: &[],
};

fn view(layout: &str) -> &'static View {
    match layout {
        "space" => &SPACE,
        "timeline" => &TIMELINE,
        _ => &TRACKED,
    }
}

// The shortcut row above the profiler. Tenko binds each action to the matching
// local command and adds its description to the tooltip.
fn toolbar(settings: &Value) -> Result<Vec<Value>, String> {
    let layout = tools(settings["layout"].as_str().unwrap_or_default());
    let first = settings["first"].as_str().filter(|key| BUTTONS.iter().any(|b| b.0 == *key));
    let style = settings["toolbar"].as_str().unwrap_or_default();
    let count = if style == "compact" { 2 } else { BUTTONS.len() };
    let mut nodes = vec![json!({"id":"tools","kind":"row","parent":null,"props":{"wrap":true}})];
    let others = layout.iter().copied().filter(|key| Some(*key) != first);
    for id in first.into_iter().chain(others).take(count) {
        let &(_, caption, icon) = BUTTONS.iter().find(|b| b.0 == id).ok_or("Unknown shortcut")?;
        let mut button = json!({"action":id, "label":id, "size":"compact"});
        if style != "system" {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":id, "kind":"button", "parent":"tools", "props":button}));
    }
    Ok(nodes)
}

// The names each part of the View accepts, in Tenko's order.
const STORAGE: [&str; 4] = ["totals", "charts", "details", "files"];
const RECORDS: [&str; 5] = ["kind", "path", "status", "size", "updated"];
const HISTORY: [&str; 6] = ["id", "time", "origin", "operation", "actor", "detail"];
const FILES: [&str; 8] = ["file", "status", "current", "versions", "logical", "stored", "exclusive", "amplification"];

// A misspelt, repeated or missing name fails the render, so the profiler never changes without notice.
fn check(part: &str, names: &[&str], allowed: &[&str], required: &[&str]) -> Result<(), String> {
    let known = names.iter().enumerate().all(|(at, name)| allowed.contains(name) && !names[..at].contains(name));
    if known && required.iter().all(|name| names.contains(name)) {
        return Ok(());
    }
    Err(format!("Unknown, repeated or missing name in {part}"))
}

fn fields<'a>(columns: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    columns.iter().map(|column| column.0).collect()
}

// One table: its details after Tenko's Name column, then its row. Tenko fills every cell,
// and the rows take no actions or tools.
fn table(nodes: &mut Vec<Value>, id: &str, columns: &[(&str, &str)]) {
    nodes.push(json!({"id":id, "kind":"column", "parent":"view", "props":{}}));
    let lane = format!("{id}.columns");
    nodes.push(json!({"id":lane, "kind":"row", "parent":id, "props":{}}));
    for &(field, header) in columns {
        nodes.push(json!({"id":format!("{lane}.{field}"), "kind":"text", "parent":lane, "props":{"text":header}}));
    }
    // The row stays the table's last child.
    nodes.push(json!({"id":format!("{id}.row"), "kind":"row", "parent":id, "props":{}}));
}

// Declare the profiler after the shortcuts: the records and history tables, then the Storage
// sections in order. No record, path, size, count or time is sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    let files: &[&str] = if view.storage.contains(&"files") { &["file"] } else { &[] };
    check("storage", view.storage, &STORAGE, &["totals", "details"])?;
    check("records", &fields(view.records), &RECORDS, &["path"])?;
    check("history", &fields(view.history), &HISTORY, &["time"])?;
    check("files", &fields(view.files), &FILES, files)?;
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":{}}));
    table(nodes, "records", view.records);
    table(nodes, "commit-table", view.history);
    for &section in view.storage {
        if section == "files" {
            table(nodes, "files", view.files);
        } else {
            // Tenko draws a summary section whole: the cards, the charts, or each figure with its explanation.
            nodes.push(json!({"id":section, "kind":"row", "parent":"view", "props":{}}));
        }
    }
    Ok(())
}

struct Panel;

impl bindings::exports::nucleus::public_widget::widget::Guest for Panel {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid panel settings")?;
        // Older desktops get the original buttons.
        if input["panelToolbarVersion"].as_u64() != Some(1) {
            return tenko_layout_sdk::render(&props, tools);
        }
        let settings = &input["settings"];
        let mut nodes = toolbar(settings)?;
        if input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1) {
            declare(&mut nodes, view(settings["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(json!({"version":4, "nodes":nodes}).to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Panel with_types_in bindings);
