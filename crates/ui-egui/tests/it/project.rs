use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable, by},
};
#[test]
fn mccad_navigator_requires_sign_in_and_exposes_email_password_account_dialog() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let app = CadApp::new(Session::new(), Services::default());
        let mut h = Harness::builder().with_size(egui::vec2(950.0, 700.0)).build_ui_state(
            move |ui, app: &mut CadApp| {
                cadcraft_ui_egui::theme::apply(ui.ctx(), theme, false);
                app.logic(&ui.ctx().clone());
                cadcraft_ui_egui::project::ribbon(app, ui);
                cadcraft_ui_egui::dialogs::show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("MCCAD").click();
        h.run_steps(3);
        assert!(h.get(by().label("MCNavigator").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        for label in ["Choose Existing Project", "Create Project"] {
            assert!(h.get(by().label(label).role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        }
        h.get_by_label("Login").click();
        h.run_steps(3);
        assert!(h.query_by_label("Sign in with your email address and password.").is_some());
        for (label, value, role) in [
            ("Email", "test@example.com", egui::accesskit::Role::TextInput),
            ("Password", "test-password-1234", egui::accesskit::Role::PasswordInput),
        ] {
            h.get(by().label(label).role(role)).focus();
            h.run_steps(2);
            h.get(by().label(label).role(role)).type_text(value);
            h.run_steps(2);
        }
        assert!(!h.get(by().label("Sign In").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        h.get_by_label("Create a new account").click();
        h.run_steps(3);
        assert!(h.get(by().label("Create Account").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        h.get(by().label("Your name").role(egui::accesskit::Role::TextInput)).focus();
        h.run_steps(2);
        h.get(by().label("Your name").role(egui::accesskit::Role::TextInput)).type_text("Test User");
        h.run_steps(2);
        assert!(!h.get(by().label("Create Account").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        h.state_mut().run("mcnavigator", serde_json::Value::Null).unwrap();
        h.run_steps(3);
        assert!(h.get(by().label("Create New Drawing").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
        assert!(h.query_by_label("Sign in to view project drawings").is_some());
    }
}

#[test]
fn signed_out_project_commands_and_stale_create_dialog_never_open_a_folder_picker() {
    use std::{cell::Cell, rc::Rc};
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    let services = Services {
        pick_folder: Some(Box::new(move |_| {
            seen.set(seen.get() + 1);
            None
        })),
        ..Services::default()
    };
    let mut app = CadApp::new(Session::empty(), services);
    for command in ["mccad.project.choose", "mccad.project.create"] {
        assert!(app.run(command, serde_json::Value::Null).is_err());
    }
    for (command, args) in [
        ("mccad.project.choose", serde_json::json!({"root":"unused"})),
        ("mccad.project.create", serde_json::json!({"parent":"unused","name":"New Project"})),
        ("mccad.project", serde_json::json!({"root":"unused"})),
    ] {
        assert!(app.run(command, args).unwrap_err().contains("Sign in"));
    }
    assert_eq!(count.get(), 0);
    assert!(app.session.project.is_none());
    // A dialog can remain open when another control signs the account out.
    app.ui.dialog = Some("mccad.project.create".into());
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 650.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            cadcraft_ui_egui::dialogs::show(app, ui.ctx());
        },
        app,
    );
    h.run_steps(3);
    h.get(by().label("Project name").role(egui::accesskit::Role::TextInput)).focus();
    h.run_steps(2);
    h.get(by().label("Project name").role(egui::accesskit::Role::TextInput)).type_text("New Project");
    h.run_steps(2);
    assert!(h.get(by().label("Choose Location and Create Project").role(egui::accesskit::Role::Button)).accesskit_node().is_disabled());
    assert_eq!(count.get(), 0);
    assert!(h.state().session.project.is_none());
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(h.state().ui.dialog.is_none());
}
