import { dispatch } from "./service.js";
export function createApp(db, auth) {
  return async (request) => {
    const url = new URL(request.url);
    if (url.pathname.startsWith("/api/auth/")) return auth.handler(request);
    if (url.pathname === "/health") return Response.json({ status: "ok" });
    if (request.method !== "POST" || !url.pathname.startsWith("/api/rpc/"))
      return new Response("Not found", { status: 404 });
    if (!request.headers.get("authorization")?.startsWith("Bearer "))
      return Response.json({ status: "error" }, { status: 401 });
    const session = await auth.api.getSession({ headers: request.headers });
    if (!session) return Response.json({ status: "error" }, { status: 401 });
    try {
      const path = url.pathname.slice("/api/rpc/".length).replace("/", ":");
      const args = await request.json();
      return Response.json({
        status: "success",
        value: await dispatch(db, session.user, path, args),
      });
    } catch {
      return Response.json(
        {
          status: "error",
          message:
            "Operation denied or invalid. Check project access and request data.",
        },
        { status: 400 },
      );
    }
  };
}
