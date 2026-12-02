import test from "node:test";
import assert from "node:assert/strict";
import {validateDrawingName,validateProject} from "./src/projectValidation.js";
test("project drawings reject traversal and absolute paths",()=>{
 for(const name of ["/escape.dwg","../escape.dwg","a/../escape.dwg","C:/outside.dxf","a\\outside.dwg","file.txt",""]) assert.throws(()=>validateDrawingName(name));
 validateDrawingName("Hull/Deck 01.dwg");validateDrawingName("General.dxf");
 validateProject({projectId:"project-example",name:"Example"});assert.throws(()=>validateProject({projectId:"",name:"Example"}));
});

