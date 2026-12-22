"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");
require("./expert.js");
require("./generated-expert.js");
require("./generated-progression.js");

// Walks through a connected tunnel are interchangeable. Count two strikes
// as the same choice when they excavate exactly the same cells.
function countPlans(s,cache) {
    const key=s.left+":"+s.board.join("");
    if(cache.has(key)) return cache.get(key);
    const open=new Set([s.pos]), outcomes=new Set();
    let total=0;
    for(const pos of open) {
        if(s.board[pos]===">" && !G.count(s)) {
            if(s.sample.profile==="Expert") assert.equal(s.left,0);
            return 1;
        }
        for(const aim of [-s.width,1,s.width,-1]) {
            const i=G.next(pos,aim,s.width,s.height);
            if(i<0) continue;
            const tile=s.board[i];
            if(tile==="."||tile===">") {open.add(i);continue;}
            const left=s.left-G.terrain[tile][1];
            if(left<0) continue;
            const board=s.board.slice();
            board[i]=".";
            if(G.gem(tile)) for(const j of G.target({...s,pos,aim}).hit) board[j]=".";
            const result=board.join("");
            if(outcomes.has(result)) continue;
            outcomes.add(result);
            total+=countPlans({...s,pos:i,board,left},cache);
        }
    }
    cache.set(key,total);
    return total;
}

const cases=[
    [5,"LRRRURUDLLLDDUUUUULDDLRDDDL"],
    [3,"LLUUURRRRRUDDULLLLLULRR"],
    [2,"DUULLURUURRRRRRDDDDL"],
    [1,"LUDDURRRURURULUURDDDDDLLLLLUUUUL"]
];
const keys={U:"up",R:"right",D:"down",L:"left"};
function step(s,c) {
    const start=s.pos;
    G.input(s,keys[c]);
    if(s.pos===start) G.input(s,"a");
    assert.notEqual(s.pos,start);
}

for(const b of [...globalThis.CorewardExpert,...globalThis.CorewardGeneratedExpert]) test(b.name+" has one winning opening and a near miss",()=>{
    const index=globalThis.CorewardExpert.indexOf(b);
    const [expected,miss]=cases[index] || [b.plans,b.miss];
    assert.ok(expected>=1 && expected<=5);
    assert.equal(b.limit,9);
    const actualGems=[...new Set(b.rows.join("").split("").filter(G.gem))].sort().join("");
    if(index>=0) assert.equal(actualGems,"agrs");
    else assert.equal(actualGems,[...new Set(b.gems)].sort().join(""));
    assert.ok(actualGems.length>=1&&actualGems.length<=4);
    assert.ok(b.rows.join("").includes("."));
    const cache=new Map();
    for(const c of Object.keys(keys)) {
        const s=G.create(b.mode,0,b);
        step(s,c);
        assert.equal(s.history.length,1);
        assert.equal(countPlans(s,cache),c===b.route[0]?expected:0,c);
    }
    const s=G.create(b.mode,0,b);
    assert.notEqual(miss[0],b.route[0]);
    for(const c of miss) step(s,c);
    assert.equal(s.left,0);
    assert.equal(G.count(s),1);
    assert.ok(s.history.length>=6);
});

const easySets=["sr","sg","sa","rg","ra","ga"];
const mediumSets=["srg","sra","sga","rga","srga","srga"];
const progression=globalThis.CorewardProgression;
assert.equal(progression.length,12);
for(const [items,limit,minEnergy,minCuts,minOpen] of [[progression.slice(0,6),6,4,3,3],[progression.slice(6),8,7,5,2]]) {
    const expectedSets=items.length===6&&limit===6?easySets:mediumSets;
    for(let n=0;n<items.length;n++) test(items[n].name+" satisfies its progression tier",()=>{
        const b=items[n];
        assert.equal(b.limit,limit);
        assert.equal(b.gems,expectedSets[n]);
        assert.deepEqual(new Set(b.rows.join("").split("").filter(G.gem)),new Set(b.gems));
        assert.equal(b.profile,limit===6?"Easy":"Medium");
        assert.equal(b.minimum,minEnergy);
        assert.ok(b.minCuts>=minCuts);
        const cache=new Map(); let plans=0, openings=0;
        for(const c of Object.keys(keys)) {
            const s=G.create(b.mode,0,b);step(s,c);
            const count=countPlans(s,cache);plans+=count;if(count)openings++;
        }
        assert.equal(plans,b.plans);
        assert.equal(openings,b.openings);
        assert.ok(openings>=minOpen);
        if(limit===8){assert.equal(openings,2);assert.ok(plans>=6&&plans<=150);}
        assert.ok(plans>0);
        const cheaper=G.create(b.mode,0,{...b,limit:b.minimum-1});
        const cheaperPlans=countPlans(cheaper,new Map());
        assert.equal(cheaperPlans,0);
        const win=G.create(b.mode,0,b);for(const c of b.route)step(win,c);
        assert.equal(G.count(win),0);
        assert.equal(win.won,true);
        assert.equal(win.left,b.limit-b.minimum);
    });
}

require("./generated-campaign.js");
const campaignMedium=globalThis.CorewardMedium;
const campaignHard=globalThis.CorewardHard;
assert.equal(campaignMedium.length,18);
assert.equal(campaignHard.length,16);
const composition=campaignHard.reduce((counts,b)=>{const n=new Set(b.gems).size;counts[n]=(counts[n]||0)+1;return counts;},{});
assert.deepEqual(composition,{1:2,2:6,3:5,4:3});
const pairSet=new Set(),tripleSet=new Set();
for(const b of campaignHard) {
    const actual=[...new Set(b.rows.join("").split("").filter(G.gem))].sort().join("");
    assert.equal(actual,[...new Set(b.gems)].sort().join(""),b.name);
    if(b.gems.length===2) pairSet.add([...b.gems].sort().join(""));
    if(b.gems.length===3) tripleSet.add([...b.gems].sort().join(""));
}
assert.deepEqual([...pairSet].sort(),["ag","ar","as","gr","gs","rs"]);
assert.deepEqual([...tripleSet].sort(),["agr","ags","ars","grs"]);
const allCampaign=[...campaignMedium,...campaignHard];
assert.equal(new Set(allCampaign.map(b=>b.name)).size,allCampaign.length);
assert.equal(new Set(allCampaign.map(b=>b.rows.join("\n"))).size,allCampaign.length);
for(const b of campaignHard) test(b.name+" matches the exact Expert oracle",()=>{
    assert.equal(b.profile,"Expert");
    assert.equal(b.limit,9);
    const cache=new Map();let plans=0,openings=0;
    for(const c of Object.keys(keys)) { const s=G.create(b.mode,0,b);step(s,c);const n=countPlans(s,cache);plans+=n;if(n)openings++; }
    assert.equal(plans,b.plans);
    assert.equal(openings,1);
    assert.equal(b.route.length>0,true);
    const win=G.create(b.mode,0,b);for(const c of b.route)step(win,c);assert.equal(win.won,true);
    const miss=G.create(b.mode,0,b);for(const c of b.miss)step(miss,c);assert.equal(G.count(miss),1);assert.equal(miss.left,0);assert.ok(miss.history.length>=6);
});
for(let group=0;group<3;group++) {
    const items=campaignMedium.slice(group*6,group*6+6);
    for(let n=0;n<items.length;n++) test(items[n].name+" matches its Medium campaign proof",()=>{
        const b=items[n];assert.equal(b.profile,"Medium");assert.equal(b.limit,8);
        assert.deepEqual(new Set(b.rows.join("").split("").filter(G.gem)),new Set(b.gems));
        const cache=new Map();let plans=0,openings=0;
        for(const c of Object.keys(keys)){const s=G.create(b.mode,0,b);step(s,c);const v=countPlans(s,cache);plans+=v;if(v)openings++;}
        assert.equal(plans,b.plans);assert.equal(openings,b.openings);assert.equal(openings,2);assert.ok(plans>=6&&plans<=150);
        const win=G.create(b.mode,0,b);for(const c of b.route)step(win,c);assert.equal(win.won,true);
    });
}
