import {existsSync} from "node:fs";
import {loadEnvFile} from "node:process";
if(existsSync(".env"))loadEnvFile(".env");
import {defineConfig} from "drizzle-kit";
export default defineConfig({dialect:"postgresql",schema:"./src/schema.js",out:"./drizzle",...(process.env.DATABASE_URL?{dbCredentials:{url:process.env.DATABASE_URL}}:{})});
