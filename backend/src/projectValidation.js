const bytes=s=>new TextEncoder().encode(s).length;
export function validateProject(p){if(!p||typeof p.projectId!=="string"||!p.projectId||p.projectId.length>128||typeof p.name!=="string"||!p.name.trim()||bytes(p.name)>120)throw new Error("Invalid project");}
export function validateDrawingName(name){
 if(typeof name!=="string"||!name||bytes(name)>240||/[\\:]/.test(name)||name.split("/").some(p=>!p||p==="."||p==="..")||!/[.](dwg|dxf)$/i.test(name))throw new Error("Invalid relative drawing name");
}
