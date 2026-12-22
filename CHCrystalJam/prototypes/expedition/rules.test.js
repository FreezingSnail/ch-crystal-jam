"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");
const buttons={l:"left",r:"right",u:"up",d:"down",a:"a",b:"b",c:"select",p:"start"};
function play(s,script) {
    for(const k of script) G.input(s,buttons[k]);
}
test("a blue cut clears a connected vein and undo restores the payout and energy",()=>{
    const s=G.create();
    play(s,"alal");
    const before=G.pack(s);
    play(s,"a");
    assert.equal(s.bank[0],3);
    assert.equal(s.energy,5);
    assert.equal(G.cell(s,14)," ");
    assert.equal(G.cell(s,19),"s");
    play(s,"b");
    assert.deepEqual(G.pack(s),before);
});
test("red blast propagates to another pocket, breaking hard rock",()=>{
    const s=G.create();
    play(s,"raa");
    assert.equal(s.bank[1],2);
    assert.equal(G.cell(s,17)," ");
    assert.equal(G.cell(s,15)," ");
    assert.equal(s.energy,6);
});
test("re-entry retains excavations and position. A second pass pays nothing",()=>{
    const s=G.create();
    play(s,"alalaca");
    assert.equal(G.site(s).pos,3);
    assert.equal(s.energy,7);
    const bank=s.bank[0];
    play(s,"rrll");
    assert.equal(G.site(s).pos,3);
    assert.equal(s.energy,7);
    assert.equal(s.bank[0],bank);
    assert.equal(s.undo.length,0);
});
test("map and tool gates, equipment cost and mine tick",()=>{
    const s=G.create();
    assert.ok(G.lock(s,2));
    s.sites[0].layer=1;
    assert.ok(G.lock(s,0));
    s.bank[0]=3;
    play(s,"bab");
    assert.equal(G.capacity(s),11);
    assert.equal(s.bank[0],0);
    s.clock=3;
    play(s,"raa");
    assert.equal(s.bank[0],1);
    play(s,"b");
    assert.equal(s.bank[0],0);
    assert.equal(s.clock,3);
});
test("pause freezes inputs and save restores the active board",()=>{
    const s=G.create();
    play(s,"alalap");
    const snapshot=G.pack(s);
    assert.equal(snapshot.length,94);
    play(s,"alac");
    assert.deepEqual(G.pack(s),snapshot);
    assert.deepEqual(G.pack(G.unpack(snapshot)),snapshot);
});
test("energy, exit and board boundaries are enforced",()=>{
    const s=G.create();
    play(s,"a");
    G.site(s).pos=93;
    play(s,"da");
    assert.equal(s.message,"LIGHT ALL BEACONS");
    assert.equal(s.energy,7);
    assert.equal(G.next(10,1),-1);
    assert.equal(G.next(11,-1),-1);
    s.energy=0;
    play(s,"la");
    assert.equal(G.site(s).pos,93);
});
test("campaign is winnable using only device inputs, with a reload after every layer",()=>{
    let s=G.create();
    const routes=[
        "laladdalalarrrarrdraradacadadaradralllladadalada",
        "dalllalarrrrrrarararalllllddadadadadadacadada",
        "rarardrrallullldadadalalaluluadrdrrddddllladaurrrdarada",
        "ladalallarrrrarararralllllllldalddadadadarardrararada",
        "rararrarallllllalalaladaddrddalddadauurruraradararrrddraluullllddadacada"
    ];
    for(const [i,route] of routes.entries()) {
        const r=[0,1,0,1,2][i];
        while(s.region!==r) play(s,"r");
        assert.equal(G.lock(s,r),"");
        play(s,"a"+route);
        assert.equal(s.scene,i===4?"win":"cleared");
        s=G.unpack(G.pack(s));
    }
    assert.deepEqual(s.sites.map(a=>a.layer),[2,2,1]);
});

test("beacons grow the battery immediately, persist and can be undone",()=>{
    const s=G.create();
    play(s,"a");
    G.site(s).pos=22;
    play(s,"ra");
    assert.equal(G.capacity(s),8);
    assert.equal(s.energy,7);
    assert.equal(G.capacity(G.unpack(G.pack(s))),8);
    play(s,"b");
    assert.equal(G.capacity(s),7);
    play(s,"racra");
    assert.equal(s.energy,8);
});
test("choose a depth, inspect locks and replay without resetting deep progress",()=>{
    let s=G.create();
    play(s,"da");
    assert.equal(s.scene,"map");
    assert.equal(s.message,"CLEAR SHALLOWS FIRST");
    s.sites[0].layer=1;
    play(s,"a");
    assert.match(s.message,/RIDGE/);
    s.sites[1].layer=1;
    play(s,"aac");
    const deep=G.site(s).dug.slice();
    assert.ok(deep.some(Boolean));
    play(s,"ua");
    assert.ok(G.replay(s));
    const cap=G.capacity(s);
    G.site(s).pos=22;
    play(s,"ra");
    assert.equal(G.capacity(s),cap);
    s=G.unpack(G.pack(s));
    assert.equal(G.site(s).pos,23);
    assert.equal(G.cell(s,23)," ");
    play(s,"cda");
    assert.deepEqual(G.site(s).dug,deep);
    assert.equal(s.depth,1);
});
test("repeating a layer keeps the same mine rate, deep completion triples it",()=>{
    const s=G.create();
    s.sites[0].layer=s.sites[1].layer=1;
    for(const depth of [0,1]) {
        play(s,"a");
        assert.equal(s.depth,depth);
        const board=G.site(s);
        board.pos=93;
        for(let i=0;i<G.N;i++) if(G.cell(s,i)==="!") board.dug[i>>3]|=1<<(i&7);
        play(s,"daa");
        assert.equal(s.scene,"map");
        assert.equal(G.production(s,0),depth?3:1);
    }
    const bank=s.bank[0];
    s.clock=3;
    play(s,"raa");
    assert.equal(s.bank[0],bank+3);
});
test("an old save keeps its active deep excavation, wallet and gear",()=>{
    const legacy=new Uint8Array(64);
    legacy.set([1,0,1,5,22,2,1,0,9]);
    legacy.set([1,6,64],16);
    legacy.set([1,5],32);
    legacy.set([0,5],48);
    const s=G.unpack(legacy);
    assert.equal(s.depth,1);
    assert.equal(G.cell(s,6)," ");
    assert.equal(G.site(s).pos,6);
    assert.equal(s.bank[0],9);
    assert.equal(s.gear[0],1);
    assert.deepEqual(G.pack(G.unpack(G.pack(s))),G.pack(s));
});
