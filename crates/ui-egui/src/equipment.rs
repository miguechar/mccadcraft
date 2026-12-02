//! Equipment dialogs reuse the native manager, block list and Properties styles.
use crate::{CadApp, theme::Tokens};
use cadcraft_doc::equipment::Equipment;
use egui::{RichText, vec2};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
struct Editor {
    id: String,
    name: String,
    block: String,
    source_block: String,
    metadata: Vec<(String, String)>,
    at: [f64; 2],
    convert: bool,
    error: String,
    confirm_delete: bool,
    remote: bool,
}
fn state_id(manager: bool) -> egui::Id {
    egui::Id::unique(("equipment-editor", manager))
}
pub fn route(app: &mut CadApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if !p.is_null() || !matches!(id, "createequipment" | "equipmentmanager") {
        return None;
    }
    if let Err(e) = app.session.doc() {
        return Some(Err(e.to_string()));
    }
    app.ui.dialog = Some(id.into());
    Some(Ok(Value::Null))
}
pub fn ribbon(app: &mut CadApp, ui: &mut egui::Ui) {
    ui.menu_button(crate::tl!("Equipment"), |ui| {
        for (id, label) in [("createequipment", "Create Equipment"), ("equipmentmanager", "Equipment Manager")] {
            if ui.add_enabled(app.session.doc().is_ok(), egui::Button::new(crate::i18n::t(label))).clicked() {
                app.start(id);
                ui.close();
            }
        }
    });
}
fn fields(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        ui.label(crate::tl!("Name"));
        ui.name_inputs(crate::tl!("Equipment name"), |ui| {
            ui.add(egui::TextEdit::singleline(&mut editor.name).hint_text(crate::tl!("Equipment name")))
        });
    });
    ui.separator();
    ui.label(RichText::new(crate::tl!("Metadata")).strong());
    let mut remove = None;
    egui::Grid::new("equipment-metadata").num_columns(3).striped(true).show(ui, |ui| {
        ui.label(crate::tl!("Field"));
        ui.label(crate::tl!("Value"));
        ui.end_row();
        for (i, (key, value)) in editor.metadata.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.name_inputs(format!("{} {}", crate::tl!("Field name"), i + 1), |ui| {
                    ui.add(egui::TextEdit::singleline(key).hint_text(crate::tl!("Field name")).desired_width(150.0))
                });
                ui.name_inputs(format!("{} {}", crate::tl!("Value"), i + 1), |ui| {
                    ui.add(egui::TextEdit::singleline(value).hint_text(crate::tl!("Value")).desired_width(220.0))
                });
                if ui.button(crate::tl!("Remove")).clicked() {
                    remove = Some(i);
                }
            });
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        editor.metadata.remove(i);
    }
    if ui.add_enabled(editor.metadata.len() < 32, egui::Button::new(crate::tl!("Add Metadata"))).clicked() {
        editor.metadata.push((String::new(), String::new()));
    }
}
fn params(editor: &Editor) -> Result<Value, String> {
    let mut metadata = BTreeMap::new();
    for (k, v) in &editor.metadata {
        let k = k.trim();
        if k.is_empty() {
            return Err(crate::tl!("Metadata field names cannot be empty").into());
        }
        if metadata.insert(k.to_string(), v.clone()).is_some() {
            return Err(crate::tl!("Metadata field names must be unique").into());
        }
    }
    Ok(json!({"id":editor.id,"name":editor.name,"block":editor.block,"metadata":metadata,"at":editor.at}))
}
fn load(editor: &mut Editor, e: &Equipment) {
    editor.remote = false;
    editor.id = e.id.clone();
    editor.name = e.name.clone();
    editor.block = e.block.clone();
    editor.source_block = e.source_block.clone();
    editor.metadata = e.metadata.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    editor.error.clear();
    editor.confirm_delete = false;
}
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, manager: bool, open: &mut bool) {
    let mut editor = ctx.data_mut(|d| d.get_temp::<Editor>(state_id(manager))).unwrap_or_default();
    let title = if manager { "Equipment Manager" } else { "Create Equipment" };
    let mut close = false;
    egui::Window::new(crate::i18n::t(title)).id(egui::Id::unique(title)).open(open).default_size(vec2(640.0, 460.0)).show(ctx, |ui| {
        egui::ScrollArea::vertical().max_height(650.0).show(ui, |ui| {
            if manager {
                let items = local_catalog(app, ui);
                ui.label(crate::tl!("Equipment in the current drawing"));
                if let Some(items) = items["items"].as_array() {
                    if items.is_empty() {
                        ui.label(crate::tl!("No equipment. Use Create Equipment to add a block."));
                    }
                    egui::Grid::new("equipment-list").striped(true).show(ui, |ui| {
                        ui.label(crate::tl!("Name"));
                        ui.label(crate::tl!("Block"));
                        ui.label(crate::tl!("Referenced Drawings"));
                        ui.end_row();
                        for item in items {
                            let Ok(e) = serde_json::from_value::<Equipment>(item["equipment"].clone()) else {
                                continue;
                            };
                            if ui.selectable_label(editor.id == e.id, &e.name).clicked() {
                                load(&mut editor, &e);
                            }
                            ui.label(if e.source_block.is_empty(){&e.block}else{&e.source_block});
                            let refs = item["drawings"]
                                .as_array()
                                .map(|a| {
                                    a.iter().map(|r| format!("{} ({})", r["name"].as_str().unwrap_or(""), r["count"])).collect::<Vec<_>>().join(", ")
                                })
                                .unwrap_or_default();
                            ui.label(refs);
                            ui.end_row();
                        }
                    });
                }
                ui.label(
                    RichText::new(crate::tl!("Local references cover open drawings. The shared catalog lists synchronized drawing references."))
                        .small()
                        .color(Tokens::get().text_dim),
                );
                cloud_ui(app, ui, &mut editor);
                if !editor.id.is_empty() {
                    ui.separator();
                    fields(ui, &mut editor);
                    if !editor.remote {
                        position(ui, &mut editor);
                    }
                    ui.horizontal(|ui| {
                        if ui.button(crate::tl!("Save Changes")).clicked() {
                            match params(&editor).and_then(|p| {
                                if editor.remote {
                                    start_cloud(
                                        ui,
                                        "update",
                                        json!({"equipment":{"id":editor.id,"name":editor.name,"block":editor.block,"source_block":editor.source_block,"metadata":p["metadata"]}}),
                                    );
                                    Ok(Value::Null)
                                } else {
                                    app.run("equipment.update", p)
                                }
                            }) {
                                Ok(_) => editor.error.clear(),
                                Err(e) => editor.error = e,
                            }
                        }
                        if ui.add_enabled(!editor.remote, egui::Button::new(crate::tl!("Insert Equipment"))).clicked() {
                            match app.run("equipment.insert", json!({"id":editor.id,"at":editor.at})) {
                                Ok(_) => editor.error.clear(),
                                Err(e) => editor.error = e,
                            }
                        }
                        if ui.button(crate::tl!("Delete Equipment")).clicked() {
                            editor.confirm_delete = true;
                        }
                    });
                    if editor.confirm_delete {
                        ui.label(if editor.remote {
                            crate::tl!("Delete shared equipment? Placed blocks remain; other drawings remove the Equipment identity when they next refresh this catalog.")
                        } else {
                            crate::tl!("Delete equipment identity? Placed blocks remain as ordinary blocks in this drawing.")
                        });
                        ui.horizontal(|ui| {
                            if ui.button(crate::tl!("Confirm Delete")).clicked() {
                                match if editor.remote {
                                    start_cloud(ui, "delete", json!({"id":editor.id}));
                                    Ok(Value::Null)
                                } else {
                                    app.run("equipment.delete", json!({"id":editor.id}))
                                } {
                                    Ok(_) => editor = Editor::default(),
                                    Err(e) => editor.error = e,
                                }
                            }
                            if ui.button(crate::tl!("Cancel")).clicked() {
                                editor.confirm_delete = false;
                            }
                        });
                    }
                }
            } else {
                let blocks = app.session.execute("blockspalette", &json!({"references":false})).unwrap_or(json!({"blocks":[]}));
                ui.label(crate::tl!("Select a block from the current drawing's Blocks palette"));
                craft_ui::ComboBox::from_id_salt("equipment-block")
                    .selected_text(if editor.block.is_empty() { crate::tl!("Select Block") } else { &editor.block })
                    .show_ui(ui, |ui| {
                        for b in blocks["blocks"].as_array().into_iter().flatten() {
                            if let Some(name) = b["name"].as_str() {
                                ui.selectable_value(&mut editor.block, name.into(), name);
                            }
                        }
                    });
                if ui.button(crate::tl!("Open Blocks Palette")).clicked() {
                    app.start("ui.dialog.blocks");
                }
                fields(ui, &mut editor);
                ui.checkbox(&mut editor.convert, crate::tl!("Convert the selected block reference"));
                if !editor.convert {
                    position(ui, &mut editor);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(crate::tl!("Create Equipment")).clicked() {
                        let result = params(&editor).and_then(|mut p| {
                            if editor.convert {
                                let sel = app.session.selection();
                                if sel.len() != 1 {
                                    return Err(crate::tl!("Select exactly one block reference to convert").into());
                                }
                                p["handle"] = json!(sel[0].hex());
                            }
                            app.run("createequipment", p)
                        });
                        match result {
                            Ok(_) => {
                                editor = Editor::default();
                                close = true;
                            }
                            Err(e) => editor.error = e,
                        }
                    }
                    if ui.button(crate::tl!("Cancel")).clicked() {
                        close = true;
                    }
                });
            }
            if !editor.error.is_empty() {
                ui.colored_label(Tokens::get().text, &editor.error);
            }
        });
    });
    if close {
        *open = false;
    }
    ctx.data_mut(|d| d.insert_temp(state_id(manager), editor));
}
fn position(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        ui.label(crate::tl!("Insertion point"));
        ui.add(egui::DragValue::new(&mut editor.at[0]).prefix("X: "));
        ui.add(egui::DragValue::new(&mut editor.at[1]).prefix("Y: "));
    });
}
#[derive(Clone, Default)]
struct Cloud {
    applied_drawings: std::collections::BTreeSet<u64>,
    pending: bool,
    result: Option<Result<Value, String>>,
    items: Value,
}
type CloudState = std::sync::Arc<std::sync::Mutex<Cloud>>;
fn cloud_state(ui: &egui::Ui) -> CloudState {
    let id = egui::Id::unique("equipment-cloud");
    #[cfg(not(target_arch = "wasm32"))]
    let revision = cadcraft_engine::project_auth::status()["revision"].as_u64().unwrap_or(0);
    #[cfg(target_arch = "wasm32")]
    let revision = 0u64;
    if let Some((old, state)) = ui.data(|d| d.get_temp::<(u64, CloudState)>(id))
        && old == revision
    {
        return state;
    }
    let state = CloudState::default();
    ui.data_mut(|d| d.insert_temp(id, (revision, state.clone())));
    state
}
#[cfg(not(target_arch = "wasm32"))]
fn start_cloud(ui: &egui::Ui, operation: &str, args: Value) {
    let state = cloud_state(ui);
    {
        let mut state = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.pending {
            return;
        }
        state.pending = true;
        state.result = None;
    }
    let operation = operation.to_string();
    let ctx = ui.ctx().clone();
    std::thread::spawn(move || {
        let result = cadcraft_engine::equipment_cloud::call(&operation, args);
        let listing = if result.is_ok() {
            if operation == "list" { result.clone() } else { cadcraft_engine::equipment_cloud::call("list", json!({})) }
        } else {
            Err(String::new())
        };
        let mut state = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Ok(value) = listing {
            state.items = value;
            state.applied_drawings.clear();
        }
        state.result = Some(result);
        state.pending = false;
        ctx.request_repaint();
    });
}
#[cfg(target_arch = "wasm32")]
fn start_cloud(ui: &egui::Ui, _: &str, _: Value) {
    cloud_state(ui).lock().unwrap_or_else(std::sync::PoisonError::into_inner).result =
        Some(Err("Postgres backend equipment synchronization is available in the desktop app".into()));
}
fn cloud_ui(app: &mut CadApp, ui: &mut egui::Ui, editor: &mut Editor) {
    let state = cloud_state(ui);
    let snapshot = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let drawing = app.session.state().map(|d| d.uid).unwrap_or(0);
    if snapshot.items["deletedIds"].is_array() && !snapshot.applied_drawings.contains(&drawing) {
        state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).applied_drawings.insert(drawing);
        let local = local_catalog(app, ui);
        for id in snapshot.items["deletedIds"].as_array().into_iter().flatten() {
            if local["items"].as_array().into_iter().flatten().any(|item| item["equipment"]["id"] == *id) {
                if let Err(e) = app.run("equipment.delete", json!({"id":id})) {
                    editor.error = e;
                }
                if editor.id == id.as_str().unwrap_or("") {
                    *editor = Editor::default();
                }
            }
        }
    }
    ui.separator();
    ui.label(RichText::new(crate::tl!("Shared Equipment")).strong());
    ui.add_enabled_ui(!snapshot.pending, |ui| {
        ui.horizontal(|ui| {
            if ui.button(crate::tl!("Refresh Shared Catalog")).clicked() {
                start_cloud(ui, "list", json!({}));
            }
            if ui.button(crate::tl!("Synchronize Current Drawing")).clicked() {
                match app.run("equipment.drawing", json!({})).and_then(|_| app.run("equipment.export", json!({}))) {
                    Ok(value) => start_cloud(ui, "sync", json!({"snapshot":value})),
                    Err(e) => editor.error = e,
                }
            }
        });
    });
    if snapshot.pending {
        ui.label(crate::tl!("Connecting to the shared catalog..."));
    }
    if let Some(result) = snapshot.result {
        match result {
            Ok(_) => {
                ui.label(crate::tl!("Postgres backend operation completed. Refresh the shared catalog after changes."));
            }
            Err(e) => {
                ui.label(e);
            }
        }
    } else {
        ui.label(crate::tl!("Sign in to connect to your shared equipment catalog."));
    }
    ui.label(
        RichText::new(crate::tl!(
            "Save the drawing to retain its cloud drawing ID. References describe the last synchronized state, including unsaved edits."
        ))
        .small(),
    );
    if editor.remote && !editor.id.is_empty() && ui.button(crate::tl!("Apply Shared Metadata to This Drawing")).clicked() {
        match params(editor).and_then(|p| app.run("equipment.update", p)) {
            Ok(_) => editor.error.clear(),
            Err(e) => editor.error = e,
        }
    }
    if snapshot.items["truncated"] == true {
        ui.label(crate::tl!("The shared catalog is truncated; additional records are not shown."));
    }
    egui::Grid::new("equipment-cloud-list").striped(true).show(ui, |ui| {
        for item in snapshot.items["items"].as_array().into_iter().flatten() {
            let Ok(e) = serde_json::from_value::<Equipment>(item["equipment"].clone()) else {
                continue;
            };
            if ui.selectable_label(editor.remote && editor.id == e.id, &e.name).clicked() {
                load(editor, &e);
                editor.remote = true;
            }
            ui.label(if e.source_block.is_empty() { &e.block } else { &e.source_block });
            ui.label(
                item["drawings"]
                    .as_array()
                    .map(|a| a.iter().map(|d| format!("{} ({})", d["name"].as_str().unwrap_or(""), d["count"])).collect::<Vec<_>>().join(", "))
                    .unwrap_or_default(),
            );
            ui.end_row();
        }
    });
}

fn local_catalog(app: &mut CadApp, ui: &egui::Ui) -> Value {
    let key = (
        app.session.state().map(|d| d.uid).unwrap_or(0),
        app.session.docs.iter().map(|d| (d.uid, d.revision, d.title.clone(), d.path.is_some())).collect::<Vec<_>>(),
    );
    let id = egui::Id::unique("equipment-local-catalog");
    let cached = ui.data(|d| d.get_temp::<((u64, Vec<(u64, u64, String, bool)>), Value)>(id));
    if let Some((old, value)) = cached
        && old == key
    {
        return value;
    }
    let value = app.session.execute("equipmentmanager", &json!({})).unwrap_or(json!({"items":[]}));
    ui.data_mut(|d| d.insert_temp(id, (key, value.clone())));
    value
}
