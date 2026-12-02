import test from "node:test";
import assert from "node:assert/strict";
import {validateSnapshot, validateEquipment} from "./src/validation.js";
const equipment = {id:"eq-test",name:"Supply Pump",block:"Pump",metadata:{Capacity:"20 L/s"}};
test("validates equipment and rejects blank, duplicate and oversized metadata snapshots", () => {
  validateEquipment(equipment);
  assert.throws(()=>validateEquipment({...equipment,metadata:{" ":"x"}}));
  assert.throws(()=>validateEquipment({...equipment,metadata:{Power:"x".repeat(256)}}));
  const item={equipment,block:{name:"Pump"},entities:[],drawings:[]};
  const snapshot={drawing:{id:"drawing-test",name:"Drawing"},items:[item]};
  validateSnapshot(snapshot);
  assert.throws(()=>validateSnapshot({...snapshot,items:[item,item]}));
  assert.throws(()=>validateSnapshot({...snapshot,drawing:{id:"",name:"Drawing"}}));
});
