# MCCAD projects and MCNavigator

The MCCAD group in the desktop toolbar offers Choose Existing Project, Create Project, email/password sign-in/account controls and MCNavigator. The same features are available under Tools > MCCAD. No proprietary product code, wording or assets are included.

## Project workflow

1. Choose **MCCAD > Login** and sign in with your email and password. For a new account, enable **Create a new account**, provide your name, and choose **Create Account**. No project is needed to log in. The password is masked and never saved in project manifests or UI preferences. The app keeps its Better Auth session in memory. Sign Out clears it and requests server revocation.
2. After logging in, **Choose Existing Project** and **Create Project** become available. Choose Existing Project opens a native folder picker: select the folder containing `.mccad-project.json`. An ordinary folder is rejected. To start a project, choose Create Project, enter a name, and click **Choose Location and Create Project** to select its parent location. A new subfolder is created there; existing folders are never overwritten. Cancelling leaves the selected project unchanged. Both actions are disabled while signed out, and their commands reject unauthenticated requests.
3. Selecting or creating a project opens MCNavigator and registers the project with the backend. The signed-in account becomes the owner of a new project; an existing registered project requires ownership or explicit membership. Knowing a project ID alone grants no access. Register a new project's manifest before distributing it. Registration errors appear in the dialog; **Refresh Drawings** retries opening the project.
4. Open MCNavigator. It lists all DWG/DXF files found recursively in the local project folder and any additional drawings registered in Postgres backend. Refresh Drawings scans again. Remote-only entries clearly indicate when the file is not available locally. Symbolic links are skipped and resolved paths must remain inside the project root. Scans refuse projects larger than 10,000 drawings/folders rather than silently reporting an incomplete local list.
5. Choose a folder on the left. Every project includes Template and Models, with Electrical, Structure, Piping and HVAC under Models. Empty standard folders appear immediately and are created on disk when first used. **Create Folder** adds a subfolder and enters it. The table shows drawing filenames, titles and catalog creator names for the current folder. Click a local drawing once to preview its model geometry on the right.
6. Choose **Create New Drawing**, select an optional revision, add any named metadata fields, and enter a drawing title and filename relative to the current folder, such as `General.dwg` or `Deck/Plan.dxf`, then choose **Create**. Its parent folder must already exist. MCCADCraft writes a valid empty drawing in that folder and registers its filename and title with the project. Existing files are never overwritten. Refresh is automatic after successful creation. Open Drawing opens a local drawing using the app's existing background opening workflow.

Drag either divider to resize the three panes. The preview fits the remaining width. Use **Drawing Metadata** on a registered drawing to update its title, revision or fields.

7. Choose **Import Drawing** to copy an external DWG or DXF into the current folder under its original filename. An existing destination file prevents the import.
8. Select a drawing and choose **Delete Drawing**, then confirm. This removes the project file and its catalog entry. For catalog-only entries, confirmation removes the catalog entry.

Project selection does not close unrelated open drawings or discard unsaved changes. Recent project folder paths are stored in local preferences; they are not uploaded. A selected project must be chosen again after restarting. Project IDs and names, drawing relative names and account identifiers are stored in Postgres backend; absolute local folder paths and drawing file contents are not uploaded.

Postgres backend stores the project/drawing catalog and membership, while drawing geometry lives in your local/shared filesystem. This version does not provide cloud binary storage, file synchronization, collaborative editing, checkout/locking or a membership-management UI. Team members must use a shared folder (or another file-sync system) and have authorized membership configured in Postgres backend. Equipment retains its earlier account catalog; project-scoped equipment is not included in this change.

If the local drawing is written but Postgres backend registration fails, the app reports partial completion and retains the file. It appears on the next local scan. Register it later through `mccad.drawing.register` or the MCNavigator registration action. Project access is verified on each list/create/open operation; stale or expired sessions are rejected by Postgres backend. Sign in again when a session expires; refresh tokens and automatic renewal are not stored in this version.

## Backend and account setup

Follow [Postgres, Better Auth, and Drizzle](backend.md) to configure the backend and desktop API URL. Accounts now use email and password, with optional account creation from the sign-in dialog. Google OAuth and the previous deployment configuration are no longer used.

## Commands and checks

Registered commands expose project selection/status/registration, authentication begin/status/connect/signout, MCNavigator, and drawing create/open/registration. File operations honor the existing MCP automation roots in addition to the selected project boundary. Authentication results never return identity tokens, client secrets, PKCE verifiers or authorization codes.

Local checks cover manifest identity, nested drawing discovery, traversal refusal, no-overwrite drawing creation, unauthenticated access rejection, backend membership isolation and signed-out UI gating in both themes. Postgres backend end-to-end sign-in and project operations need a configured deployment and remain unverified until then.
