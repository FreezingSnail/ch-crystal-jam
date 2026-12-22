"use strict";
const test=require("node:test"),assert=require("node:assert/strict");
const G=require("./rules.js");
require("./samples.js");
const keys={U:"up",R:"right",D:"down",L:"left"};
for(const sample of globalThis.CorewardSamples) test(sample.name+" matches the Rust proof",()=>{
    const create=()=>G.create(sample.mode,0,sample);
    const s=create();
    let offscreen=false;
    for(const step of sample.route) {
        const before=s.pos;
        G.input(s,keys[step]);
        if(s.pos===before) {
            const {hit}=G.target(s);
            const {x,y}=G.viewport(s);
            if(hit.some(i=>i%s.width<x||i%s.width>=x+9||Math.floor(i/s.width)<y||Math.floor(i/s.width)>=y+8)) offscreen=true;
            G.input(s,"a");
            for(const i of hit) assert.equal(s.board[i],".");
        }
        const {x,y}=G.viewport(s);
        assert.ok(s.pos%s.width>=x&&s.pos%s.width<x+9);
        assert.ok(Math.floor(s.pos/s.width)>=y&&Math.floor(s.pos/s.width)<y+8);
    }
    assert.equal(s.won,true);
    assert.equal(G.count(s),0);
    assert.equal(s.left,sample.limit-sample.minimum);
    if(sample.name==="Return vein") assert.ok(offscreen);
    G.input(s,"b");assert.equal(s.won,false);
    G.input(s,"start");assert.deepEqual(s,create());
});
