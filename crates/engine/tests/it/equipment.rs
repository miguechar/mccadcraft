use cadcraft_engine::{
    Session,
    doc::{EntityKind, Handle, equipment},
    properties,
};
use serde_json::{Value, json};
fn setup() -> (Session, Value) {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points":[[0,0],[4,0]]})).unwrap()["handles"][0].clone();
    let reference = s.execute("block", &json!({"name":"Pump", "base":[0,0],"handles":[line]})).unwrap()["insert"].clone();
    (s, reference)
}
#[test]
fn equipment_metadata_survives_native_formats_and_describes_the_object_type() {
    let (mut s, reference) = setup();
    let created = s
        .execute(
            "createequipment",
            &json!({"block":"Pump","name":"Supply pump","handle":reference,"metadata":{"Manufacturer":"Example","Capacity":"20 L/s","Notes":char::from(0xe9).to_string().repeat(100)}}),
        )
        .unwrap();
    let h = Handle::parse_hex(created["handle"].as_str().unwrap()).unwrap();
    let desc = properties::describe(s.doc().unwrap(), &[h], Some("Equipment"));
    assert_eq!(desc.types[0].name, "Equipment");
    assert_eq!(desc.count, 1);
    assert!(desc.groups.iter().any(|g| g.rows.iter().any(|r| r.value.get("Capacity") == Some(&json!("20 L/s")))));
    s.execute("equipment.drawing", &json!({})).unwrap();
    let original_id = s.execute("equipment.export", &json!({})).unwrap()["drawing"]["id"].clone();
    for filename in ["equipment.dxf", "equipment.dwg"] {
        cadcraft_io::dwg_worker::allow_in_process();
        let bytes = cadcraft_io::write(s.doc().unwrap(), filename).unwrap();
        let d = cadcraft_io::read(&bytes, filename).unwrap();
        let restored = d.model.iter().find_map(|e| equipment::of(e)).expect("Equipment persists");
        assert_eq!(serde_json::to_value(&restored.metadata).unwrap(), created["equipment"]["metadata"]);
        let mut restored_session = Session::new();
        restored_session.open_drawing(d, "Restored", None);
        assert_eq!(restored_session.execute("equipmentmanager", &json!({})).unwrap()["items"][0]["equipment"]["id"], created["equipment"]["id"]);
        assert_eq!(restored_session.execute("equipment.export", &json!({})).unwrap()["drawing"]["id"], original_id);
    }
}
#[test]
fn equipment_edits_copies_delete_and_undo_preserve_block_geometry() {
    let (mut s, _) = setup();
    let created = s.execute("createequipment", &json!({"block":"Pump","name":"Supply pump","at":[5,6]})).unwrap();
    let id = created["equipment"]["id"].clone();
    let inserted = s.execute("equipment.insert", &json!({"id":id,"at":[10,10]})).unwrap();
    let h = Handle::parse_hex(inserted["handle"].as_str().unwrap()).unwrap();
    s.execute("equipment.update", &json!({"id":id,"name":"Updated","metadata":{"Power":"5 kW"}})).unwrap();
    assert_eq!(equipment::of(s.doc().unwrap().entity(h).unwrap()).unwrap().metadata["Power"], "5 kW");
    let before = s.doc().unwrap().model.len();
    s.execute("equipment.delete", &json!({"id":id})).unwrap();
    assert_eq!(s.doc().unwrap().model.len(), before);
    assert!(equipment::of(s.doc().unwrap().entity(h).unwrap()).is_none());
    assert!(matches!(s.doc().unwrap().entity(h).unwrap().kind, EntityKind::Insert(_)));
    s.execute("undo", &json!({})).unwrap();
    assert!(equipment::of(s.doc().unwrap().entity(h).unwrap()).is_some());
}
#[test]
fn invalid_equipment_does_not_insert_geometry_or_register_a_definition() {
    let (mut s, _) = setup();
    let before = s.doc().unwrap().clone();
    assert!(s.execute("createequipment", &json!({"block":"Pump","name":"Test","metadata":{"":"invalid"}})).is_err());
    assert_eq!(s.doc().unwrap(), &before);
    assert!(s.execute("createequipment", &json!({"block":"Missing","name":"Test"})).is_err());
    assert_eq!(s.doc().unwrap(), &before);
}

#[test]
fn equipment_from_the_same_block_has_independent_identity_and_metadata() {
    let (mut s, _) = setup();
    let a = s.execute("createequipment", &json!({"block":"Pump","name":"A","metadata":{"Power":"5"}})).unwrap();
    let b = s.execute("createequipment", &json!({"block":"Pump","name":"B","metadata":{"Power":"10"}})).unwrap();
    assert_ne!(a["equipment"]["id"], b["equipment"]["id"]);
    s.execute("equipment.update", &json!({"id":a["equipment"]["id"],"name":"A","metadata":{"Power":"7"}})).unwrap();
    let h = Handle::parse_hex(b["handle"].as_str().unwrap()).unwrap();
    assert_eq!(equipment::of(s.doc().unwrap().entity(h).unwrap()).unwrap().metadata["Power"], "10");
    assert_eq!(s.execute("equipmentmanager", &json!({})).unwrap()["items"].as_array().unwrap().len(), 2);
}
