import {createServer} from "node:http";
import {connectDatabase} from "./database.js";
import {createAuth} from "./auth.js";
import {createApp} from "./app.js";
const {db,pool}=connectDatabase();
const baseURL=process.env.BETTER_AUTH_URL;if(!baseURL)throw new Error("BETTER_AUTH_URL is required");
const app=createApp(db,createAuth(db,{secret:process.env.BETTER_AUTH_SECRET,baseURL}));
const server=createServer(async(req,res)=>{
 try{
  const chunks=[];let size=0;for await(const chunk of req){size+=chunk.length;if(size>4*1024*1024){res.writeHead(413).end();return;}chunks.push(chunk);}
  const headers=new Headers();for(const [key,value]of Object.entries(req.headers)){if(value!==undefined)headers.set(key,Array.isArray(value)?value.join(", "):value);}
  // Only the socket peer is trusted here. Do not accept arbitrary forwarded client IP headers.
  headers.set("x-mccad-client-ip",req.socket.remoteAddress || "unknown");
  const request=new Request(new URL(req.url,baseURL),{method:req.method,headers,...(!["GET","HEAD"].includes(req.method)?{body:Buffer.concat(chunks)}:{})});
  const response=await app(request);const responseHeaders=Object.fromEntries(response.headers);const cookies=response.headers.getSetCookie();if(cookies.length)responseHeaders["set-cookie"]=cookies;res.writeHead(response.status,responseHeaders);res.end(Buffer.from(await response.arrayBuffer()));
 }catch{res.writeHead(500).end("Request failed");}
});
server.requestTimeout=30000;server.headersTimeout=15000;
server.listen(Number(process.env.PORT||3000),process.env.HOST||"127.0.0.1",()=>console.log("MCCADCraft backend is listening"));
for(const signal of ["SIGINT","SIGTERM"])process.on(signal,()=>server.close(()=>pool.end().finally(()=>process.exit())));
