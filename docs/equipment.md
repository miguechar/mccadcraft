# Equipment

Open **Equipment** in the main toolbar, then **Create Equipment** or **Equipment Manager**. The **Tools > Equipment** menu exposes the same commands.

Create Equipment lists the current drawing's named local blocks, using the same engine listing as the Blocks palette. Use Open Blocks Palette to import a library block first. Enter a name and optional custom text metadata. Either convert one selected block reference or enter the insertion coordinates to place a new one. Different equipment definitions can use the same source block; each keeps independent metadata and a private copy of the block definition.

Properties identifies these objects as **Equipment** and shows their name, source block and custom metadata. Equipment remains block-backed geometry, so existing rendering and transformation commands apply. The identity and metadata use standard DXF extended data; save the drawing to retain changes. Copies carry their equipment identity. Equipment Manager edits the selected definition and its placements in the current drawing. Local deletion removes that identity and retains the placed geometry as ordinary blocks. Drawing undo restores local equipment changes.

## Shared Postgres catalog

The shared equipment catalog uses the authenticated Postgres backend. Configure it and sign in through MCCAD as described in [backend setup](backend.md). Use Synchronize Current Drawing to publish definitions and reference counts, and Refresh Shared Catalog to list the account's synchronized equipment. The database stores metadata and block geometry; it does not scan closed drawing files. Save a drawing after assigning its persistent synchronization ID.

Reference counts describe the last synchronized state, including unsaved edits. Different accounts have separate equipment catalogs. Shared deletion keeps a tombstone to prevent stale snapshots from recreating a deleted record. Drawings drop deleted Equipment identities when they next refresh the shared catalog, retaining the geometry as ordinary blocks. Local deletion and metadata edits remain undoable. A Save As copy retains its synchronization ID, so it updates the same reference record in this version.

Network requests run in the background with timeouts and size limits. Missing configuration and authentication failures are reported. Shared operations are not undone by drawing undo. Existing local Equipment objects and metadata do not require a database connection to remain in their drawing files.

## Automation

`createequipment {block,name,metadata?,handle?,at?}`, `equipmentmanager {}`, `equipment.update {id,name,metadata}`, `equipment.delete {id}`, and `equipment.insert {id,at?}` expose the same local operations through registered engine commands and MCP/CLI. `equipment.drawing {}` assigns a persistent drawing ID; save afterward. `equipment.export {}` produces the catalog snapshot. Native `equipment.cloud {operation,args}` supports `list`, `sync` (args contains `snapshot`), `update` (args contains `equipment`) and `delete` (args contains `id`). Bare GUI create/manager invocations open their dialogs; parameterized calls execute directly.

## Validation

The engine tests cover Equipment properties, independent placements, editing, deletion, undo, validation and native drawing round trips. The UI test exercises opening/cancelling dialogs through accessible buttons in both themes. Backend validation tests run with `npm test` in `backend`. Live cloud authentication and synchronization require an operator-configured deployment and are not validated merely by these local tests.
