//! Equipment uses block geometry and standard extended data, so native drawing saves retain it.
use super::{CommandSpec, bad, has_doc, str_param};
use crate::{Result, Session};
use cadcraft_doc::{
    Drawing, EntityKind, Handle,
    equipment::{self, Equipment},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub fn specs() -> Vec<CommandSpec> {
    let mut commands = vec![
        CommandSpec::new("createequipment", "Create Equipment", create).menu(&["Tools", "Equipment", "Create Equipment"]).enabled(has_doc)
            .params("{block, name, metadata?: {key: value}, handle?: existing block reference, at?: [x,y]}: create and place equipment, or convert a reference"),
        CommandSpec::new("equipmentmanager", "Equipment Manager", list).menu(&["Tools", "Equipment", "Equipment Manager"]).enabled(has_doc).noundo().params("{}: list equipment and references in open drawings"),
        CommandSpec::new("equipment.update", "Edit Equipment", update).enabled(has_doc).params("{id, name, metadata: {key: value}}: update this drawing's definition and placements"),
        CommandSpec::new("equipment.delete", "Delete Equipment", delete).enabled(has_doc).params("{id}: remove equipment identity, retaining placed blocks"),
        CommandSpec::new("equipment.insert", "Insert Equipment", insert).enabled(has_doc).params("{id, at?: [x,y]}: place another reference"),
        CommandSpec::new("equipment.drawing", "Register Equipment Drawing", drawing).enabled(has_doc).params("{}: assign a persistent drawing ID for cloud references; save the drawing afterward"),
        CommandSpec::new("equipment.export", "Export Equipment Catalog", export).enabled(has_doc).noundo().params("{}: export definitions, block geometry and drawing references for Postgres backend"),
    ];
    #[cfg(not(target_arch = "wasm32"))]
    commands.push(
        CommandSpec::new("equipment.cloud", "Equipment Cloud", cloud)
            .noundo()
            .params("{operation: list|sync|update|delete, args?: object}: authenticated Postgres backend catalog operations"),
    );
    commands
}
#[cfg(not(target_arch = "wasm32"))]
fn cloud(_: &mut Session, p: &Value) -> Result<Value> {
    crate::equipment_cloud::call(str_param(p, "operation").unwrap_or("list"), p.get("args").cloned().unwrap_or(json!({})))
        .map_err(|e| bad("equipment.cloud", e))
}
fn key(block: &str) -> (String, String) {
    ("BLOCK_RECORD".into(), block.to_uppercase())
}
fn catalog(d: &Drawing) -> Vec<Equipment> {
    let mut items = BTreeMap::new();
    for e in d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).filter_map(|e| equipment::of(e)) {
        items.insert(e.id.clone(), e);
    }
    for b in d.blocks.values() {
        if let Some(e) = d.foreign.records.get(&key(&b.name)).and_then(|extra| equipment::read(&extra.xdata)) {
            items.insert(e.id.clone(), e);
        }
    }
    items.into_values().collect()
}
fn find(s: &Session, p: &Value) -> Result<Equipment> {
    let id = str_param(p, "id").ok_or_else(|| bad("equipment", "Equipment ID is required"))?;
    catalog(s.doc()?).into_iter().find(|e| e.id == id).ok_or_else(|| bad("equipment", "Equipment not found in this drawing"))
}
fn text(p: &Value) -> Result<(String, BTreeMap<String, String>)> {
    let name = str_param(p, "name").unwrap_or("").trim().to_string();
    if name.is_empty() || name.len() > 255 {
        return Err(bad("equipment", "Equipment name must contain 1 to 255 bytes"));
    }
    let metadata: BTreeMap<String, String> = serde_json::from_value(p.get("metadata").cloned().unwrap_or(json!({})))
        .map_err(|_| bad("equipment", "Metadata must contain text keys and values"))?;
    if metadata.len() > 32 || metadata.iter().any(|(k, v)| k.trim().is_empty() || k != k.trim() || k.len() > 80 || v.len() > 255) {
        return Err(bad("equipment", "Use up to 32 metadata fields, with nonempty trimmed keys up to 80 bytes and values up to 255 bytes"));
    }
    Ok((name, metadata))
}
fn save(d: &mut Drawing, e: &Equipment) -> Result<()> {
    let tags = &mut Arc::make_mut(&mut d.foreign).records.entry(key(&e.block)).or_default().xdata;
    equipment::write(tags, Some(e)).map_err(|err| bad("equipment", err.to_string()))?;
    let handles: Vec<_> = d
        .model
        .iter()
        .chain(d.layouts.iter().flat_map(|l| l.entities.iter()))
        .filter(|entity| equipment::of(entity).is_some_and(|old| old.id == e.id))
        .map(|entity| entity.handle)
        .collect();
    let mut xdata = Vec::new();
    equipment::write(&mut xdata, Some(e)).map_err(|err| bad("equipment", err.to_string()))?;
    for h in handles {
        d.modify_entity(h, |entity| {
            let _ = equipment::write(&mut entity.common.xdata, None);
            entity.common.xdata.extend(xdata.clone());
        })?;
    }
    Ok(())
}
fn create(s: &mut Session, p: &Value) -> Result<Value> {
    let (name, metadata) = text(p)?;
    let block = str_param(p, "block").ok_or_else(|| bad("createequipment", "Select a block"))?;
    let b = s.doc()?.block(block).ok_or_else(|| bad("createequipment", "Block not found"))?;
    if b.anonymous || b.xref_path.is_some() || b.name.starts_with('*') {
        return Err(bad("createequipment", "Select a local named block"));
    }
    let mut definition = (**b).clone();
    let source_block = b.name.clone();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| bad("equipment", e.to_string()))?.as_nanos();
    let id = format!("eq-{:x}-{nanos:x}", std::process::id());
    let block = format!("__mccad_{id}");
    definition.name = block.clone();
    let e = Equipment { id, name, block, source_block, metadata };
    let mut tags = Vec::new();
    equipment::write(&mut tags, Some(&e)).map_err(|err| bad("equipment", err.to_string()))?;
    let h = if let Some(handle) = str_param(p, "handle") {
        let h = Handle::parse_hex(handle).ok_or_else(|| bad("createequipment", "Invalid handle"))?;
        let entity = s.doc()?.entity(h).ok_or_else(|| bad("createequipment", "Reference not found"))?;
        if !matches!(&entity.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(&e.source_block)) {
            return Err(bad("createequipment", "Selected reference must use the selected block"));
        }
        if s.doc()?.layer(&entity.common.layer).is_some_and(|l| l.locked) {
            return Err(bad("createequipment", "The selected reference is on a locked layer"));
        }
        h
    } else {
        let value = super::blocks::run_insert(s, &json!({"name": e.source_block, "at": p.get("at").cloned().unwrap_or(json!([0,0]))}))?;
        Handle::parse_hex(value["handle"].as_str().or_else(|| value["insert"].as_str()).unwrap_or(""))
            .ok_or_else(|| bad("createequipment", "Block insertion did not return a reference"))?
    };
    s.doc_mut()?.blocks.insert(e.block.clone(), Arc::new(definition));
    s.doc_mut()?.modify_entity(h, |entity| {
        if let EntityKind::Insert(i) = &mut entity.kind {
            i.block = e.block.clone();
        }
        let _ = equipment::write(&mut entity.common.xdata, None);
        entity.common.xdata.extend(tags);
    })?;
    save(s.doc_mut()?, &e)?;
    Ok(json!({"equipment":e, "handle":h.hex()}))
}
fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let active = s.state()?.uid;
    let mut references: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for st in &s.docs {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for entity in st.doc.model.iter().chain(st.doc.layouts.iter().flat_map(|l| l.entities.iter())) {
            if let Some(e) = equipment::of(entity) {
                *counts.entry(e.id).or_default() += 1;
            }
        }
        for (id, count) in counts {
            references.entry(id).or_default().push(json!({"name":st.title,"count":count,"saved":st.path.is_some(),"current":st.uid==active}));
        }
    }
    let records: Vec<_> = catalog(s.doc()?)
        .into_iter()
        .map(|e| {
            let drawings = references.remove(&e.id).unwrap_or_default();
            json!({"equipment":e,"drawings":drawings})
        })
        .collect();
    Ok(json!({"items":records,"referenceScope":"open drawings; synchronize with Postgres backend for published drawing references"}))
}
fn update(s: &mut Session, p: &Value) -> Result<Value> {
    let mut e = find(s, p)?;
    (e.name, e.metadata) = text(p)?;
    save(s.doc_mut()?, &e)?;
    Ok(json!(e))
}
fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let e = find(s, p)?;
    let d = s.doc_mut()?;
    let handles: Vec<_> = d
        .model
        .iter()
        .chain(d.layouts.iter().flat_map(|l| l.entities.iter()))
        .filter(|entity| equipment::of(entity).is_some_and(|v| v.id == e.id))
        .map(|entity| entity.handle)
        .collect();
    for h in handles {
        d.modify_entity(h, |entity| {
            let _ = equipment::write(&mut entity.common.xdata, None);
        })?;
    }
    if let Some(extra) = Arc::make_mut(&mut d.foreign).records.get_mut(&key(&e.block)) {
        equipment::write(&mut extra.xdata, None).map_err(|err| bad("equipment", err.to_string()))?;
    }
    Ok(json!({"deleted":e.id,"placedBlocksRetained":true}))
}
fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let e = find(s, p)?;
    let value = super::blocks::run_insert(s, &json!({"name":e.block,"at":p.get("at").cloned().unwrap_or(json!([0,0]))}))?;
    let h = Handle::parse_hex(value["handle"].as_str().or_else(|| value["insert"].as_str()).unwrap_or(""))
        .ok_or_else(|| bad("equipment.insert", "Block insertion failed"))?;
    let mut tags = Vec::new();
    equipment::write(&mut tags, Some(&e)).map_err(|err| bad("equipment", err.to_string()))?;
    s.doc_mut()?.modify_entity(h, |entity| entity.common.xdata.extend(tags))?;
    Ok(json!({"handle":h.hex()}))
}
fn drawing(s: &mut Session, _: &Value) -> Result<Value> {
    let key = ("BLOCK_RECORD".into(), "*MODEL_SPACE".into());
    let tags = s.doc()?.foreign.records.get(&key).map(|e| e.xdata.as_slice()).unwrap_or(&[]);
    if let Some(start) = tags.iter().position(|t| t.code == 1001 && t.value == "MCCAD_DRAWING")
        && let Some(tag) = tags.get(start + 1).filter(|t| t.code == 1000)
    {
        return Ok(json!({"id":tag.value}));
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| bad("equipment.drawing", e.to_string()))?.as_nanos();
    let id = format!("drawing-{:x}-{nanos:x}", std::process::id());
    let tags = &mut Arc::make_mut(&mut s.doc_mut()?.foreign).records.entry(key).or_default().xdata;
    tags.extend([cadcraft_doc::RawTag { code: 1001, value: "MCCAD_DRAWING".into() }, cadcraft_doc::RawTag { code: 1000, value: id.clone() }]);
    Ok(json!({"id":id}))
}
fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let mut value = list(s, p)?;
    let st = s.state()?;
    let tags = st.doc.foreign.records.get(&("BLOCK_RECORD".into(), "*MODEL_SPACE".into())).map(|e| e.xdata.as_slice()).unwrap_or(&[]);
    let id = tags
        .iter()
        .position(|t| t.code == 1001 && t.value == "MCCAD_DRAWING")
        .and_then(|i| tags.get(i + 1))
        .filter(|t| t.code == 1000)
        .map(|t| t.value.as_str());
    value["drawing"] = json!({"id":id,"name":st.title,"saved":st.path.is_some(), "current":st.uid==s.state().map(|active|active.uid).unwrap_or(0)});

    for item in value["items"].as_array_mut().into_iter().flatten() {
        if let Some(b) = item["equipment"]["block"].as_str().and_then(|n| s.doc().ok()?.block(n)) {
            item["block"] = json!(b);
            item["entities"] = json!(b.entities.iter().collect::<Vec<_>>());
        }
    }
    Ok(value)
}
