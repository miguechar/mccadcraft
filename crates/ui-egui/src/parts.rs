//! Parts catalog uses native manager controls and the block preview renderer.
use crate::{CadApp, theme::Tokens};
use egui::vec2;
use serde_json::{Value, json};
#[derive(Clone, Default)]
struct Editor {
    selected: String,
    query: String,
    creating: bool,
    editing: bool,
    preview: Option<std::sync::Arc<cadcraft_doc::Drawing>>,
    name: String,
    block: String,
    values: [String; 4],
    at: [f64; 2],
    error: String,
}
const FIELDS: [&str; 4] = ["Part number", "Vendor", "Link", "Description"];
pub fn route(app: &mut CadApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if !p.is_null() || !matches!(id, "partcatalog" | "createpart") {
        return None;
    }
    if let Err(e) = app.session.doc() {
        return Some(Err(e.to_string()));
    }
    app.ui.dialog = Some("partcatalog".into());
    Some(Ok(Value::Null))
}
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let id = egui::Id::unique(("parts-catalog-editor", app.session.state().map(|s| s.uid).unwrap_or(0)));
    let mut e = ctx.data_mut(|d| d.get_temp::<Editor>(id)).unwrap_or_default();
    let mut placing = false;
    egui::Window::new(crate::tl!("Parts Catalog")).open(open).default_size(vec2(850.0, 540.0)).vscroll(true).show(ctx, |ui| {
        let list_id = id.with("listing");
        let refresh = ui
            .horizontal(|ui| {
                ui.heading(crate::tl!("Parts library"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::tl!("New part")).clicked() {
                        e = Editor { creating: true, ..Default::default() };
                    }
                    ui.button(crate::tl!("Refresh usage")).clicked()
                })
                .inner
            })
            .inner;
        ui.separator();
        if refresh || ctx.data(|d| d.get_temp::<Value>(list_id)).is_none() {
            match app.run("partcatalog", json!({})) {
                Ok(v) => {
                    ctx.data_mut(|d| d.insert_temp(list_id, v));
                }
                Err(err) => e.error = err,
            }
        }
        let listing = ctx.data(|d| d.get_temp::<Value>(list_id)).unwrap_or(Value::Null);
        ui.columns(2, |columns| {
            {
                let ui = &mut columns[0];
                ui.add(egui::TextEdit::singleline(&mut e.query).hint_text(crate::tl!("Search name, number or vendor")).desired_width(f32::INFINITY));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().id_salt("library-list").max_height(320.0).show(ui, |ui| {
                    let mut matches = 0;
                    for item in listing["items"].as_array().into_iter().flatten() {
                        let part = &item["parts"];
                        let name = part["name"].as_str().unwrap_or_default();
                        let number = part["metadata"]["Part number"].as_str().unwrap_or_default();
                        let vendor = part["metadata"]["Vendor"].as_str().unwrap_or_default();
                        if !format!("{name} {number} {vendor}").to_lowercase().contains(&e.query.trim().to_lowercase()) {
                            continue;
                        }
                        matches += 1;
                        let part_id = part["id"].as_str().unwrap_or_default();
                        let total: u64 = item["drawings"].as_array().into_iter().flatten().filter_map(|r| r["count"].as_u64()).sum();
                        let label = format!("{name}   /   {total} {}", crate::tl!("uses"));
                        let clicked = ui.add_sized([ui.available_width(), 32.0], egui::Button::selectable(e.selected == part_id, label)).clicked();
                        let details = [number, vendor].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("   /   ");
                        if !details.is_empty() {
                            ui.weak(details);
                        }
                        ui.separator();
                        if clicked || (!e.creating && e.selected.is_empty()) {
                            e.creating = false;
                            e.editing = false;
                            e.error.clear();
                            e.selected = part_id.into();
                            e.preview = None;
                            if app.session.doc().ok().and_then(|d| d.block(part["block"].as_str().unwrap_or_default())).is_none() {
                                match app
                                    .run("parts.preview", json!({"id":part_id}))
                                    .and_then(|v| serde_json::from_value::<Vec<u8>>(v["bytes"].clone()).map_err(|e| e.to_string()))
                                    .and_then(|b| cadcraft_io::read(&b, "preview.dxf").map_err(|e| e.to_string()))
                                {
                                    Ok(d) => e.preview = Some(std::sync::Arc::new(d)),
                                    Err(err) => e.error = err,
                                }
                            }

                            e.name = part["name"].as_str().unwrap_or_default().into();
                            e.block = part["block"].as_str().unwrap_or_default().into();
                            for (i, k) in FIELDS.iter().enumerate() {
                                e.values[i] = part["metadata"][k].as_str().unwrap_or_default().into();
                            }
                        }
                    }
                    if matches == 0 {
                        ui.label(crate::tl!("No matching parts"));
                    }
                });
            }
            let ui = &mut columns[1];
            if e.selected.is_empty() && !e.creating {
                ui.label(crate::tl!("Choose New part to link a block."));
                return;
            }
            ui.heading(if e.creating { crate::tl!("New part") } else { &e.name });
            if e.selected.is_empty() {
                let blocks = app.session.execute("blockspalette", &json!({"references":false})).unwrap_or(Value::Null);
                craft_ui::ComboBox::from_id_salt("part-block")
                    .selected_text(if e.block.is_empty() { crate::tl!("Select Block") } else { &e.block })
                    .show_ui(ui, |ui| {
                        for b in blocks["blocks"].as_array().into_iter().flatten() {
                            if let Some(n) = b["name"].as_str() {
                                ui.selectable_value(&mut e.block, n.into(), n);
                            }
                        }
                    });
            }
            if let Some(d) = &e.preview {
                crate::blocks_palette::part_preview(ui, d, &e.block);
            } else if let Ok(d) = app.session.doc() {
                crate::blocks_palette::part_preview(ui, d, &e.block);
            }
            if !e.creating && !e.editing {
                if let Some(item) = listing["items"].as_array().into_iter().flatten().find(|i| i["parts"]["id"] == e.selected) {
                    ui.strong(crate::tl!("Drawing quantities"));
                    egui::Grid::new("drawing-usage").striped(true).show(ui, |ui| {
                        let mut total = 0;
                        for row in item["drawings"].as_array().into_iter().flatten() {
                            ui.label(row["name"].as_str().unwrap_or_default());
                            let n = row["count"].as_u64().unwrap_or(0);
                            ui.label(n.to_string());
                            ui.end_row();
                            total += n;
                        }
                        ui.strong(crate::tl!("Total"));
                        ui.strong(total.to_string());
                        ui.end_row();
                    });
                }
                ui.separator();
                if ui.button(crate::tl!("Edit details")).clicked() {
                    e.editing = true;
                }
            }
            if e.creating || e.editing {
                egui::Grid::new("part-fields").show(ui, |ui| {
                    ui.label(crate::tl!("Name"));
                    ui.name_inputs(crate::tl!("Name"), |ui| {
                        ui.add_sized(vec2((ui.available_width()).clamp(80.0, 230.0), 24.0), egui::TextEdit::singleline(&mut e.name))
                    });
                    ui.end_row();
                    for (i, key) in FIELDS.iter().enumerate() {
                        ui.label(crate::i18n::t(key));
                        ui.name_inputs(crate::i18n::t(key), |ui| {
                            ui.add_sized(vec2((ui.available_width()).clamp(80.0, 230.0), 24.0), egui::TextEdit::singleline(&mut e.values[i]))
                        });
                        ui.end_row();
                    }
                });
                let metadata: std::collections::BTreeMap<_, _> = FIELDS.iter().zip(e.values.iter()).filter(|(_, v)| !v.is_empty()).collect();
                if ui.button(if e.selected.is_empty() { crate::tl!("Create Part") } else { crate::tl!("Save Changes") }).clicked() {
                    match app.run(
                        if e.selected.is_empty() { "createpart" } else { "parts.update" },
                        json!({"id":e.selected,"name":e.name,"block":e.block,"metadata":metadata}),
                    ) {
                        Ok(v) => {
                            if e.selected.is_empty() {
                                e.selected = v["parts"]["id"].as_str().unwrap_or_default().into();
                                e.block = v["parts"]["block"].as_str().unwrap_or_default().into();
                            }
                            e.creating = false;
                            e.editing = false;
                            e.error.clear();
                            ctx.data_mut(|d| d.remove::<Value>(list_id));
                        }
                        Err(err) => e.error = err,
                    }
                }
            } else {
                if ui
                    .add_enabled(
                        !e.selected.is_empty(),
                        egui::Button::new(crate::tl!("Place with cursor"))
                            .min_size(vec2(ui.available_width(), 32.0))
                            .fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked()
                {
                    match app.session.start("parts.insert").and_then(|_| app.session.input(cadcraft_engine::Input::Text(e.selected.clone()))) {
                        Ok(_) => {
                            placing = true;
                            e.error.clear();
                            ctx.data_mut(|d| d.remove::<Value>(list_id));
                        }
                        Err(err) => e.error = err.to_string(),
                    }
                }
                ui.collapsing(crate::tl!("Enter coordinates"), |ui| {
                    ui.horizontal(|ui| {
                        for (axis, v) in ["X", "Y"].into_iter().zip(&mut e.at) {
                            ui.label(axis);
                            ui.add(egui::DragValue::new(v));
                        }
                        if ui.add_enabled(!e.selected.is_empty(), egui::Button::new(crate::tl!("Insert Part"))).clicked() {
                            match app.run("parts.insert", json!({"id":e.selected,"at":e.at})) {
                                Ok(_) => {
                                    e.error.clear();
                                    ctx.data_mut(|d| d.remove::<Value>(list_id));
                                }
                                Err(err) => e.error = err,
                            }
                        }
                    });
                });
            }
        });
        ui.separator();
        if let Some(scope) = listing["referenceScope"].as_str() {
            ui.weak(scope);
        }
        if !e.error.is_empty() {
            ui.colored_label(Tokens::get().text, &e.error);
        }
    });
    if placing {
        *open = false;
    }
    ctx.data_mut(|d| d.insert_temp(id, e));
}
