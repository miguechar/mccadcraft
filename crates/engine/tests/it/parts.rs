use cadcraft_engine::{
    Session,
    doc::{Handle, parts},
    properties,
};
use serde_json::json;
#[test]
fn catalog_registration_placement_counts_and_persistence() {
    let mut s = Session::new();
    s.execute("new", &json!({})).unwrap();
    let line = s.execute("line", &json!({"points":[[0,0],[10,10]]})).unwrap()["handles"][0].clone();
    s.execute("block", &json!({"name":"Bracket","base":[0,0],"handles":[line],"keep":"delete"})).unwrap();
    let before = s.doc().unwrap().model.len();
    let part=s.execute("createpart",&json!({"block":"Bracket","name":"Mounting bracket","metadata":{"Part number":"BR-01","Vendor":"Example","Link":"https://example.com","Description":"Mount"}})).unwrap();
    assert_eq!(s.doc().unwrap().model.len(), before);
    let id = &part["parts"]["id"];
    assert_eq!(s.execute("partcatalog", &json!({})).unwrap()["items"][0]["drawings"][0]["count"], 0);
    let inserted = s.execute("parts.insert", &json!({"id":id,"at":[20,10]})).unwrap();
    let h = Handle::parse_hex(inserted["handle"].as_str().unwrap()).unwrap();
    assert_eq!(properties::describe(s.doc().unwrap(), &[h], Some("Part")).count, 1);
    s.execute("parts.insert", &json!({"id":id,"at":[40,10]})).unwrap();
    assert_eq!(s.execute("partcatalog", &json!({})).unwrap()["items"][0]["drawings"][0]["count"], 2);
    let bytes = cadcraft_io::write(s.doc().unwrap(), "parts.dxf").unwrap();
    let restored = cadcraft_io::read(&bytes, "parts.dxf").unwrap();
    assert_eq!(restored.model.iter().filter_map(|e| parts::of(e)).count(), 2);
    assert_eq!(parts::of(restored.model.iter().next().unwrap()).unwrap().metadata["Part number"], "BR-01");
}

#[test]
fn saved_project_usage_includes_closed_drawings() {
    use cadcraft_engine::cmd::file::{IoHooks, set_io};
    set_io(IoHooks {
        read: |b, n| cadcraft_io::read(b, n).map_err(|e| e.to_string()),
        write: |d, n| cadcraft_io::write(d, n).map_err(|e| e.to_string()),
        plot: None,
    });
    let root = std::env::temp_dir().join(format!("cadcraft-parts-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let mut s = Session::new();
    let h = s.execute("line", &json!({"points":[[0,0],[4,0]]})).unwrap()["handles"][0].clone();
    s.execute("block", &json!({"name":"Plate","base":[0,0],"handles":[h],"keep":"delete"})).unwrap();
    let created = s.execute("createpart", &json!({"block":"Plate","name":"Plate"})).unwrap();
    let id = created["parts"]["id"].clone();
    let unused = cadcraft_io::write(s.doc().unwrap(), "unused.dxf").unwrap();
    std::fs::write(root.join("unused.dxf"), &unused).unwrap();
    s.execute("parts.insert", &json!({"id":id,"at":[0,0]})).unwrap();
    std::fs::write(root.join("placed.dxf"), cadcraft_io::write(s.doc().unwrap(), "placed.dxf").unwrap()).unwrap();
    let mut other = Session::new();
    other.project = Some(cadcraft_engine::project::Project { id: "test".into(), name: "Test".into(), root: root.clone() });
    let list = other.execute("partcatalog", &json!({})).unwrap();
    let drawings = list["items"][0]["drawings"].as_array().unwrap();
    assert!(drawings.iter().any(|d| d["name"] == "unused.dxf" && d["count"] == 0));
    assert!(drawings.iter().any(|d| d["name"] == "placed.dxf" && d["count"] == 1));
    let preview=other.execute("parts.preview",&json!({"id":id})).unwrap();
    let bytes:Vec<u8>=serde_json::from_value(preview["bytes"].clone()).unwrap();
    assert!(cadcraft_io::read(&bytes,"preview.dxf").unwrap().blocks.values().any(|b|b.name=="Plate"));
    other.execute("parts.insert", &json!({"id":id,"at":[10,10]})).unwrap();
    assert!(other.doc().unwrap().model.iter().any(|e| parts::of(e).is_some()));
    std::fs::remove_file(root.join("unused.dxf")).unwrap();
    std::fs::remove_file(root.join("placed.dxf")).unwrap();
    std::fs::remove_dir(root).unwrap();
}
