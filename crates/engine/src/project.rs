//! Projects bind an authenticated backend project to a local drawing folder.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root: PathBuf,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    id: String,
    name: String,
}
const MANIFEST: &str = ".mccad-project.json";
pub fn select(root: &str, name: Option<&str>) -> Result<Project, String> {
    crate::file_access::check_read(root)?;
    let root = std::fs::canonicalize(root).map_err(|_| "Choose an existing project folder".to_string())?;
    if !root.is_dir() {
        return Err("The project location must be a folder".into());
    }
    let path = root.join(MANIFEST);
    crate::file_access::check_read(&path)?;
    let manifest = if path.exists() {
        let mut text = String::new();
        std::fs::File::open(&path)
            .map_err(|_| "Cannot read project manifest")?
            .take(65537)
            .read_to_string(&mut text)
            .map_err(|_| "Cannot read project manifest")?;
        if text.len() > 65536 {
            return Err("Project manifest is too large".into());
        }
        serde_json::from_str::<Manifest>(&text).map_err(|_| "Invalid MCCAD project manifest".to_string())?
    } else {
        let name = name.unwrap_or("").trim();
        if name.is_empty() || name.len() > 120 {
            return Err("Enter a project name of 1 to 120 bytes for this new project folder".into());
        }
        crate::file_access::check_write(&path)?;
        let mut entropy = [0u8; 16];
        getrandom::fill(&mut entropy).map_err(|_| "Cannot generate a secure project ID")?;
        let identifier = entropy.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let manifest = Manifest { id: format!("project-{identifier}"), name: name.into() };
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|_| "Cannot encode project")?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| "Cannot create project manifest; no existing file was overwritten")?
            .write_all(&bytes)
            .map_err(|_| "Cannot save project manifest")?;
        manifest
    };
    if manifest.id.is_empty() || manifest.id.len() > 128 || manifest.name.trim().is_empty() || manifest.name.len() > 120 {
        return Err("Invalid project identity".into());
    }
    Ok(Project { id: manifest.id, name: manifest.name, root })
}
pub fn choose(root: &str) -> Result<Project, String> {
    let manifest = Path::new(root).join(MANIFEST);
    crate::file_access::check_read(&manifest)?;
    if !manifest.is_file() {
        return Err("This folder is not an MCCAD project. Choose a project folder or use Create Project.".into());
    }
    select(root, None)
}
pub fn create(parent: &str, name: &str) -> Result<Project, String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 120
        || name.ends_with(['.', ' '])
        || name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || !matches!(Path::new(name).components().next(), Some(Component::Normal(_)))
    {
        return Err("Enter a project name that can be used as a folder name".into());
    }
    crate::file_access::check_read(parent)?;
    let parent = std::fs::canonicalize(parent).map_err(|_| "Choose an existing location for the new project")?;
    let root = parent.join(name);
    crate::file_access::check_write(&root)?;
    std::fs::create_dir(&root)
        .map_err(|_| "Cannot create project folder. Choose a different name or location; existing folders are never reused.")?;
    match select(root.to_str().ok_or("Project location is not valid Unicode")?, Some(name)) {
        Ok(p) => Ok(p),
        Err(e) => {
            let _ = std::fs::remove_dir(&root);
            Err(e)
        }
    }
}
pub fn cloud(operation: &str, args: Value) -> Result<Value, String> {
    let token = crate::project_auth::token()?;
    let (kind, path) = match operation {
        "register" => ("mutation", "projects:register"),
        "access" => ("query", "projects:access"),
        "drawings" => ("query", "projects:drawings"),
        "deleteDrawing" => ("mutation", "projects:deleteDrawing"),
        "updateDrawing" => ("mutation", "projects:updateDrawing"),
        "addDrawing" => ("mutation", "projects:addDrawing"),
        _ => ("query", "projects:list"),
    };
    crate::equipment_cloud::request(kind, path, args, &token)
}
fn authorize(p: &Project) -> Result<(), String> {
    cloud("access", json!({"projectId":p.id}))?;
    Ok(())
}
fn visit(p: &Project, dir: &Path, rows: &mut Vec<Value>, folders: &mut Vec<String>) -> Result<(), String> {
    crate::file_access::check_read(dir)?;
    let resolved = std::fs::canonicalize(dir).map_err(|_| "Cannot resolve project folder")?;
    if !resolved.starts_with(&p.root) {
        return Err("A project folder points outside its root".into());
    }
    if dir.strip_prefix(&p.root).map_err(|_| "Folder is outside the project")?.components().count() > 64 {
        return Err("Project folder nesting exceeds the supported depth".into());
    }
    if dir != p.root {
        folders.push(dir.strip_prefix(&p.root).map_err(|_| "Folder outside project")?.to_str().ok_or("Invalid folder name")?.replace('\\', "/"));
    }
    if folders.len() > 10000 {
        return Err("Project has too many folders; narrow its root".into());
    }
    crate::file_access::check_read(dir)?;
    for entry in std::fs::read_dir(dir).map_err(|_| "Cannot read a project folder")? {
        let entry = entry.map_err(|_| "Cannot read a project folder entry")?;
        let ty = entry.file_type().map_err(|_| "Cannot inspect a project folder entry")?;
        if ty.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ty.is_dir() {
            visit(p, &path, rows, folders)?;
        } else if ty.is_file()
            && path.extension().and_then(|v| v.to_str()).is_some_and(|v| v.eq_ignore_ascii_case("dwg") || v.eq_ignore_ascii_case("dxf"))
        {
            if rows.len() >= 10000 {
                return Err("Project has more than 10,000 drawings; narrow its root".into());
            }
            crate::file_access::check_read(&path)?;
            let relative = path
                .strip_prefix(&p.root)
                .map_err(|_| "Drawing is outside the project")?
                .to_str()
                .ok_or("Drawing name is not valid Unicode")?
                .replace('\\', "/");
            rows.push(json!({"name":relative,"local":true}));
        }
    }
    Ok(())
}
const STANDARD_FOLDERS: &[&str] = &["Template", "Models", "Models/Electrical", "Models/Structure", "Models/Piping", "Models/HVAC"];

// Empty standard folders are visible even in older projects. Materialize them on the first write.
fn prepare_parent(p: &Project, name: &str) -> Result<(), String> {
    if let Some((parent, _)) = name.rsplit_once('/')
        && STANDARD_FOLDERS.contains(&parent)
    {
        ensure_folders(p, parent)?;
    }
    Ok(())
}

fn ensure_folders(p: &Project, relative: &str) -> Result<(), String> {
    let mut parents = PathBuf::new();
    for part in relative.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
            return Err("Use a relative project folder name".into());
        }
        parents.push(part);
        let name = parents.to_str().ok_or("Invalid folder name")?.replace('\\', "/");
        let path = project_path(p, &name)?;
        crate::file_access::check_read(&path)?;
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => continue,
            Ok(_) => return Err(format!("Project folder is not a directory: {name}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        crate::file_access::check_write(&path)?;
        if let Err(e) = std::fs::create_dir(&path)
            && !(e.kind() == std::io::ErrorKind::AlreadyExists && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()))
        {
            return Err(e.to_string());
        }
    }
    Ok(())
}
pub fn drawings(p: &Project) -> Result<Value, String> {
    authorize(p)?;
    let mut rows = Vec::new();
    let mut folders = Vec::new();
    visit(p, &p.root, &mut rows, &mut folders)?;
    let remote = cloud("drawings", json!({"projectId":p.id}))?;
    for row in remote["drawings"].as_array().into_iter().flatten() {
        if let Some(local) = rows.iter_mut().find(|r| r["name"] == row["name"]) {
            local["title"] = row["title"].clone();
            local["revision"] = row["revision"].clone();
            local["metadata"] = row["metadata"].clone();
            local["creator"] = row["creator"].clone();
            local["registered"] = json!(true);
        } else {
            rows.push(json!({"name":row["name"],"title":row["title"],"revision":row["revision"],"metadata":row["metadata"],"creator":row["creator"],"local":false,"registered":true}));
        }
    }
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    folders.extend(STANDARD_FOLDERS.iter().map(|s| s.to_string()));
    folders.sort();
    folders.dedup();
    Ok(json!({"folders":folders,"drawings":rows,"projectId":p.id,"truncated":remote["truncated"]}))
}
fn project_path(p: &Project, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.len() > 240 || name.contains(['\\', ':']) || !Path::new(name).components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("Use a relative drawing name inside the project".into());
    }
    let path = p.root.join(name);
    crate::file_access::check_read(path.parent().ok_or("Missing drawing folder")?)?;
    let resolved = std::fs::canonicalize(path.parent().ok_or("Missing drawing folder")?).map_err(|_| "Drawing folder does not exist")?;
    if !resolved.starts_with(&p.root) {
        return Err("Drawing folder is outside the project".into());
    }
    Ok(path)
}
pub fn create_folder(p: &Project, name: &str) -> Result<Value, String> {
    authorize(p)?;
    create_folder_path(p, name)?;
    Ok(json!({"name":name}))
}
fn create_folder_path(p: &Project, name: &str) -> Result<(), String> {
    if name.len() > 240 || name.contains(['\\', ':']) || name.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return Err("Enter a relative folder path inside the project".into());
    }
    if let Some((parent, _)) = name.rsplit_once('/') {
        ensure_folders(p, parent)?;
    }

    let path = project_path(p, name)?;
    crate::file_access::check_write(&path)?;
    std::fs::create_dir(path).map_err(|e| e.to_string())?;
    Ok(())
}
fn child(p: &Project, name: &str) -> Result<PathBuf, String> {
    let path = project_path(p, name)?;
    if !path.extension().and_then(|v| v.to_str()).is_some_and(|v| v.eq_ignore_ascii_case("dwg") || v.eq_ignore_ascii_case("dxf")) {
        return Err("Use a DWG or DXF drawing name".into());
    }
    Ok(path)
}
pub fn create_drawing(p: &Project, name: &str, title: &str, revision: &str, metadata: &Value) -> Result<Value, String> {
    authorize(p)?;
    let io = crate::cmd::file::io().ok_or("Drawing I/O is not available")?;
    if title.len() > 512 {
        return Err("Drawing title exceeds 512 bytes".into());
    }
    if revision.len() > 64
        || !(metadata.is_null()
            || metadata.as_object().is_some_and(|m| {
                m.len() <= 32 && m.iter().all(|(k, v)| !k.trim().is_empty() && k.len() <= 128 && v.as_str().is_some_and(|s| s.len() <= 1024))
            }))
    {
        return Err("Invalid drawing revision or metadata".into());
    }
    write_new_drawing(p, name, io)?;
    cloud("addDrawing", json!({"projectId":p.id,"name":name,"title":title,"revision":revision,"metadata":metadata})).map_err(|_| {
        "Drawing was created locally, but backend registration failed. It remains visible in MCNavigator; refresh and retry registration.".to_string()
    })?;
    Ok(json!({"name":name,"projectId":p.id,"created":true}))
}
fn write_new_drawing(p: &Project, name: &str, io: &crate::cmd::file::IoHooks) -> Result<(), String> {
    let d = cadcraft_doc::Drawing::new_imperial();
    write_project_file(p, name, &(io.write)(&d, name)?)
}
fn write_project_file(p: &Project, name: &str, bytes: &[u8]) -> Result<(), String> {
    prepare_parent(p, name)?;
    let path = child(p, name)?;
    crate::file_access::check_write(&path)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "Cannot create drawing; existing files are never overwritten")?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|_| "Drawing write failed; inspect the project folder before retrying")?;
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
pub fn import_drawing(p: &Project, source: &str, folder: &str) -> Result<Value, String> {
    authorize(p)?;
    let io = crate::cmd::file::io().ok_or("Drawing I/O is not available")?;
    let name = copy_drawing(p, source, folder, io)?;
    cloud("addDrawing", json!({"projectId":p.id,"name":name}))
        .map_err(|_| "Drawing imported locally. Refresh and register it to finish adding it to the catalog.".to_owned())?;
    Ok(json!({"name":name}))
}
#[cfg(not(target_arch = "wasm32"))]
fn copy_drawing(p: &Project, source: &str, folder: &str, io: &crate::cmd::file::IoHooks) -> Result<String, String> {
    crate::file_access::check_read(source)?;
    let source_path = Path::new(source);
    let filename = source_path.file_name().and_then(|n| n.to_str()).ok_or("Invalid source filename")?;
    let name = if folder.is_empty() { filename.to_owned() } else { format!("{folder}/{filename}") };
    prepare_parent(p, &name)?;
    child(p, &name)?;
    let bytes = crate::capped_read::read_capped(source_path, crate::cmd::file::MAX_DRAWING_BYTES).map_err(|e| e.to_string())?;
    (io.read)(&bytes, source)?;
    write_project_file(p, &name, &bytes)?;
    Ok(name)
}
#[cfg(target_arch = "wasm32")]
pub fn import_drawing(_: &Project, _: &str, _: &str) -> Result<Value, String> {
    Err("Drawing file import requires the desktop app".into())
}

pub fn delete_drawing(p: &Project, name: &str, catalog_only: bool) -> Result<Value, String> {
    authorize(p)?;
    if !catalog_only {
        remove_local_drawing(p, name)?;
    }
    cloud("deleteDrawing", json!({"projectId":p.id,"name":name}))
        .map_err(|e| if catalog_only { e } else { format!("Local drawing deleted. Refresh and retry catalog removal: {e}") })
}
fn remove_local_drawing(p: &Project, name: &str) -> Result<(), String> {
    let path = child(p, name)?;
    crate::file_access::check_write(&path)?;
    if !std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?.is_file() {
        return Err("Choose a regular drawing file".into());
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok(())
}
pub fn authorized_path(p: &Project, name: &str) -> Result<PathBuf, String> {
    authorize(p)?;
    let path = child(p, name)?;
    crate::file_access::check_read(&path)?;
    let resolved = std::fs::canonicalize(&path).map_err(|_| "Drawing is not available in this project's local folder".to_string())?;
    if !resolved.starts_with(&p.root) {
        return Err("Drawing is outside the project".into());
    }
    Ok(resolved)
}
pub fn open_drawing(s: &mut crate::Session, name: &str) -> crate::Result<Value> {
    let p = s.project.as_ref().ok_or_else(|| crate::cmd::bad("mccad.drawing.open", "Select a project first"))?;
    let path = authorized_path(p, name).map_err(|e| crate::cmd::bad("mccad.drawing.open", e))?;
    s.execute("open", &json!({"path":path.to_str().ok_or_else(||crate::cmd::bad("mccad.drawing.open","Invalid drawing path"))?}))
}

pub fn register_drawing(p: &Project, name: &str) -> Result<Value, String> {
    authorized_path(p, name)?;
    cloud("addDrawing", json!({"projectId":p.id,"name":name}))
}

/// Local drawing paths for read-only project catalog inspection.
pub fn catalog_paths(p: &Project) -> Result<Vec<std::path::PathBuf>, String> {
    let mut rows = Vec::new();
    let mut folders = Vec::new();
    visit(p, &p.root, &mut rows, &mut folders)?;
    Ok(rows.iter().filter_map(|r| r["name"].as_str()).map(|n| p.root.join(n)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir::TempDir;
    #[test]
    fn choosing_never_creates_a_project_and_creation_never_reuses_a_folder() {
        let parent = TempDir::new("project-choice");
        assert!(choose(parent.to_str().unwrap()).is_err());
        assert!(!parent.join(MANIFEST).exists());
        let created = create(parent.to_str().unwrap(), "New Project").unwrap();
        assert_eq!(created.root, std::fs::canonicalize(parent.join("New Project")).unwrap());
        assert_eq!(choose(created.root.to_str().unwrap()).unwrap().id, created.id);
        let before = std::fs::read(created.root.join(MANIFEST)).unwrap();
        assert!(create(parent.to_str().unwrap(), "New Project").is_err());
        assert_eq!(std::fs::read(created.root.join(MANIFEST)).unwrap(), before);
        assert!(create(parent.to_str().unwrap(), "../Escape").is_err());
    }
    #[test]
    fn project_selection_retains_identity_and_scans_nested_drawings_only() {
        let dir = TempDir::new("projects");
        let root = dir.to_str().unwrap();
        let p = select(root, Some("Example Project")).unwrap();
        assert_eq!(select(root, None).unwrap().id, p.id);
        std::fs::create_dir(dir.join("Deck")).unwrap();
        std::fs::write(dir.join("Deck/Plan.dwg"), []).unwrap();
        std::fs::write(dir.join("Notes.txt"), []).unwrap();
        let mut rows = Vec::new();
        std::fs::create_dir(dir.join("Deck/Empty")).unwrap();
        let mut folders = Vec::new();
        visit(&p, &p.root, &mut rows, &mut folders).unwrap();
        assert!(folders.iter().any(|name| name == "Deck/Empty"));
        assert_eq!(rows.iter().map(|v| v["name"].as_str().unwrap()).collect::<Vec<_>>(), vec!["Deck/Plan.dwg"]);
        assert!(child(&p, "../escape.dwg").is_err());
        assert!(child(&p, "C:/escape.dwg").is_err());
        assert!(child(&p, "Deck/../../escape.dwg").is_err());
    }
    #[test]
    fn creating_a_project_drawing_writes_valid_geometry_without_overwriting() {
        let io = crate::cmd::file::IoHooks {
            read: |b, n| cadcraft_io::read(b, n).map_err(|e| e.to_string()),
            write: |d, n| cadcraft_io::write(d, n).map_err(|e| e.to_string()),
            plot: None,
        };
        let dir = TempDir::new("project-drawing");
        let p = select(dir.to_str().unwrap(), Some("Example")).unwrap();
        write_new_drawing(&p, "General.dxf", &io).unwrap();
        let before = std::fs::read(dir.join("General.dxf")).unwrap();
        assert!(cadcraft_io::read(&before, "General.dxf").is_ok());
        assert!(write_new_drawing(&p, "General.dxf", &io).is_err());
        assert_eq!(std::fs::read(dir.join("General.dxf")).unwrap(), before);
    }
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn importing_and_deleting_a_nested_copy_preserves_the_source() {
        let io = crate::cmd::file::IoHooks {
            read: |b, n| cadcraft_io::read(b, n).map_err(|e| e.to_string()),
            write: |d, n| cadcraft_io::write(d, n).map_err(|e| e.to_string()),
            plot: None,
        };
        let external = TempDir::new("drawing-source");
        let source = external.join("Plan.dxf");
        let bytes = (io.write)(&cadcraft_doc::Drawing::new_metric(), "Plan.dxf").unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let dir = TempDir::new("drawing-destination");
        let p = select(dir.to_str().unwrap(), Some("Example")).unwrap();
        std::fs::create_dir(dir.join("Deck")).unwrap();
        let name = copy_drawing(&p, source.to_str().unwrap(), "Deck", &io).unwrap();
        assert_eq!(std::fs::read(dir.join(&name)).unwrap(), bytes);
        assert!(copy_drawing(&p, source.to_str().unwrap(), "Deck", &io).is_err());
        remove_local_drawing(&p, &name).unwrap();
        assert!(!dir.join(name).exists());
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
    #[test]
    fn standard_folders_accept_drawings_and_custom_nested_folders() {
        let dir = TempDir::new("navigator-folders");
        let project = select(dir.to_str().unwrap(), Some("Example")).unwrap();
        write_project_file(&project, "Models/Electrical/Plan.dxf", b"example").unwrap();
        create_folder_path(&project, "Models/Electrical/Deck/Lighting").unwrap();
        assert!(dir.join("Models/Electrical/Deck/Lighting").is_dir());
        assert!(dir.join("Models/Electrical/Plan.dxf").is_file());
        assert!(create_folder_path(&project, "Outside/../Other").is_err());
        assert!(!dir.join("Outside").exists());
    }
    #[test]
    fn selecting_a_project_does_not_grant_unauthenticated_drawing_access() {
        let dir = TempDir::new("project-auth");
        let p = select(dir.to_str().unwrap(), Some("Example")).unwrap();
        assert!(drawings(&p).is_err());
        assert!(create_drawing(&p, "Unauthorized.dxf", "", "", &Value::Null).is_err());
        assert!(!dir.join("Unauthorized.dxf").exists());
    }
}
