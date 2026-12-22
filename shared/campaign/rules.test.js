"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");
const keys={l:"left",r:"right",u:"up",d:"down",a:"a"};
function play(s,path) {
    for(const k of path) G.input(s,keys[k]);
}
function choose(s,i) {
    while(s.pos%G.W!==i%G.W) G.input(s,s.pos%G.W<i%G.W?"right":"left");
    while(s.pos!==i) G.input(s,s.pos<i?"down":"up");
    G.input(s,"a");
}
const solutions=[
    ["raradararrdddadaddrarar","ladaladddadadaraluuuuururrararadaulllldlddddddal","rauauaddlladalaruuaualalarrddrrradauluuurrrau"],
    ["raradadadrdrrradaddrr","dararadrdadauuullllaladdadaddrr","rauauurrraurruadllluallalauadrrrddrrrradadauuuuuur"],
    ["dadarararrrrdadadddrar","laladadauurrraradadadddddlal","rauauauarauauaddrrrruauaddldadadraluuuuruuurr"],
    ["radala","ualadaradala","radaraualauadarada"],
    [[39],[21,58],[38,64,66]]
];
for(const [m,levels] of G.levels.entries()) for(const [l,level] of levels.entries()) {
    test(level.name+" can be solved, fully undone and restarted",()=>{
        assert.equal(level.rows.length,G.H);
        for(const row of level.rows) assert.equal(row.length,G.W);
        const s=G.create(m,l), original=s.board.slice();
        if(m===G.CASCADE) for(const i of solutions[m][l]) choose(s,i);
        else play(s,solutions[m][l]);
        assert.equal(s.won,true);
        assert.equal(G.count(s),0);
        assert.ok(s.left>=0);
        while(s.history.length) G.input(s,"b");
        assert.deepEqual(s.board,original);
        assert.equal(s.won,false);
        assert.equal(s.left,level.limit);
        G.input(s,"start");
        assert.deepEqual(s,G.create(m,l));
    });
}
test("all excavation boards start full except for the rig and exit",()=>{
    for(const region of G.levels.slice(0,3)) for(const level of region) {
        const tiles=level.rows.join("");
        assert.equal(tiles.includes("."),false);
        assert.equal(tiles.split("@").length,2);
        assert.equal(tiles.split(">").length,2);
        for(const v of tiles) assert.ok(v==="@"||G.terrain[v]);
    }
});
test("material costs, refusal and free return",()=>{
    const s=G.create();
    play(s,"rara");
    assert.equal(s.left,10);
    assert.equal(G.target(s).cost,2);
    play(s,"a");
    assert.equal(s.left,8);
    play(s,"lll");
    assert.equal(s.left,8);
    s.left=2;
    s.board[9]="+";
    play(s,"da");
    assert.equal(s.left,2);
    assert.equal(s.pos,0);
    assert.equal(s.board[9],"+");
});
test("blue chains clear adjacent diamonds but not separate veins",()=>{
    const s=G.create();
    play(s,"raradar");
    const preview=G.target(s);
    assert.equal(preview.hit.length,6);
    G.input(s,"a");
    assert.equal(G.count(s),5);
    assert.deepEqual(s.effects.map(e=>e.i),preview.hit);
});
test("red blasts trigger neighbours without wrapping around edges",()=>{
    const s=G.create(1);
    s.board[1]="r"; s.board[0]="r"; s.board[2]="r";
    const last=s.board[8];
    play(s,"ra");
    assert.equal(s.board[3],".");
    assert.equal(s.board[8],last);
    assert.equal(s.left,7);
});
test("emerald beams use the direction of entry and stop at bedrock",()=>{
    const s=G.create(2);
    s.board[22]="#";
    play(s,"dadarara");
    assert.equal(s.board[21],".");
    assert.equal(s.board[22],"#");
    assert.equal(s.board[24],"g");
    const other=G.create(2);
    play(other,"raradada");
    assert.equal(other.board[65],".");
    assert.equal(other.board[24],"g");
});
test("a bad launch spends a slide and undo restores the starting place",()=>{
    const s=G.create(G.SLIDE);
    play(s,"da");
    assert.equal(s.pos,28);
    assert.equal(s.left,2);
    G.input(s,"b");
    assert.equal(s.pos,10);
    assert.equal(s.left,3);
});
test("removing the wrong group leaves an unsolved board until undo",()=>{
    const s=G.create(G.CASCADE);
    G.input(s,"a");
    assert.equal(s.won,false);
    assert.equal(s.left,0);
    G.input(s,"b");
    choose(s,39);
    assert.equal(s.won,true);
    assert.ok(s.effects.some(e=>e.delay>0));
});
