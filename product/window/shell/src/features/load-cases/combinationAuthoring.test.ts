// The combination editor’s operand rules on invented native records.
import {describe,it} from "node:test";
import assert from "node:assert/strict";
import {combinationOperandRefusal, moveTerm, resolveReference, termPayload, termsDraftProblem} from "./combinationAuthoring.js";
import {cases, combo, term} from "./trial.js";
import {encode} from "../entry/encoding.js";

function model() {
  return [...cases("A","B","S"),combo("D"),combo("E"),combo("F","srss"),
    term("d1","D","E",1),term("d2","D","A",-1),term("e1","E","F",1),term("f1","F","B",1)];
}

describe("combination operand rules",()=>{
  it("resolves each reference to its record kind",()=>{
    assert.equal(resolveReference(model(),"S").kind,"load_case");
    assert.equal(resolveReference(model(),"E").kind,"combination");
    assert.equal(resolveReference(model(),"Z").kind,"unknown");
  });
  it("follows the native term graph to identify cycles",()=>{
    assert.match(combinationOperandRefusal(model(),"F","D")!,/D → E → F → D/);
    assert.equal(combinationOperandRefusal(model(),"S","E"),null);
    assert.match(combinationOperandRefusal(model(),"F","F")!,/self-reference/);
  });
  it("checks each term and writes the selected factor, never an implicit zero",()=>{
    assert.equal(termsDraftProblem(model(),[],"N"),"Add at least one term.");
    assert.equal(termsDraftProblem(model(),[{kind:"load_case",ref:"S",factor:"1"},{kind:"combination",ref:"D",factor:"2"}],"N"),null);
    assert.equal(termsDraftProblem(model(),[{kind:"combination",ref:"A",factor:"1"}],"N"),"term 1: A is not a combination of this model");
    assert.equal(termsDraftProblem(model(),[{kind:"load_case",ref:"A",factor:"1e"}],"N"),"term 1: enter a finite factor");
    assert.throws(()=>termPayload("N",{kind:"load_case",ref:"A",factor:""}));
    assert.equal(encode(termPayload("N",{kind:"combination",ref:"D",factor:"-9007199254740993"})),
      '{"combination":"N","operand":"D","factor":{"value":-9007199254740993,"unit":"1"}}');
  });
  it("moves a term within the list and leaves out-of-range moves unchanged",()=>{
    assert.deepEqual(moveTerm(["a","b","c"],2,-1),["a","c","b"]);
    assert.deepEqual(moveTerm(["a","b","c"],0,-1),["a","b","c"]);
    assert.deepEqual(moveTerm(["a","b","c"],2,1),["a","b","c"]);
  });
});
