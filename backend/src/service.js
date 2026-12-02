import { and, eq, or, sql } from "drizzle-orm";
import * as t from "./schema.js";
import { validateEquipment, validateSnapshot } from "./validation.js";
import { validateProject, validateDrawingName } from "./projectValidation.js";

const own = (table, user, id) => and(eq(table.owner, user), eq(table.id, id));

async function access(db, user, id) {
  const [p] = await db.select().from(t.projects).where(eq(t.projects.id, id));
  if (!p) throw new Error("Project not found");
  if (p.owner !== user) {
    const [m] = await db
      .select()
      .from(t.projectMembers)
      .where(
        and(
          eq(t.projectMembers.projectId, id),
          eq(t.projectMembers.userId, user),
        ),
      );
    if (!m) throw new Error("Project access denied");
  }
  return { projectId: p.id, name: p.name };
}
export async function dispatch(db, user, path, args) {
  if (!user?.id) throw new Error("Sign in required");
  const owner = user.id;
  if (path === "projects:identity") return { name: user.name };
  if (path === "projects:register") {
    validateProject(args);
    await db
      .insert(t.projects)
      .values({ id: args.projectId, name: args.name, owner })
      .onConflictDoNothing();
    return access(db, owner, args.projectId);
  }
  if (path === "projects:access") return access(db, owner, args.projectId);
  if (path === "projects:list") {
    const rows = await db
      .selectDistinct({ projectId: t.projects.id, name: t.projects.name })
      .from(t.projects)
      .leftJoin(t.projectMembers, eq(t.projectMembers.projectId, t.projects.id))
      .where(
        or(eq(t.projects.owner, owner), eq(t.projectMembers.userId, owner)),
      )
      .limit(1001);
    return { projects: rows.slice(0, 1000), truncated: rows.length > 1000 };
  }
  if (path === "projects:deleteDrawing") {
    await access(db, owner, args.projectId);
    validateDrawingName(args.name);
    await db.delete(t.projectDrawings).where(and(eq(t.projectDrawings.projectId, args.projectId), eq(t.projectDrawings.name, args.name)));
    return {name: args.name};
  }
  if (path === "projects:drawings" || path === "projects:addDrawing" || path === "projects:updateDrawing") {
    await access(db, owner, args.projectId);
    if (path !== "projects:drawings") {
      validateDrawingName(args.name);
      if (
        args.title != null &&
        (typeof args.title !== "string" || Buffer.byteLength(args.title) > 512)
      )
        throw new Error("Invalid drawing title");
      if (args.revision != null && (typeof args.revision !== "string" || Buffer.byteLength(args.revision)>64)) throw new Error("Invalid drawing revision");
      if (args.metadata != null && (typeof args.metadata !== "object" || Array.isArray(args.metadata) || Object.keys(args.metadata).length>32 ||
        Object.entries(args.metadata).some(([k,v])=>!k.trim() || Buffer.byteLength(k)>128 || typeof v !== "string" || Buffer.byteLength(v)>1024))) throw new Error("Invalid drawing metadata");
      if (path === "projects:updateDrawing") {
        const updated = await db.update(t.projectDrawings)
          .set({title: args.title, revision: args.revision, metadata: args.metadata})
          .where(and(eq(t.projectDrawings.projectId,args.projectId),eq(t.projectDrawings.name,args.name)))
          .returning({name:t.projectDrawings.name});
        if (!updated.length) throw new Error("Drawing is no longer registered");
        return updated[0];
      }
      await db
        .insert(t.projectDrawings)
        .values({
          projectId: args.projectId,
          name: args.name,
          title: args.title,
          revision: args.revision,
          metadata: args.metadata,
          createdBy: owner,
        })
        .onConflictDoNothing();
      return { name: args.name, projectId: args.projectId };
    }
    const rows = await db
      .select({
        name: t.projectDrawings.name,
        title: t.projectDrawings.title,
        revision: t.projectDrawings.revision,
        metadata: t.projectDrawings.metadata,
        creator: t.user.name,
      })
      .from(t.projectDrawings)
      .innerJoin(t.user, eq(t.user.id, t.projectDrawings.createdBy))
      .where(eq(t.projectDrawings.projectId, args.projectId))
      .orderBy(t.projectDrawings.name)
      .limit(10001);
    return { drawings: rows.slice(0, 10000), truncated: rows.length > 10000 };
  }
  if (
    ![
      "equipment:list",
      "equipment:sync",
      "equipment:update",
      "equipment:remove",
    ].includes(path)
  )
    throw new Error("Unknown operation");
  return db.transaction(async (tx) => {
    // Serialize catalog changes per account; a deleted ID cannot be resurrected by a concurrent sync.
    await tx.execute(sql`select pg_advisory_xact_lock(hashtext(${owner}))`);
    if (path === "equipment:list") {
      const rows = await tx
        .select()
        .from(t.equipment)
        .where(eq(t.equipment.owner, owner))
        .limit(1001);
      const drawings = await tx
        .select()
        .from(t.equipmentDrawings)
        .where(eq(t.equipmentDrawings.owner, owner))
        .limit(1001);
      const deleted = await tx
        .select()
        .from(t.deletedEquipment)
        .where(eq(t.deletedEquipment.owner, owner))
        .limit(1001);
      return {
        items: rows
          .slice(0, 1000)
          .map((r) => ({
            equipment: r.data,
            block: r.block,
            entities: r.entities,
            drawings: drawings
              .slice(0, 1000)
              .flatMap((d) =>
                d.references
                  .filter((ref) => ref.equipmentId === r.id)
                  .map((ref) => ({ id: d.id, name: d.name, count: ref.count })),
              ),
          })),
        deletedIds: deleted.slice(0, 1000).map((r) => r.id),
        truncated:
          rows.length > 1000 || drawings.length > 1000 || deleted.length > 1000,
      };
    }
    if (path === "equipment:sync") {
      const s = args.snapshot;
      validateSnapshot(s);
      for (const item of s.items) {
        const e = item.equipment;
        const [deleted] = await tx
          .select()
          .from(t.deletedEquipment)
          .where(own(t.deletedEquipment, owner, e.id));
        if (deleted)
          throw new Error("Refresh deleted equipment before synchronizing");
        const value = {
          owner,
          id: e.id,
          data: e,
          block: item.block,
          entities: item.entities,
        };
        await tx
          .insert(t.equipment)
          .values(value)
          .onConflictDoUpdate({
            target: [t.equipment.owner, t.equipment.id],
            set: { data: e, block: item.block, entities: item.entities },
          });
      }
      const references = s.items.flatMap((item) =>
        item.drawings
          .filter((d) => d.current)
          .map((d) => ({ equipmentId: item.equipment.id, count: d.count })),
      );
      await tx
        .insert(t.equipmentDrawings)
        .values({ owner, id: s.drawing.id, name: s.drawing.name, references })
        .onConflictDoUpdate({
          target: [t.equipmentDrawings.owner, t.equipmentDrawings.id],
          set: { name: s.drawing.name, references },
        });
      return { synchronized: s.items.length, drawingId: s.drawing.id };
    }
    if (path === "equipment:update") {
      const e = args.equipment;
      validateEquipment(e);
      const [old] = await tx
        .select()
        .from(t.equipment)
        .where(own(t.equipment, owner, e.id));
      if (!old || old.data.block !== e.block)
        throw new Error("Equipment not found or block identity changed");
      await tx
        .update(t.equipment)
        .set({ data: e })
        .where(own(t.equipment, owner, e.id));
      return { updated: e.id };
    }
    if (typeof args.id !== "string" || !args.id || args.id.length > 128)
      throw new Error("Invalid equipment ID");
    await tx.delete(t.equipment).where(own(t.equipment, owner, args.id));
    await tx
      .insert(t.deletedEquipment)
      .values({ owner, id: args.id })
      .onConflictDoNothing();
    const drawings = await tx
      .select()
      .from(t.equipmentDrawings)
      .where(eq(t.equipmentDrawings.owner, owner));
    for (const d of drawings) {
      await tx
        .update(t.equipmentDrawings)
        .set({
          references: d.references.filter((r) => r.equipmentId !== args.id),
        })
        .where(own(t.equipmentDrawings, owner, d.id));
    }
    return { deleted: args.id };
  });
}
