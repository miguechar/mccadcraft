import {fileURLToPath} from "node:url";
import {migrate} from "drizzle-orm/node-postgres/migrator";
import {connectDatabase} from "./database.js";
const {db,pool}=connectDatabase();try{await migrate(db,{migrationsFolder:fileURLToPath(new URL("../drizzle",import.meta.url))});}finally{await pool.end();}
