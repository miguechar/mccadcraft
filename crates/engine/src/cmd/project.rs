use super::{CommandSpec, always, bad, str_param};
use crate::{Result, Session};
use serde_json::{Value, json};
fn err(e: String) -> crate::EngineError {
    bad("mccad", e)
}
pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("mccad.project.choose", "Choose Existing Project", choose)
            .menu(&["Tools", "MCCAD", "Choose Existing Project"])
            .enabled(authenticated)
            .noundo()
            .params("{root}: open an existing project folder; never initializes one"),
        CommandSpec::new("mccad.project.create", "Create Project", create_project)
            .menu(&["Tools", "MCCAD", "Create Project"])
            .enabled(authenticated)
            .noundo()
            .params("{parent,name}: create a new project subfolder inside the chosen directory"),
        CommandSpec::new("mccad.project", "Select Project", select)
            .enabled(authenticated)
            .noundo()
            .params("{root,name?}: select an existing project folder or initialize its manifest"),
        CommandSpec::new("mccad.project.status", "Project Status", status).enabled(always).noundo(),
        CommandSpec::new("mccad.project.register", "Register Project", register).enabled(always).noundo(),
        CommandSpec::new("mccad.auth", "Email and Password Sign In", auth_status)
            .menu(&["Tools", "MCCAD", "Email and Password Sign In"])
            .enabled(always)
            .noundo(),
        CommandSpec::new("mccad.auth.status", "Sign-in Status", auth_status).enabled(always).noundo(),
        CommandSpec::new("mccad.auth.begin", "Sign In", begin).enabled(always).noundo(),
        CommandSpec::new("mccad.auth.connect", "Use Configured Sign-in", connect).enabled(always).noundo(),
        CommandSpec::new("mccad.auth.signout", "Sign Out", signout).enabled(always).noundo(),
        CommandSpec::new("mcnavigator", "MCNavigator", list).menu(&["Tools", "MCCAD", "MCNavigator"]).enabled(always).noundo(),
        CommandSpec::new("mccad.drawing.create", "Create New Drawing", create)
            .enabled(always)
            .noundo()
            .params("{name: relative DWG/DXF filename}: create and register a project drawing without overwriting"),
        CommandSpec::new("mccad.drawing.authorize", "Authorize Project Drawing", authorize_drawing)
            .enabled(always)
            .noundo()
            .params("{name: relative drawing filename}: validate project membership and return a local path for background opening"),
        CommandSpec::new("mccad.drawing.register", "Register Project Drawing", register_drawing)
            .enabled(always)
            .noundo()
            .params("{name: relative DWG/DXF filename}: register an existing project drawing"),
        CommandSpec::new("mccad.drawing.open", "Open Project Drawing", open).enabled(always).noundo().params("{name: relative drawing filename}"),
    ]
}
fn authenticated(_: &Session) -> std::result::Result<(), String> {
    crate::project_auth::token().map(|_| ())
}
fn selected(s: &Session) -> Result<&crate::project::Project> {
    s.project.as_ref().ok_or_else(|| bad("mccad", "Select a project first"))
}
fn select(s: &mut Session, p: &Value) -> Result<Value> {
    let root = str_param(p, "root").ok_or_else(|| bad("mccad.project", "Choose a project folder"))?;
    let project = crate::project::select(root, str_param(p, "name")).map_err(err)?;
    let v = json!(project);
    s.project = Some(project);
    Ok(v)
}
fn status(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(json!({"project":s.project,"auth":crate::project_auth::status()}))
}
fn register(s: &mut Session, _: &Value) -> Result<Value> {
    let p = selected(s)?;
    crate::project::cloud("register", json!({"projectId":p.id,"name":p.name})).map_err(err)
}
fn auth_status(_: &mut Session, _: &Value) -> Result<Value> {
    Ok(crate::project_auth::status())
}
fn begin(_: &mut Session, _: &Value) -> Result<Value> {
    crate::project_auth::begin().map_err(err)
}
fn connect(_: &mut Session, _: &Value) -> Result<Value> {
    crate::project_auth::connect().map_err(err)
}
fn signout(_: &mut Session, _: &Value) -> Result<Value> {
    crate::project_auth::sign_out().map_err(err)
}
fn list(s: &mut Session, _: &Value) -> Result<Value> {
    crate::project::drawings(selected(s)?).map_err(err)
}
fn create(s: &mut Session, p: &Value) -> Result<Value> {
    crate::project::create_drawing(selected(s)?, str_param(p, "name").ok_or_else(|| bad("mccad", "Enter a drawing filename"))?).map_err(err)
}
fn open(s: &mut Session, p: &Value) -> Result<Value> {
    crate::project::open_drawing(s, str_param(p, "name").ok_or_else(|| bad("mccad", "Choose a drawing"))?)
}

fn register_drawing(s: &mut Session, p: &Value) -> Result<Value> {
    crate::project::register_drawing(selected(s)?, str_param(p, "name").ok_or_else(|| bad("mccad", "Choose a drawing"))?).map_err(err)
}

fn authorize_drawing(s: &mut Session, p: &Value) -> Result<Value> {
    let path = crate::project::authorized_path(selected(s)?, str_param(p, "name").ok_or_else(|| bad("mccad", "Choose a drawing"))?).map_err(err)?;
    Ok(json!({"path":path.to_str().ok_or_else(||bad("mccad","Invalid drawing path"))?}))
}

fn choose(s: &mut Session, p: &Value) -> Result<Value> {
    let root = str_param(p, "root").ok_or_else(|| bad("mccad", "Choose a project folder"))?;
    let project = crate::project::choose(root).map_err(err)?;
    let value = json!(project);
    s.project = Some(project);
    Ok(value)
}
fn create_project(s: &mut Session, p: &Value) -> Result<Value> {
    let parent = str_param(p, "parent").ok_or_else(|| bad("mccad", "Choose a location"))?;
    let name = str_param(p, "name").ok_or_else(|| bad("mccad", "Enter a project name"))?;
    let project = crate::project::create(parent, name).map_err(err)?;
    let value = json!(project);
    s.project = Some(project);
    Ok(value)
}
