//! MCCAD project selection, browser sign-in, and MCNavigator.
use crate::{CadApp, theme::Tokens};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
#[derive(Clone, Default)]
struct View {
    name: String,
    drawing: String,
    title: String,
    edit_name: String,
    revision: String,
    metadata: Vec<(String, String)>,
    folder: String,
    new_folder: String,
    form: Option<CreateForm>,
    selection: String,
    confirm_delete: Option<String>,
    import_file: Arc<Mutex<Option<(String, String)>>>,
    preview: Option<egui::TextureHandle>,
    project: String,
    message: String,
    filter: String,
    show_password: bool,
    email: String,
    password: String,
    account_name: String,
    signup: bool,
    rows: Value,
    load_attempt: String,
    auth_revision: u64,
    work: Option<Work>,
}
#[derive(Clone, Copy, PartialEq)]
enum CreateForm {
    Metadata,
    Drawing,
    Folder,
}
#[derive(Clone)]
struct Work {
    result: Arc<Mutex<Option<Result<Value, String>>>>,
    kind: String,
    project: String,
    generation: u64,
}
fn id() -> egui::Id {
    egui::Id::unique("mccad-project-view")
}
fn worker(view: &mut View, ctx: &egui::Context, kind: &str, project: String, job: impl FnOnce() -> Result<Value, String> + Send + 'static) {
    if view.work.is_some() {
        return;
    }
    let slot = Arc::new(Mutex::new(None));
    let out = slot.clone();
    let ctx = ctx.clone();
    view.work = Some(Work {
        result: slot,
        kind: kind.into(),
        project,
        generation: cadcraft_engine::project_auth::status()["revision"].as_u64().unwrap_or(0),
    });
    std::thread::spawn(move || {
        *out.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(job());
        ctx.request_repaint();
    });
}
fn selected(app: &mut CadApp, value: Value) -> Result<Value, String> {
    if let Some(root) = value["root"].as_str() {
        app.ui.recent_projects.retain(|p| p != root);
        app.ui.recent_projects.insert(0, root.into());
        app.ui.recent_projects.truncate(12);
    }
    app.start("mcnavigator");
    Ok(value)
}
pub fn route(app: &mut CadApp, command: &str, p: &Value) -> Option<Result<Value, String>> {
    if !p.is_null() {
        return None;
    }
    if matches!(command, "mccad.project.choose" | "mccad.project.create") && cadcraft_engine::project_auth::status()["signedIn"] != true {
        return Some(Err(crate::tl!("Log in before creating or choosing a project").into()));
    }
    if command == "mccad.project.choose" {
        return Some(
            app.pick_then_open(crate::Pick::Folder(String::new()), |app, root| {
                let value = app.run("mccad.project.choose", json!({"root":root}))?;
                selected(app, value)
            })
            .unwrap_or_else(|| Err(crate::tl!("Folder selection is not available on this platform").into())),
        );
    }
    if !matches!(command, "mccad.project" | "mccad.project.create" | "mccad.auth" | "mcnavigator") {
        return None;
    }
    app.ui.dialog = Some(command.into());
    Some(Ok(Value::Null))
}
pub fn ribbon(app: &mut CadApp, ui: &mut egui::Ui) {
    ui.menu_button(crate::tl!("MCCAD"), |ui| {
        let signed = cadcraft_engine::project_auth::status()["signedIn"] == true;
        for (command, label) in [("mccad.project.choose", "Choose Existing Project"), ("mccad.project.create", "Create Project")] {
            if ui.add_enabled(signed, egui::Button::new(crate::i18n::t(label))).clicked() {
                app.start(command);
                ui.close();
            }
        }
        if let Some(p) = &app.session.project {
            ui.label(&p.name);
        }
        if ui.button(if signed { crate::tl!("Account") } else { crate::tl!("Login") }).clicked() {
            app.start("mccad.auth");
            ui.close();
        }
        if ui.add_enabled(signed && app.session.project.is_some(), egui::Button::new(crate::tl!("MCNavigator"))).clicked() {
            app.start("mcnavigator");
            ui.close();
        }
    });
}
fn project_id(app: &CadApp) -> String {
    app.session.project.as_ref().map(|p| p.id.clone()).unwrap_or_default()
}
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, kind: &str, open: &mut bool) {
    let mut view = ctx.data_mut(|d| d.get_temp::<View>(id())).unwrap_or_default();
    let current = project_id(app);
    let auth_revision = cadcraft_engine::project_auth::status()["revision"].as_u64().unwrap_or(0);
    if view.auth_revision != auth_revision || view.project != current {
        view.project = current.clone();
        view.form = None;
        view.confirm_delete = None;
        view.import_file = Default::default();
        view.folder.clear();
        view.selection.clear();
        view.preview = None;
        view.title.clear();
        view.revision.clear();
        view.metadata.clear();
        view.new_folder.clear();
        view.drawing.clear();
        view.rows = Value::Null;
        view.load_attempt.clear();
        view.auth_revision = auth_revision;
    }
    if let Some(work) = view.work.clone() {
        let result = work.result.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some(result) = result {
            view.work = None;
            if work.project == current
                && (matches!(work.kind.as_str(), "begin" | "connect")
                    || work.generation == cadcraft_engine::project_auth::status()["revision"].as_u64().unwrap_or(0))
            {
                match result {
                    Err(e) => {
                        view.message = e;
                    }
                    Ok(v) => match work.kind.as_str() {
                        "begin" | "connect" => {
                            view.message = crate::tl!("Signed in. Choose an existing project or create a project from MCCAD.").into();
                            if let Some(p) = app.session.project.clone() {
                                worker(&mut view, ctx, "register", p.id.clone(), move || registered("mccad.project.register", Some(p), json!({})));
                            }
                        }
                        "preview" => {
                            view.preview = ctx.data_mut(|d| d.remove_temp::<Option<egui::TextureHandle>>(id().with("preview")).flatten());
                            view.message.clear();
                        }
                        "folder" => {
                            view.folder = v["name"].as_str().unwrap_or_default().into();
                            view.form = None;
                            view.new_folder.clear();
                            view.selection.clear();
                            view.preview = None;
                            view.load_attempt.clear();
                            view.message.clear();
                        }
                        "open" => {
                            if let Some(path) = v["path"].as_str() {
                                app.open_path(std::path::Path::new(path));
                                *open = false;
                                view.message.clear();
                            }
                        }
                        "list" => {
                            view.rows = v;
                            view.message.clear();
                        }
                        "delete" => {
                            view.selection.clear();
                            view.preview = None;
                            view.rows = Value::Null;
                            view.load_attempt.clear();
                            view.message = crate::tl!("Drawing deleted").into();
                        }
                        "import" | "registerDrawing" | "create" => {
                            if let Some(name) = v["name"].as_str() {
                                view.selection = name.to_owned();
                                view.preview = None;
                            }

                            view.rows = Value::Null;
                            view.load_attempt.clear();
                            view.message = crate::tl!("Drawing saved in the project catalog.").into();
                            if work.kind == "create" {
                                view.form = None;
                                view.drawing.clear();
                                view.title.clear();
                                view.revision.clear();
                                view.metadata.clear();
                            }
                        }
                        "register" => {
                            view.load_attempt.clear();
                            view.rows = Value::Null;
                            view.message.clear();
                            app.start("mcnavigator");
                        }
                        _ => view.message = crate::tl!("Project operation completed").into(),
                    },
                }
            }
        }
    }
    if view.work.is_none()
        && let Some(p) = app.session.project.clone()
    {
        let import = view.import_file.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some((source, folder)) = import {
            worker(&mut view, ctx, "import", p.id.clone(), move || {
                registered("mccad.drawing.import", Some(p), json!({"source":source,"folder":folder}))
            });
        }
    }
    let title = match kind {
        "mccad.project" => "Projects",
        "mccad.project.create" => "Create Project",
        "mccad.auth" => "MCCAD Sign In",
        _ => "MCNavigator",
    };
    let mut cancel = false;
    let mut requests = CatalogRequests::default();
    let width = if kind == "mcnavigator" {
        1180.0
    } else if kind == "mccad.auth" {
        440.0
    } else {
        640.0
    };
    egui::Window::new(crate::i18n::t(title))
        .id(egui::Id::unique(title))
        .open(open)
        .default_size(egui::vec2(width, if kind == "mcnavigator" { 640.0 } else { 440.0 }))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
            ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
            let window_height = ui.available_height();
            egui::ScrollArea::vertical().show(ui, |ui| {
                if kind != "mccad.auth"
                    && let Some(project_name) = app.session.project.as_ref().map(|p| p.name.clone())
                {
                    ui.horizontal(|ui| {
                        ui.heading(project_name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::tl!("Account")).clicked() {
                                app.start("mccad.auth");
                            }
                        });
                    });
                    ui.separator();
                }
                let signed = cadcraft_engine::project_auth::status()["signedIn"] == true;
                if !signed && matches!(kind, "mccad.project" | "mccad.project.create") {
                    ui.label(crate::tl!("Log in before creating or choosing a project"));
                    if ui.button(crate::tl!("Login")).clicked() {
                        app.start("mccad.auth");
                    }
                }
                if kind == "mccad.project" {
                    if ui.add_enabled(signed, egui::Button::new(crate::tl!("Choose Existing Project"))).clicked() {
                        app.start("mccad.project.choose");
                    }
                    if ui.add_enabled(signed, egui::Button::new(crate::tl!("Create Project"))).clicked() {
                        app.start("mccad.project.create");
                    }
                    ui.label(crate::tl!(
                        "Choose Existing Project opens a project folder. Create Project makes a new project in a location you choose."
                    ));
                } else if kind == "mccad.project.create" {
                    ui.label(crate::tl!("Name your project, then choose where to create it."));
                    let name_label = ui.label(crate::tl!("Project name"));
                    ui.add(egui::TextEdit::singleline(&mut view.name)).labelled_by(name_label.id);
                    ui.label(crate::tl!("A new folder with this name will be created inside the location you choose."));
                    if ui
                        .add_enabled(signed && !view.name.trim().is_empty(), egui::Button::new(crate::tl!("Choose Location and Create Project")))
                        .clicked()
                    {
                        let name = view.name.clone();
                        let result = app.pick_then_open(crate::Pick::Folder(String::new()), move |app, parent| {
                            let value = app.run("mccad.project.create", json!({"parent":parent,"name":name}))?;
                            selected(app, value)
                        });
                        if let Some(Err(e)) = result {
                            view.message = e;
                        } else if result.is_none() {
                            view.message = crate::tl!("Folder selection is not available on this platform").into();
                        }
                    }
                    if ui.button(crate::tl!("Cancel")).clicked() {
                        cancel = true;
                    }
                } else if kind == "mccad.auth" {
                    egui::Frame::new().fill(Tokens::get().panel).inner_margin(24.0).corner_radius(12.0).show(ui, |ui| {
                        ui.set_width((ui.available_width()).max(240.0));
                        let status = cadcraft_engine::project_auth::status();
                        if status["signedIn"] == true {
                            ui.heading(crate::tl!("Your account"));
                            ui.label(crate::tl!("Signed in"));
                            if let Some(name) = status["user"]["name"].as_str() {
                                ui.label(name);
                            }
                            if ui.button(crate::tl!("Sign Out")).clicked() {
                                let result = app.run("mccad.auth.signout", json!({}));
                                view.rows = Value::Null;
                                view.message = result.err().unwrap_or_default();
                            }
                            if ui
                                .add_enabled(
                                    view.work.is_none() && app.session.project.is_some(),
                                    egui::Button::new(crate::tl!("Open Selected Project")),
                                )
                                .clicked()
                                && let Some(p) = app.session.project.clone()
                            {
                                worker(&mut view, ctx, "register", p.id.clone(), move || registered("mccad.project.register", Some(p), json!({})));
                            }
                            if ui.add_enabled(app.session.project.is_some(), egui::Button::new(crate::tl!("MCNavigator"))).clicked() {
                                app.start("mcnavigator");
                            }
                        } else {
                            ui.heading(if view.signup { crate::tl!("Create your account") } else { crate::tl!("Welcome back") });
                            ui.label(crate::tl!("Sign in with your email address and password."));
                            ui.add_space(8.0);
                            let email_label = ui.label(crate::tl!("Email"));
                            ui.add(egui::TextEdit::singleline(&mut view.email).desired_width(f32::INFINITY)).labelled_by(email_label.id);
                            let password_label = ui.label(crate::tl!("Password"));
                            ui.add(egui::TextEdit::singleline(&mut view.password).password(!view.show_password).desired_width(f32::INFINITY))
                                .labelled_by(password_label.id);
                            ui.checkbox(&mut view.show_password, crate::tl!("Show password"));
                            ui.separator();
                            ui.checkbox(&mut view.signup, crate::tl!("Create a new account"));
                            if view.signup {
                                let name_label = ui.label(crate::tl!("Your name"));
                                ui.add(egui::TextEdit::singleline(&mut view.account_name)).labelled_by(name_label.id);
                            }
                            if ui
                                .add_enabled(
                                    view.work.is_none()
                                        && !view.email.trim().is_empty()
                                        && !view.password.is_empty()
                                        && (!view.signup || !view.account_name.trim().is_empty()),
                                    egui::Button::new(if view.signup { crate::tl!("Create Account") } else { crate::tl!("Sign In") })
                                        .min_size(egui::vec2(ui.available_width(), 40.0)),
                                )
                                .clicked()
                            {
                                let email = view.email.trim().to_string();
                                let password = std::mem::take(&mut view.password);
                                let name = view.signup.then(|| view.account_name.clone());
                                worker(&mut view, ctx, "begin", current.clone(), move || {
                                    cadcraft_engine::project_auth::authenticate(email, password, name)
                                });
                            }
                        }
                    });
                } else {
                    let signed = cadcraft_engine::project_auth::status()["signedIn"] == true;
                    if !signed {
                        ui.label(crate::tl!("Sign in to view project drawings"));
                        if ui.button(crate::tl!("Sign In")).clicked() {
                            app.start("mccad.auth");
                        }
                        view.rows = Value::Null;
                        view.load_attempt.clear();
                    }
                    if signed && !current.is_empty() && view.load_attempt != current && view.work.is_none() {
                        view.load_attempt = current.clone();
                        if let Some(p) = app.session.project.clone() {
                            worker(&mut view, ctx, "list", p.id.clone(), move || project_drawings(p));
                        }
                    }
                    ui.add_enabled_ui(signed && app.session.project.is_some() && view.work.is_none(), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(crate::tl!("Create New Drawing")).clicked() {
                                view.title.clear();
                                view.revision.clear();
                                view.metadata.clear();
                                view.form = Some(CreateForm::Drawing);
                            }
                            if ui.button(crate::tl!("Create Folder")).clicked() {
                                view.form = Some(CreateForm::Folder);
                            }
                            if ui.button(crate::tl!("Import Drawing")).clicked() {
                                let slot = view.import_file.clone();
                                let folder = view.folder.clone();
                                let result = app.pick_then_open(crate::Pick::Open, move |_, source| {
                                    *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((source, folder));
                                    Ok(Value::Null)
                                });
                                match result {
                                    Some(Err(e)) => view.message = e,
                                    None => view.message = crate::tl!("Drawing file selection is unavailable").into(),
                                    _ => {}
                                }
                            }
                            if ui.button(crate::tl!("Refresh Drawings")).clicked()
                                && let Some(p) = app.session.project.clone()
                            {
                                worker(&mut view, ctx, "list", p.id.clone(), move || project_drawings(p));
                            }
                        });
                        let prefix = if view.folder.is_empty() { String::new() } else { format!("{}/", view.folder) };
                        if view.form.is_some() {
                            ui.separator();
                        }
                        match view.form {
                            Some(CreateForm::Folder) => {
                                ui.label(format!("{}: /{}", crate::tl!("Parent Folder"), view.folder));
                                let folder_label = ui.label(crate::tl!("New folder name"));
                                ui.text_edit_singleline(&mut view.new_folder).labelled_by(folder_label.id);
                                if ui.add_enabled(!view.new_folder.trim().is_empty(), egui::Button::new(crate::tl!("Create"))).clicked()
                                    && let Some(p) = app.session.project.clone()
                                {
                                    let name = format!("{prefix}{}", view.new_folder.trim());
                                    worker(&mut view, ctx, "folder", p.id.clone(), move || {
                                        registered("mccad.folder.create", Some(p), json!({"name":name}))
                                    });
                                }
                            }
                            Some(CreateForm::Drawing | CreateForm::Metadata) => {
                                let editing = view.form == Some(CreateForm::Metadata);
                                if editing {
                                    ui.strong(&view.edit_name);
                                }
                                let title_label = ui.label(crate::tl!("Drawing title"));
                                ui.text_edit_singleline(&mut view.title).labelled_by(title_label.id);
                                craft_ui::ComboBox::from_label(crate::tl!("Revision"))
                                    .selected_text(if view.revision.is_empty() { crate::tl!("Unspecified") } else { &view.revision })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut view.revision, String::new(), crate::tl!("Unspecified"));
                                        for revision in ('0'..='9').chain('A'..='Z') {
                                            ui.selectable_value(&mut view.revision, revision.to_string(), revision.to_string());
                                        }
                                    });
                                if ui.add_enabled(view.metadata.len() < 32, egui::Button::new(crate::tl!("Add metadata field"))).clicked() {
                                    view.metadata.push(Default::default());
                                }
                                let mut remove = None;
                                for (index, (key, value)) in view.metadata.iter_mut().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        let label = ui.label(crate::tl!("Field name"));
                                        ui.text_edit_singleline(key).labelled_by(label.id);
                                        let label = ui.label(crate::tl!("Value"));
                                        ui.text_edit_singleline(value).labelled_by(label.id);
                                        if ui.button(crate::tl!("Remove")).clicked() {
                                            remove = Some(index);
                                        }
                                    });
                                }
                                if let Some(index) = remove {
                                    view.metadata.remove(index);
                                }
                                if !editing {
                                    ui.name_inputs(crate::tl!("New drawing filename"), |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut view.drawing).hint_text(crate::tl!("New drawing filename (DWG or DXF)")),
                                        );
                                    });
                                }
                                if ui
                                    .add_enabled(
                                        editing || !view.drawing.trim().is_empty(),
                                        egui::Button::new(if editing { crate::tl!("Save") } else { crate::tl!("Create") }),
                                    )
                                    .clicked()
                                    && let Some(p) = app.session.project.clone()
                                {
                                    let name = if editing { view.edit_name.clone() } else { format!("{prefix}{}", view.drawing.trim()) };
                                    let title = view.title.trim().to_owned();
                                    let revision = view.revision.clone();
                                    let metadata: serde_json::Map<String, Value> =
                                        view.metadata.iter().map(|(k, v)| (k.trim().to_owned(), json!(v))).collect();
                                    if metadata.len() != view.metadata.len() || metadata.contains_key("") {
                                        view.message = crate::tl!("Enter a unique name for each metadata field").into();
                                        return;
                                    }

                                    worker(&mut view, ctx, "create", p.id.clone(), move || {
                                        registered(
                                            if editing { "mccad.drawing.metadata" } else { "mccad.drawing.create" },
                                            Some(p),
                                            json!({"name":name,"title":title,"revision":revision,"metadata":metadata}),
                                        )
                                    });
                                }
                            }
                            None => {}
                        }
                        if view.form.is_some() && ui.button(crate::tl!("Cancel")).clicked() {
                            view.form = None;
                        }
                        if view.rows["projectId"] == current {
                            requests = catalog(ui, &mut view, window_height);
                        }
                        if view.rows["truncated"] == true {
                            ui.label(crate::tl!("Additional project drawings are not shown"));
                        }
                        ui.separator();
                    });
                }
                if view.work.is_some() {
                    ui.label(crate::tl!("Working..."));
                }
                if !view.message.is_empty() {
                    ui.label(egui::RichText::new(&view.message).color(Tokens::get().text));
                }
            });
        });
    if let Some(name) = requests.preview
        && let Some(p) = app.session.project.clone()
    {
        let preview_ctx = ctx.clone();
        let paper = Tokens::get().paper;
        let raster =
            cadcraft_render::raster::RasterOptions { background: cadcraft_color::Rgb(paper.r(), paper.g(), paper.b()), ..Default::default() };
        worker(&mut view, ctx, "preview", p.id.clone(), move || {
            let mut session = cadcraft_engine::Session::empty();
            session.project = Some(p);
            session.execute("mccad.drawing.open", &json!({"name":name})).map_err(|e| e.to_string())?;
            let drawing = session.doc().map_err(|e| e.to_string())?;
            let list = cadcraft_render::build(drawing, &session.layout_space(), &Default::default());
            let viewport = cadcraft_render::raster::View::fit(&list.bounds, 1280, 960, 0.06);
            let pix = cadcraft_render::raster::render(&list, &viewport, &raster).ok_or("Unable to render drawing preview")?;
            let image = egui::ColorImage::from_rgba_premultiplied([1280, 960], pix.data());
            let texture = preview_ctx.load_texture("Drawing preview", image, Default::default());
            preview_ctx.data_mut(|d| d.insert_temp(id().with("preview"), Some(texture)));
            Ok(Value::Null)
        });
    }
    if let Some((name, catalog_only)) = requests.delete
        && let Some(p) = app.session.project.clone()
    {
        worker(&mut view, ctx, "delete", p.id.clone(), move || {
            registered("mccad.drawing.delete", Some(p), json!({"name":name,"confirm":true,"catalogOnly":catalog_only}))
        });
    }
    if let Some(name) = requests.open
        && let Some(p) = app.session.project.clone()
    {
        worker(&mut view, ctx, "open", p.id.clone(), move || registered("mccad.drawing.authorize", Some(p), json!({"name":name})));
    }
    if let Some(name) = requests.register
        && let Some(p) = app.session.project.clone()
    {
        worker(&mut view, ctx, "registerDrawing", p.id.clone(), move || registered("mccad.drawing.register", Some(p), json!({"name":name})));
    }
    if !*open {
        view.confirm_delete = None;
        view.password.clear();
        view.show_password = false;
    }
    if cancel {
        *open = false;
    }
    ctx.data_mut(|d| d.insert_temp(id(), view));
}

#[derive(Default)]
struct CatalogRequests {
    open: Option<String>,
    preview: Option<String>,
    register: Option<String>,
    delete: Option<(String, bool)>,
}
fn catalog(ui: &mut egui::Ui, view: &mut View, window_height: f32) -> CatalogRequests {
    let mut requests = CatalogRequests::default();
    let prefix = if view.folder.is_empty() { String::new() } else { format!("{}/", view.folder) };
    let query = view.filter.trim().to_lowercase();
    let rows = view.rows["drawings"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut folders = std::collections::BTreeSet::new();
    for path in view.rows["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .chain(rows.iter().filter_map(|r| r["name"].as_str()?.rsplit_once('/').map(|(folder, _)| folder)))
    {
        if let Some(child) = path.strip_prefix(&prefix).and_then(|p| p.split('/').next()).filter(|p| !p.is_empty()) {
            folders.insert(child);
        }
    }
    let mut navigate = None;
    let width = ui.available_width().max(1.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(crate::tl!("Project")).clicked() {
            navigate = Some(String::new());
        }
        let mut path = String::new();
        for part in view.folder.split('/').filter(|s| !s.is_empty()) {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(part);
            ui.label("/");
            if ui.button(part).clicked() {
                navigate = Some(path.clone());
            }
        }
    });
    ui.add_space(4.0);
    let height = (window_height - 160.0).max(220.0);
    ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Panel::left("navigator_folders").default_size(190.0).size_range((width * 0.10)..=(width * 0.48)).resizable(true).show(ui, |ui| {
            ui.strong(crate::tl!("Folders"));
            ui.add_space(6.0);
            if !view.folder.is_empty() && ui.button(crate::tl!("Parent Folder")).clicked() {
                navigate = Some(view.folder.rsplit_once('/').map_or("", |(p, _)| p).to_string());
            }
            egui::ScrollArea::vertical().id_salt("folder_list").max_height(260.0).auto_shrink([true, true]).show(ui, |ui| {
                for folder in folders {
                    if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(folder).frame(false)).clicked() {
                        navigate = Some(format!("{prefix}{folder}"));
                    }
                }
            });
        });
        let remaining = ui.available_width().max(1.);
        egui::Panel::left("navigator_table").default_size(440.).size_range((remaining * 0.20)..=(remaining * 0.78)).resizable(true).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut view.filter).hint_text(crate::tl!("Search drawings")).desired_width(f32::INFINITY));
            ui.separator();
            egui::ScrollArea::both().id_salt("drawing_list").auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("navigator_drawings").striped(true).show(ui, |ui| {
                    for heading in ["Drawing", "Drawing title", "Revision", "Created by"] {
                        ui.strong(crate::i18n::t(heading));
                    }
                    ui.end_row();
                    for row in rows {
                        let Some(name) = row["name"].as_str() else { continue };
                        let Some(file) = name.strip_prefix(&prefix).filter(|f| !f.contains('/')) else { continue };
                        if !query.is_empty()
                            && !["name", "title", "revision", "creator"]
                                .iter()
                                .any(|key| row[*key].as_str().unwrap_or("").to_lowercase().contains(&query))
                        {
                            continue;
                        }
                        let selected = view.selection == name;
                        let mut clicked = ui.selectable_label(selected, file).clicked();
                        for key in ["title", "revision", "creator"] {
                            let value = row[key].as_str().filter(|s| !s.is_empty()).unwrap_or("-");
                            clicked |= ui.selectable_label(selected, value).clicked();
                        }
                        if clicked {
                            view.confirm_delete = None;
                            view.selection = name.into();
                            view.preview = None;
                            view.message.clear();
                            if row["local"] == true {
                                requests.preview = Some(name.to_owned());
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        egui::ScrollArea::vertical().id_salt("drawing_preview").auto_shrink([false, false]).show(ui, |ui| {
            ui.strong(crate::tl!("Preview"));
            ui.add_space(6.0);
            if let Some(row) = rows.iter().find(|r| r["name"] == view.selection) {
                ui.heading(row["title"].as_str().filter(|s| !s.is_empty()).unwrap_or(&view.selection));
                ui.label(&view.selection);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} {}", crate::tl!("Revision"), row["revision"].as_str().filter(|s| !s.is_empty()).unwrap_or("-")));
                    if let Some(creator) = row["creator"].as_str() {
                        ui.label(creator);
                    }
                });
                ui.separator();
                if let Some(texture) = &view.preview {
                    let w = ui.available_width();
                    ui.add(egui::Image::new((texture.id(), egui::vec2(w, w * texture.size_vec2().y / texture.size_vec2().x))).alt_text(format!(
                        "{}: {}",
                        crate::tl!("Preview"),
                        view.selection
                    )));
                }
                ui.add_space(8.0);
                if let Some(fields) = row["metadata"].as_object() {
                    for (key, value) in fields {
                        if let Some(text) = value.as_str() {
                            ui.label(format!("{key}: {text}"));
                        }
                    }
                }
                if row["registered"] == true && ui.button(crate::tl!("Drawing Metadata")).clicked() {
                    view.edit_name = view.selection.clone();
                    view.title = row["title"].as_str().unwrap_or_default().to_owned();
                    view.revision = row["revision"].as_str().unwrap_or_default().to_owned();
                    view.metadata =
                        row["metadata"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect();
                    view.form = Some(CreateForm::Metadata);
                }
                if row["local"] == true {
                    if ui.button(crate::tl!("Open Drawing")).clicked() {
                        requests.open = Some(view.selection.clone());
                    }
                    if row["registered"] != true && ui.button(crate::tl!("Register Drawing")).clicked() {
                        requests.register = Some(view.selection.clone());
                    }
                } else {
                    ui.label(crate::tl!("Not available in this local project folder"));
                }
                if view.confirm_delete.as_ref() == Some(&view.selection) {
                    ui.label(if row["local"] == true {
                        crate::tl!("Permanently delete this file and its catalog entry?")
                    } else {
                        crate::tl!("Remove this drawing from the project catalog?")
                    });
                    if ui.button(crate::tl!("Confirm Delete")).clicked() {
                        requests.delete = Some((view.selection.clone(), row["local"] != true));
                        view.confirm_delete = None;
                    }
                    if ui.button(crate::tl!("Cancel")).clicked() {
                        view.confirm_delete = None;
                    }
                } else if ui.button(crate::tl!("Delete Drawing")).clicked() {
                    view.confirm_delete = Some(view.selection.clone());
                }
            } else {
                ui.label(crate::tl!("Select a drawing"));
            }
        });
    });
    if let Some(path) = navigate {
        view.folder = path;
        view.selection.clear();
        view.preview = None;
    }

    requests
}

fn registered(command: &str, project: Option<cadcraft_engine::project::Project>, args: Value) -> Result<Value, String> {
    let mut session = cadcraft_engine::Session::empty();
    session.project = project;
    session.execute(command, &args).map_err(|e| e.to_string())
}

fn project_drawings(project: cadcraft_engine::project::Project) -> Result<Value, String> {
    registered("mccad.project.register", Some(project.clone()), json!({}))?;
    registered("mcnavigator", Some(project), json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    #[test]
    fn project_preview_grows_with_the_available_width() {
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let view = View { selection: "Plan.dxf".into(), rows: json!({"drawings":[{"name":"Plan.dxf","local":true}]}), ..Default::default() };
            let mut harness = Harness::builder().with_size(egui::vec2(650., 600.)).build_ui_state(
                move |ui, view: &mut View| {
                    crate::theme::apply(ui.ctx(), theme, false);
                    view.preview.get_or_insert_with(|| {
                        ui.ctx().load_texture("preview", egui::ColorImage::filled([4, 3], egui::Color32::WHITE), Default::default())
                    });
                    catalog(ui, view, ui.available_height());
                },
                view,
            );
            harness.run_steps(4);
            let narrow = harness.get_by_label("Preview: Plan.dxf").rect();
            harness.set_size(egui::vec2(1000., 600.));
            harness.run_steps(4);
            let wide = harness.get_by_label("Preview: Plan.dxf").rect();
            assert!(wide.width() > narrow.width() && wide.height() > narrow.height());
        }
    }
}
