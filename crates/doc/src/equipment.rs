//! Equipment identity carried by block references and block records as standard DXF XDATA.
use crate::{Entity, EntityKind, RawTag};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const APP: &str = "MCCAD_EQUIPMENT";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equipment {
    pub id: String,
    pub name: String,
    pub block: String,
    #[serde(default)]
    pub source_block: String,
    pub metadata: BTreeMap<String, String>,
}

pub fn read(tags: &[RawTag]) -> Option<Equipment> {
    let start = tags.iter().position(|t| t.code == 1001 && t.value == APP)? + 1;
    let mut text = String::new();
    for tag in tags[start..].iter().take_while(|t| t.code != 1001).filter(|t| t.code == 1000) {
        if text.len() + tag.value.len() > 12_000 {
            return None;
        }
        text.push_str(&tag.value);
    }
    serde_json::from_str(&text).ok()
}

pub fn write(tags: &mut Vec<RawTag>, equipment: Option<&Equipment>) -> Result<(), serde_json::Error> {
    let text = equipment.map(serde_json::to_string).transpose()?;
    if text.as_ref().is_some_and(|s| s.len() > 12_000) {
        return Err(<serde_json::Error as serde::ser::Error>::custom("Equipment metadata exceeds the drawing storage limit"));
    }
    let mut ours = false;
    tags.retain(|t| {
        if t.code == 1001 {
            ours = t.value == APP;
        }
        !ours
    });
    if let Some(text) = text {
        tags.push(RawTag { code: 1001, value: APP.into() });
        let mut chunk = String::new();
        for c in text.chars() {
            if chunk.len() + c.len_utf8() > 240 {
                tags.push(RawTag { code: 1000, value: std::mem::take(&mut chunk) });
            }
            chunk.push(c);
        }
        if !chunk.is_empty() {
            tags.push(RawTag { code: 1000, value: chunk });
        }
    }
    Ok(())
}

pub fn of(entity: &Entity) -> Option<Equipment> {
    if matches!(entity.kind, EntityKind::Insert(_)) { read(&entity.common.xdata) } else { None }
}

pub fn type_name(entity: &Entity) -> &'static str {
    if crate::parts::of(entity).is_some() {
        "Part"
    } else if of(entity).is_some() {
        "Equipment"
    } else {
        entity.kind.type_name()
    }
}
