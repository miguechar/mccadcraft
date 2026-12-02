import { betterAuth } from "better-auth";
import { drizzleAdapter } from "better-auth/adapters/drizzle";
import { bearer } from "better-auth/plugins";
import * as schema from "./schema.js";
export function createAuth(db, { secret, baseURL }) {
  if (!secret || secret.length < 32)
    throw new Error("Configure BETTER_AUTH_SECRET with at least 32 characters");
  return betterAuth({
    secret,
    baseURL,
    advanced: { ipAddress: { ipAddressHeaders: ["x-mccad-client-ip"] } },
    database: drizzleAdapter(db, { provider: "pg", schema }),
    emailAndPassword: { enabled: true, minPasswordLength: 12 },
    plugins: [bearer()],
    rateLimit: { enabled: true, storage: "memory" },
  });
}
