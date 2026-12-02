import {Pool} from "pg";
import {drizzle} from "drizzle-orm/node-postgres";
import * as schema from "./schema.js";
export function connectDatabase(){if(!process.env.DATABASE_URL)throw new Error("DATABASE_URL is required");const pool=new Pool({connectionString:process.env.DATABASE_URL});return {db:drizzle(pool,{schema}),pool};}
