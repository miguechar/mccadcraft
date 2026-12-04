//! Part uses block geometry and standard extended data, so native drawing saves retain it.
use super::{CommandSpec, bad, has_doc, str_param};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};
use cadcraft_doc::{
    Drawing, Handle,
    parts::{self, Part},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("createpart", "Create Part", create)
            .menu(&["Tools", "Parts", "Create Part"])
            .enabled(has_doc)
            .params("{block, name, metadata?: {Part number?, Vendor?, Link?, Description?}}: register a part without placing it"),
        CommandSpec::new("partcatalog", "Parts Catalog", list)
            .menu(&["Tools", "Parts", "Parts Catalog"])
            .enabled(has_doc)
            .noundo()
            .params("{}: catalog with per drawing usage"),
        CommandSpec::new("parts.update", "Edit Part", update).enabled(has_doc).params("{id,name,metadata}"),
        CommandSpec::new("parts.delete", "Delete Part", delete).enabled(has_doc).params("{id}: retain geometry"),
        CommandSpec::new("parts.preview", "Part Preview", preview).enabled(has_doc).noundo().params("{id}: source drawing bytes for block preview"),
        CommandSpec::new("parts.insert", "Insert Part", insert)
            .enabled(has_doc)
            .params("{id,at:[x,y]}")
            .interactive(|_| Ok(Box::new(PlacePart(None)))),
    ]
}
struct PlacePart(Option<String>);

impl Interactive for PlacePart {
    fn name(&self) -> &'static str {
        "PARTS.INSERT"
    }
    fn prompt(&self, _: &Session) -> Prompt {
        if self.0.is_some() { Prompt::new("Specify part insertion point", Accept::POINT) } else { Prompt::new("Enter part ID", Accept::TEXT) }
    }
    fn input(&mut self, s: &mut Session, input: Input) -> Result<Step> {
        match (&self.0, input) {
            (None, Input::Text(id)) => {
                self.0 = Some(id);
                Ok(Step::Continue)
            }
            (Some(id), Input::Point(at)) => {
                insert(s, &json!({"id":id,"at":[at.x,at.y]}))?;
                Ok(Step::Done)
            }
            (_, Input::Enter | Input::Cancel) => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
}
fn key(block: &str) -> (String, String) {
    ("BLOCK_RECORD".into(), block.to_uppercase())
}
fn catalog(d: &Drawing) -> Vec<Part> {
    let mut items = BTreeMap::new();
    for e in d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).filter_map(|e| parts::of(e)) {
        items.insert(e.id.clone(), e);
    }
    for b in d.blocks.values() {
        if let Some(e) = d.foreign.records.get(&key(&b.name)).and_then(|extra| parts::read(&extra.xdata)) {
            items.insert(e.id.clone(), e);
        }
    }
    items.into_values().collect()
}
fn drawings(s: &Session) -> Result<Vec<(String, Drawing)>> {
    let mut out = Vec::new();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(project) = &s.project {
        let paths = crate::project::catalog_paths(project).map_err(|e| bad("partcatalog", e))?;
        for path in paths {
            if s.docs.iter().any(|st| st.path.as_ref().is_some_and(|p| std::fs::canonicalize(p).ok() == Some(path.clone()))) {
                continue;
            }
            crate::file_access::check_read(&path).map_err(|e| bad("partcatalog", e))?;
            let bytes = crate::capped_read::read_capped(&path, super::file::MAX_DRAWING_BYTES).map_err(|e| bad("partcatalog", e.to_string()))?;
            let name = path.to_str().ok_or_else(|| bad("partcatalog", "Invalid drawing path"))?;
            let io = super::file::io().ok_or_else(|| bad("partcatalog", "Drawing reader unavailable"))?;
            let d = (io.read)(&bytes, name).map_err(|e| bad("partcatalog", format!("{name}: {e}")))?;
            out.push((path.strip_prefix(&project.root).unwrap_or(&path).display().to_string(), d));
        }
    }
    for st in &s.docs {
        #[cfg(not(target_arch = "wasm32"))]
        let include = s.project.as_ref().is_none_or(|p| {
            st.uid == s.state().map(|v| v.uid).unwrap_or(0)
                || st.path.as_ref().is_some_and(|path| std::fs::canonicalize(path).is_ok_and(|path| path.starts_with(&p.root)))
        });
        #[cfg(target_arch = "wasm32")]
        let include = true;
        if include {
            out.push((st.title.clone(), (*st.doc).clone()));
        }
    }
    Ok(out)
}
fn find(s: &Session, p: &Value) -> Result<Part> {
    let id = str_param(p, "id").ok_or_else(|| bad("parts", "Part ID is required"))?;
    catalog(s.doc()?).into_iter().find(|e| e.id == id).ok_or_else(|| bad("parts", "Part not found in this drawing"))
}
fn text(p: &Value) -> Result<(String, BTreeMap<String, String>)> {
    let name = str_param(p, "name").unwrap_or("").trim().to_string();
    if name.is_empty() || name.len() > 255 {
        return Err(bad("parts", "Part name must contain 1 to 255 bytes"));
    }
    let metadata: BTreeMap<String, String> = serde_json::from_value(p.get("metadata").cloned().unwrap_or(json!({})))
        .map_err(|_| bad("parts", "Metadata must contain text keys and values"))?;
    if metadata.len() > 32 || metadata.iter().any(|(k, v)| k.trim().is_empty() || k != k.trim() || k.len() > 80 || v.len() > 255) {
        return Err(bad("parts", "Use up to 32 metadata fields, with nonempty trimmed keys up to 80 bytes and values up to 255 bytes"));
    }
    Ok((name, metadata))
}
fn save(d: &mut Drawing, e: &Part) -> Result<()> {
    let tags = &mut Arc::make_mut(&mut d.foreign).records.entry(key(&e.block)).or_default().xdata;
    parts::write(tags, Some(e)).map_err(|err| bad("parts", err.to_string()))?;
    let handles: Vec<_> = d
        .model
        .iter()
        .chain(d.layouts.iter().flat_map(|l| l.entities.iter()))
        .filter(|entity| parts::of(entity).is_some_and(|old| old.id == e.id))
        .map(|entity| entity.handle)
        .collect();
    let mut xdata = Vec::new();
    parts::write(&mut xdata, Some(e)).map_err(|err| bad("parts", err.to_string()))?;
    for h in handles {
        d.modify_entity(h, |entity| {
            let _ = parts::write(&mut entity.common.xdata, None);
            entity.common.xdata.extend(xdata.clone());
        })?;
    }
    Ok(())
}
fn create(s: &mut Session, p: &Value) -> Result<Value> {
    let (name, metadata) = text(p)?;
    let block = str_param(p, "block").ok_or_else(|| bad("createpart", "Select a block"))?;
    let b = s.doc()?.block(block).ok_or_else(|| bad("createpart", "Block not found"))?;
    if b.anonymous || b.xref_path.is_some() || b.name.starts_with('*') {
        return Err(bad("createpart", "Select a local named block"));
    }
    let mut definition = (**b).clone();
    let source_block = b.name.clone();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| bad("parts", e.to_string()))?.as_nanos();
    let id = format!("eq-{:x}-{nanos:x}", std::process::id());
    let block = format!("__mccad_{id}");
    definition.name = block.clone();
    let e = Part { id, name, block, source_block, metadata };
    let mut tags = Vec::new();
    parts::write(&mut tags, Some(&e)).map_err(|err| bad("parts", err.to_string()))?;
    s.doc_mut()?.blocks.insert(e.block.clone(), Arc::new(definition));
    save(s.doc_mut()?, &e)?;
    Ok(json!({"parts":e}))
}
fn project_selected(s: &Session) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        s.project.is_some()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = s;
        false
    }
}
fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let mut items: BTreeMap<String, Value> = BTreeMap::new();
    for (name, d) in drawings(s)? {
        for part in catalog(&d) {
            let count = d
                .model
                .iter()
                .chain(d.layouts.iter().flat_map(|l| l.entities.iter()))
                .filter(|e| parts::of(e).is_some_and(|p| p.id == part.id))
                .count();
            let item = items.entry(part.id.clone()).or_insert_with(|| json!({"parts":part,"drawings":[]}));
            item["drawings"].as_array_mut().ok_or_else(|| bad("partcatalog", "Invalid usage record"))?.push(json!({"name":name,"count":count}));
        }
    }
    Ok(
        json!({"items":items.into_values().collect::<Vec<_>>(),"referenceScope":if project_selected(s){"Project drawings (open drawings include unsaved changes)"}else{"Open drawings; choose a project to count saved drawings"}}),
    )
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
        .filter(|entity| parts::of(entity).is_some_and(|v| v.id == e.id))
        .map(|entity| entity.handle)
        .collect();
    for h in handles {
        d.modify_entity(h, |entity| {
            let _ = parts::write(&mut entity.common.xdata, None);
        })?;
    }
    if let Some(extra) = Arc::make_mut(&mut d.foreign).records.get_mut(&key(&e.block)) {
        parts::write(&mut extra.xdata, None).map_err(|err| bad("parts", err.to_string()))?;
    }
    Ok(json!({"deleted":e.id,"placedBlocksRetained":true}))
}
fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let id = str_param(p, "id").unwrap_or_default();
    if find(s, p).is_err() {
        let source = drawings(s)?
            .into_iter()
            .find_map(|(_, d)| catalog(&d).into_iter().find(|e| e.id == id).map(|e| (e, d)))
            .ok_or_else(|| bad("parts.insert", "Part not found"))?;
        // Refuse conflicting nested definitions rather than silently changing geometry.
        for (name, b) in &source.1.blocks {
            if let Some(existing) = s.doc()?.block(name)
                && existing.as_ref() != b.as_ref()
            {
                return Err(bad("parts.insert", format!("Block {name} conflicts with the source drawing")));
            }
        }
        for (name, b) in source.1.blocks {
            s.doc_mut()?.blocks.entry(name).or_insert(b);
        }
        save(s.doc_mut()?, &source.0)?;
    }
    let e = find(s, p)?;
    let value = super::blocks::run_insert(s, &json!({"name":e.block,"at":p.get("at").cloned().unwrap_or(json!([0,0]))}))?;
    let h = Handle::parse_hex(value["handle"].as_str().or_else(|| value["insert"].as_str()).unwrap_or(""))
        .ok_or_else(|| bad("parts.insert", "Block insertion failed"))?;
    let mut tags = Vec::new();
    parts::write(&mut tags, Some(&e)).map_err(|err| bad("parts", err.to_string()))?;
    s.doc_mut()?.modify_entity(h, |entity| entity.common.xdata.extend(tags))?;
    Ok(json!({"handle":h.hex()}))
}

fn preview(s: &mut Session, p: &Value) -> Result<Value> {
    let id = str_param(p, "id").unwrap_or_default();
    let (_, d) =
        drawings(s)?.into_iter().find(|(_, d)| catalog(d).iter().any(|e| e.id == id)).ok_or_else(|| bad("parts.preview", "Part not found"))?;
    let io = super::file::io().ok_or_else(|| bad("parts.preview", "Drawing writer unavailable"))?;
    let bytes = (io.write)(&d, "preview.dxf").map_err(|e| bad("parts.preview", e))?;
    Ok(json!({"bytes":bytes}))
}
