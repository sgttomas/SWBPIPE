import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {Matrix4,Vector3} from "three";
import {fittingSymbols,supportSymbols,symbolGeometry,instancedSymbols} from "./symbols.js";
import {geometry} from "./geometry.js";
import {fixture} from "./fixture.test.js";

// Why: Distinctness alone still passes when a particular symbol loses a part or changes shape.
const shapes:[string,number,string][]=[
  ["bend",400,"d6b79f5d731d265f57688a6210e06973118ea4464446f71cd1ab56576770f41c"],
  ["tee",128,"4f4f9cf78c03b11b0c4832ed61a445a58390cb0de2ae591de45b19d79c957e13"],
  ["branch",128,"2f7521b2e5db4eb73a78557c89e1385f9e21e031a33b2c9953500184c0ca5686"],
  ["olet",128,"a782496d6907eaa8eaa36b7fd34f45ff7db34d6d057306e50b87468c4887c70e"],
  ["reducer",64,"8138569b52e06ca9993d38f472fead983ea2bb62a34549423881b11121388ded"],
  ["valve",512,"60155ad262e86622e113a945cad140d73aaf19ad579d5057819a7df2fe194dd2"],
  ["flange",192,"694165b076f5009cae31a552edf011904f6a4215896b3f0ffdc2030fcbe49a27"],
  ["expansion_joint",384,"2cef83aa5d794d98ac381628380857419beb3a8bdb48d8557702239a9296b8bf"],
  ["rigid",36,"caac5a3bf47dbe28bc154e99e3c92ce0f0dd6a0b9dc80c7a09185348b8d14649"],
  ["instrument",460,"34d85aeda8eb19fc42106540d8321e7c8f0b52505e703bf6a5a0d7ce249bb001"],
  ["cap",304,"58e5c0479b9cf48102c18f8390163528957ed426a68d1800365e296361852078"],
  ["unclassified",8,"675257548ea3fcbc1bab1a4e589cad3fb4253683395c171ac803a80b7c9ceaa0"],
  ["anchor",24,"542ff8cde8654fb1b65c5f5292cd641ffb114a4df568172a0b9f90c48a76e132"],
  ["guide",36,"746dacb8de0bec8837a185af485bd8b2cdcba7cbc4b76948807e23ff81c768b9"],
  ["line_stop",204,"51a87f3e95329755a18bb26b0cbcffcfc0e72e9a25ca5ec3996a1b40fac2ab8e"],
  ["rest",20,"9ea169a98478a570064996ed297e4ebc3cbaa13178288e3bb12cf434380b401e"],
  ["gap",100,"c134c0bac513e5044c6cb4c0c53507aa9b5331fea7c575fe98ce08929b35286b"],
  ["friction",152,"e4a698ca90957e483b03cfce0c69bac96a933b4c653488fdedfca9da485a879c"],
  ["linear_spring",580,"32adda027b8951f62d415dec4b06a91d1e394dd7ccf8c724cb7090f55d9c42c5"],
  ["variable_spring_hanger",1132,"7463ccb2e2fe4ae8753aed6550cd071c318a8bc1d9a279eb19f2cefa13f677ec"],
  ["spring_hanger",784,"11daeb721b0bc9b3c88737ee2322bbd4a295b12c6a893edb906af5027a6eba2c"],
  ["constant_effort_support",460,"b9fdb27128df8220bd9bc40d5a185fb39c84417e8d96326b4ec18d2cea591967"],
  ["snubber",164,"a062aef2c65bf6ca7acff626097dc9cc49e6786261267e0516d8fa6f54acee78"],
  ["undefined",68,"a99beb251af034baf426dd99ea05b95e5ac5723a3471cba43e857a7c133efc3a"],
];

test("each drawing symbol keeps the faces and local geometry of its design",()=>{
  const all={...fittingSymbols,...supportSymbols};
  assert.deepEqual(Object.keys(all).sort(),shapes.map(([kind])=>kind).sort());
  for(const [kind,triangles,reference] of shapes) {
    const mesh=symbolGeometry(all[kind]);
    try {
      const positions=mesh.getAttribute("position");
      assert.equal(positions.count,triangles*3,kind);
      const mm=Array.from(positions.array,value=>Math.round(value*1000));
      const digest=createHash("sha256").update(JSON.stringify(mm)).digest("hex");
      assert.equal(digest,reference,kind);
    } finally {mesh.dispose();}
  }
});

test("a sloping reducer points from its first end toward its second, even when both ends are negative",()=>{
  const nodes=new Map([["a",{x:-4,y:-5,z:-6}],["b",{x:-7,y:-3,z:-2}]]);
  const input=fixture(nodes,[{kind:"reducer",id:"r",nodes:{from_node:"a",to_node:"b"}}]);
  const [reducer]=instancedSymbols(geometry(input),nodes);
  assert.ok(reducer.instanceMatrix.version>0);
  assert.equal(reducer.userData.viewportPaletteRole,"componentRigid");
  const pose=new Matrix4();
  reducer.getMatrixAt(0,pose);
  const expected=new Vector3(-3,2,4).normalize();
  assert.ok(new Vector3(1,0,0).transformDirection(pose).distanceTo(expected)<1e-6);
  assert.deepEqual(new Vector3().setFromMatrixPosition(pose).toArray(),[-5.5,-4,-4]);
  reducer.geometry.dispose();
  for (const material of [reducer.material].flat()) material.dispose();
  reducer.dispose();
});
