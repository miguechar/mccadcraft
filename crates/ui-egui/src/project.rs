//! MCCAD project selection, browser sign-in, and MCNavigator.
use crate::{CadApp, theme::Tokens};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
#[derive(Clone, Default)]
struct View {
    name: String,
    drawing: String,
    message: String,
    email: String,
    password: String,
    account_name: String,
    signup: bool,
    rows: Value,
    load_attempt: String,
    auth_revision: u64,
    work: Option<Work>,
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
    if view.auth_revision != auth_revision {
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
                        "open" => {
                            if let Some(path) = v["path"].as_str() {
                                app.open_path(std::path::Path::new(path));
                                view.message.clear();
                            }
                        }
                        "list" => {
                            view.rows = v;
                            view.message.clear();
                        }
                        "registerDrawing" | "create" => {
                            view.rows = Value::Null;
                            view.load_attempt.clear();
                            view.message = crate::tl!("Drawing saved in the project catalog.").into();
                            view.drawing.clear();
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
    let title = match kind {
        "mccad.project" => "Projects",
        "mccad.project.create" => "Create Project",
        "mccad.auth" => "MCCAD Sign In",
        _ => "MCNavigator",
    };
    let mut cancel = false;
    let mut open_request = None;
    let mut register_request = None;
    egui::Window::new(crate::i18n::t(title)).id(egui::Id::unique(title)).open(open).default_size(egui::vec2(640.0, 440.0)).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(p) = &app.session.project {
                ui.label(format!("{}: {}", crate::tl!("Project"), p.name));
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
                ui.label(crate::tl!("Choose Existing Project opens a project folder. Create Project makes a new project in a location you choose."));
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
                let status = cadcraft_engine::project_auth::status();
                if status["signedIn"] == true {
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
                        .add_enabled(view.work.is_none() && app.session.project.is_some(), egui::Button::new(crate::tl!("Open Selected Project")))
                        .clicked()
                        && let Some(p) = app.session.project.clone()
                    {
                        worker(&mut view, ctx, "register", p.id.clone(), move || registered("mccad.project.register", Some(p), json!({})));
                    }
                    if ui.add_enabled(app.session.project.is_some(), egui::Button::new(crate::tl!("MCNavigator"))).clicked() {
                        app.start("mcnavigator");
                    }
                } else {
                    ui.label(crate::tl!("Sign in with your email address and password."));
                    let email_label = ui.label(crate::tl!("Email"));
                    ui.add(egui::TextEdit::singleline(&mut view.email)).labelled_by(email_label.id);
                    let password_label = ui.label(crate::tl!("Password"));
                    ui.add(egui::TextEdit::singleline(&mut view.password).password(true)).labelled_by(password_label.id);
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
                            egui::Button::new(if view.signup { crate::tl!("Create Account") } else { crate::tl!("Sign In") }),
                        )
                        .clicked()
                    {
                        let email = view.email.trim().to_string();
                        let password = std::mem::take(&mut view.password);
                        let name = view.signup.then(|| view.account_name.clone());
                        worker(&mut view, ctx, "begin", current.clone(), move || cadcraft_engine::project_auth::authenticate(email, password, name));
                    }
                }
            } else {
                let signed = cadcraft_engine::project_auth::status()["signedIn"] == true;
                if !signed {
                    ui.label(crate::tl!("Sign in to view project drawings"));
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
                    if ui.button(crate::tl!("Refresh Drawings")).clicked()
                        && let Some(p) = app.session.project.clone()
                    {
                        worker(&mut view, ctx, "list", p.id.clone(), move || project_drawings(p));
                    }
                    if view.rows["projectId"] == current {
                        for row in view.rows["drawings"].as_array().into_iter().flatten() {
                            if let Some(name) = row["name"].as_str() {
                                ui.horizontal(|ui| {
                                    ui.label(name);
                                    if row["local"] == true && row["registered"] != true && ui.button(crate::tl!("Register Drawing")).clicked() {
                                        register_request = Some(name.to_string());
                                    }
                                    if row["local"] == true && ui.button(crate::tl!("Open Drawing")).clicked() {
                                        open_request = Some(name.to_string());
                                    } else if row["local"] != true {
                                        ui.label(crate::tl!("Not available in this local project folder"));
                                    }
                                });
                            }
                        }
                    }
                    if view.rows["truncated"] == true {
                        ui.label(crate::tl!("Additional project drawings are not shown"));
                    }
                    ui.separator();
                    ui.name_inputs(crate::tl!("New drawing filename"), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut view.drawing).hint_text(crate::tl!("New drawing filename (DWG or DXF)")));
                    });
                    if ui.button(crate::tl!("Create New Drawing")).clicked()
                        && let Some(p) = app.session.project.clone()
                    {
                        let name = view.drawing.clone();
                        worker(&mut view, ctx, "create", p.id.clone(), move || registered("mccad.drawing.create", Some(p), json!({"name":name})));
                    }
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
    if let Some(name) = open_request
        && let Some(p) = app.session.project.clone()
    {
        worker(&mut view, ctx, "open", p.id.clone(), move || registered("mccad.drawing.authorize", Some(p), json!({"name":name})));
    }
    if let Some(name) = register_request
        && let Some(p) = app.session.project.clone()
    {
        worker(&mut view, ctx, "registerDrawing", p.id.clone(), move || registered("mccad.drawing.register", Some(p), json!({"name":name})));
    }
    if !*open {
        view.password.clear();
    }
    if cancel {
        *open = false;
    }
    ctx.data_mut(|d| d.insert_temp(id(), view));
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
