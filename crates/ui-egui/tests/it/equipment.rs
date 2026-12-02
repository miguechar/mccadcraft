use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::{
    Harness,
    kittest::{Queryable, by},
};
#[test]
fn equipment_dialogs_open_from_registered_commands_in_both_themes() {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let app = CadApp::new(Session::new(), Services::default());
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            move |ui, app: &mut CadApp| {
                cadcraft_ui_egui::theme::apply(ui.ctx(), theme, false);
                app.logic(&ui.ctx().clone());
                cadcraft_ui_egui::equipment::ribbon(app, ui);
                cadcraft_ui_egui::dialogs::show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Equipment").click();
        h.run_steps(3);
        h.get(by().label("Create Equipment").role(egui::accesskit::Role::Button)).click();
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_deref(), Some("createequipment"));
        h.get(by().label("Cancel").role(egui::accesskit::Role::Button)).focus();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert!(h.state().ui.dialog.is_none());
        h.state_mut().run("equipmentmanager", serde_json::Value::Null).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Equipment in the current drawing").is_some());
        assert_eq!(h.state().ui.dialog.as_deref(), Some("equipmentmanager"));
    }
}
