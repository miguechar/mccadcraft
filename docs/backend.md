# Postgres, Better Auth, and Drizzle

MCCADCraft now uses a Node.js backend backed by PostgreSQL. Better Auth handles email/password accounts and server-side sessions using its Drizzle adapter and bearer plugin. Drizzle ORM defines the schema, Drizzle Kit generates migrations, and Drizzle Studio is available as a local development tool. The desktop remains Rust/egui; the requested server stack is JavaScript.

## Configure a backend

Use Node.js 22.9 or newer and a dedicated PostgreSQL database. No deployment or existing database was modified by this change.

In `backend`, run `npm.cmd ci` on Windows (`npm ci` elsewhere). Supply these environment variables, or put them in an ignored `backend/.env` file:

- `DATABASE_URL`: the PostgreSQL connection URL. Use your database provider's verified TLS settings when connecting remotely.
- `BETTER_AUTH_SECRET`: a cryptographically random secret of at least 32 characters. Keep it private and stable across restarts. Enter it through private credential entry when an agent helps configure the service.
- `BETTER_AUTH_URL`: the public backend origin, such as the HTTPS origin of your deployment. For local development this can be `http://localhost:3000`.
- Optional `HOST` and `PORT`: the server defaults to `127.0.0.1:3000`. Use a TLS reverse proxy for a remote deployment.

Run `npm.cmd run db:migrate` to apply the checked-in SQL migration, then `npm.cmd run dev` (or `npm.cmd start`). Run migrations against a new dedicated database first; do not point this initial migration at an unrelated existing application's tables. No automatic schema push occurs on startup.

Drizzle configuration, migration and server commands read shell environment variables and load the ignored `.env` file when it exists.

## Desktop sign-in

Set `MCCADCRAFT_API_URL` in the environment used to launch the desktop app. Use the backend origin only, with no credentials, path or query. HTTPS is required except for localhost development.

Select a project through MCCAD, then sign in with email and password. Choose Create a new account to show the name field and register. Passwords must have at least 12 characters. Password input is masked, stays out of persisted preferences and command parameters, and is cleared after submission or closing the account window. Better Auth hashes passwords on the server; PostgreSQL credentials and the Better Auth secret never enter the desktop app.

The desktop holds a bearer session in memory, validates it through the backend, and uses it for project and equipment requests. Sign Out clears local state and revokes that server session. If the server cannot be reached during sign-out, the UI reports that local sign-out succeeded but remote revocation failed; that session then remains valid until expiry. Switching accounts clears the cached shared-equipment catalog.

For headless automation, `mccad.auth.begin` reads `MCCADCRAFT_EMAIL` and `MCCADCRAFT_PASSWORD` from the process environment, rather than taking a password in command JSON. Alternatively `mccad.auth.connect` accepts an already-issued Better Auth session through `MCCADCRAFT_SESSION_TOKEN`. Never use database credentials as a session token and never paste real credentials into chat.

Sign-up and sign-in are rate limited in memory per server process. The built-in server uses the socket peer IP, overriding untrusted forwarded headers. A reverse-proxy deployment must deliberately configure trusted client-IP forwarding and shared rate-limit storage before scaling across processes. Email verification and password-reset email delivery are not configured in this version; no UI claims those features are available. Add a mail provider and policy before enabling them.

## Drizzle Studio

Run `npm.cmd run studio` in `backend` with `DATABASE_URL` set. The script binds Studio to `127.0.0.1`; the developer can inspect the database using Studio. This task prepares that command but does not launch or operate the proprietary Studio interface. Studio is a developer tool, not embedded in the desktop product. Treat the database, password-hash tables and session tokens shown there as sensitive.

After editing `backend/src/schema.js`, run `npm.cmd run db:generate`, review the generated SQL, and apply it with `db:migrate`. The checked-in initial migration contains both Better Auth and CAD tables. Application-level uniqueness, foreign keys, project membership checks and account-scoped equipment queries are enforced. Equipment changes are transactional and serialized per account so a concurrent sync cannot resurrect deleted equipment.

## Previous backend

The previous backend package, functions, Google OAuth callback flow and environment variables have been removed from active code. Local project manifests, drawing geometry and Equipment XDATA remain unchanged. No remote deployment or data was deleted. If an old deployment contains real data, export it and explicitly map its former account identifiers to Better Auth user IDs before importing it into Postgres; this change does not guess ownership or silently copy live data.

## Validation

`npm.cmd test` runs real Better Auth handlers and Drizzle queries against an embedded PostgreSQL engine (PGlite), applying the checked-in migration. It tests sign-up, password sign-in, rejection of incorrect passwords, membership isolation, equipment ownership, deletion markers, hashed password storage and server session revocation. This is not a deployed Postgres smoke test. A deployed-service check still requires your database URL and backend configuration.
