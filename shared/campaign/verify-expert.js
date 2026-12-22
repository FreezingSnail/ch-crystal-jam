"use strict";
const path=require("node:path");
const assert=require("node:assert/strict");
const {execFileSync}=require("node:child_process");
const G=require("./rules.js");
require("./expert.js");
const tool=path.resolve(__dirname,"../../CHCrystalJam/tools/puzzles/target/release/examples/expert_check");
const directions={U:"up",R:"right",D:"down",L:"left"};

function replay(board,route,miss) {
    const state=G.create(board.mode,0,board);
    for(const c of route) {
        const previous=state.pos;
        G.input(state,directions[c]);
        if(state.pos===previous) G.input(state,"a");
        assert.notEqual(state.pos,previous,board.name+" "+route);
    }
    assert.equal(state.won,!miss,board.name+" "+route);
    assert.equal(state.left,0,board.name+" "+route);
    assert.equal(G.count(state),Number(miss),board.name+" "+route);
    if(miss) assert.ok(state.history.length>=6,board.name+" miss is too short");
    return state.history.length;
}

execFileSync("cargo",["build","--locked","--release","--example","expert_check"],{
    cwd:path.resolve(__dirname,"../../CHCrystalJam/tools/puzzles"),stdio:"inherit"
});
require(process.argv[2]?path.resolve(process.argv[2]):"./generated-expert.js");
const all=globalThis.CorewardExpert.concat(globalThis.CorewardGeneratedExpert);
function check(board,index,reference) {
    const output=execFileSync(tool,[],{input:board.rows.join("\n")+"\n",encoding:"utf8"});
    const proof=Object.fromEntries(output.trim().split("\n").map(line=>line.split("=")));
    const expected=reference?[5,3,2,1][index]:board.plans;
    assert.equal(Number(proof.plans),expected,board.name);
    assert.equal(Number(proof.openings),1,board.name);
    assert.equal(Number(proof.min_energy),9,board.name);
    assert.ok(Number(proof.min_cuts)>=7,board.name);
    assert.ok(replay(board,proof.route,false)>=7,board.name);
    replay(board,proof.miss,true);
    assert.notEqual(proof.route[0],proof.miss[0],board.name);
    if(!reference) {
        assert.equal(proof.route,board.route);
        assert.equal(proof.miss,board.miss);
    }
    console.log(board.name,proof.plans,"winning sequences");
}
all.forEach((board,index)=>check(board,index,index<4));
require("./generated-campaign.js");
for(const board of globalThis.CorewardHard) check(board,0,false);
