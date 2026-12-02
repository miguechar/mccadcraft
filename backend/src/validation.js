const bytes = value => new TextEncoder().encode(value).length;
export function validateEquipment(e) {
  if (!e || typeof e.id !== "string" || !e.id || e.id.length > 128 || typeof e.block !== "string" || !e.block ||
      typeof e.name !== "string" || !e.name.trim() || bytes(e.name) > 255 ||
      !e.metadata || Array.isArray(e.metadata) || typeof e.metadata !== "object") throw new Error("Invalid equipment");
  const fields = Object.entries(e.metadata);
  if (fields.length > 32 || fields.some(([k,v]) => !k.trim() || k.trim() !== k || bytes(k) > 80 || typeof v !== "string" || bytes(v) > 255))
    throw new Error("Invalid equipment metadata");
}
export function validateSnapshot(s) {
  if (!s || !s.drawing || typeof s.drawing.id !== "string" || !s.drawing.id || s.drawing.id.length > 128 ||
      typeof s.drawing.name !== "string" || s.drawing.name.length > 255 || !Array.isArray(s.items) || s.items.length > 500 || JSON.stringify(s).length > 4_000_000)
    throw new Error("Invalid or oversized drawing snapshot");
  const ids = new Set();
  for (const item of s.items) {
    validateEquipment(item.equipment);
    if (ids.has(item.equipment.id) || !Array.isArray(item.entities) || item.entities.length > 50000 || !item.block || !Array.isArray(item.drawings) ||
        item.drawings.some(d => !Number.isInteger(d.count) || d.count < 0 || typeof d.name !== "string")) throw new Error("Invalid catalog item");
    ids.add(item.equipment.id);
  }
}
