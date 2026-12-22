"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");
require("./reactions.js");

test("sapphires transmit along edges only in the experimental set",()=>{
    const rows=["oooogo","@ssgoo","oooooo"];
    for(const conductive of [false,true]) {
        const s=G.create(0,0,{rows,limit:1,conductive});
        const hit=G.target(s).hit;
        assert.deepEqual(hit,conductive?[7,8,9,10,11]:[7,8]);
        G.input(s,"a");
        assert.equal(s.board[4],"g");
        assert.equal(s.left,0);
        G.input(s,"b");
        assert.deepEqual(G.target(s).hit,hit);
    }
});

test("amethyst redirects a beam, stops its straight continuation and cannot loop",()=>{
    const s=G.create(2,0,{rows:["oooooo","oa@gao","oooooo","oaooao","oooooo"],limit:1});
    const {hit}=G.target(s);
    assert.deepEqual(hit,[9,10,16,22,21,20,19,13,7]);
    G.input(s,"a");
    assert.ok(hit.every(i=>s.board[i]==="."));
    assert.equal(s.board[11],"o");
    assert.equal(G.count(s),0);
});

test("topaz fans forward while aquamarine splits sideways",()=>{
    const cross=(tile,vertical)=>{
        const rows=["ooooo","oo"+(vertical?"@":"o")+"oo","o"+(vertical?"o":"@")+tile+"oo","ooooo","ooooo"];
        const s=G.create(0,0,{rows,limit:1});
        if(vertical) G.input(s,"down");
        return G.target(s).hit.sort((a,b)=>a-b);
    };
    assert.deepEqual(cross("t",false),[4,8,12,13,14,18,24]);
    assert.deepEqual(cross("w",false),[2,7,12,17,22]);
    assert.deepEqual(cross("t",true),[12,16,17,18,20,22,24]);
    assert.deepEqual(cross("w",true),[10,11,12,13,14]);
});

test("a diagonal quartz hit rotates the topaz fan without firing back",()=>{
    const s=G.create(0,0,{rows:["ooooo","@qooo","ootoo","ooooo","ooo#o"],limit:2});
    const {hit}=G.target(s);
    // Southeast from topaz, with east and south as its two outer rays.
    assert.deepEqual(hit.sort((a,b)=>a-b),[0,2,6,10,12,13,14,17,18,22,24]);
});

test("aquamarine redirects an incoming beam and stops at bedrock",()=>{
    const s=G.create(0,0,{rows:["ooooo","oo#oo","@gwoo","ooooo","ooooo"],limit:1});
    assert.deepEqual(G.target(s).hit,[11,12,17,22]);
});

test("quartz diagonals respect edges and bedrock, amethyst turns a diagonal clockwise",()=>{
    const s=G.create(0,0,{rows:["ooooo","o#oao","o@qoo","ooooo","ooooo"],limit:1});
    assert.deepEqual(G.target(s).hit,[12,8,18,24,16,20,14]);
});

for(const b of globalThis.CorewardReactions.filter(b=>/[tqw]/.test(b.gems))) {
    test(b.name+" previews every cleared tile, undoes and replays to the exit",()=>{
        const s=G.create(b.mode,0,b);
        for(const step of b.route) {
            const {pos,left}=s;
            G.input(s,({U:"up",R:"right",D:"down",L:"left"})[step]);
            if(s.pos!==pos) continue;
            const before=s.board.slice(), {hit,i,cost}=G.target(s);
            const expected=before.slice();
            for(const j of [i,...hit]) expected[j]=".";
            assert.equal(new Set(hit).size,hit.length);
            G.input(s,"a");
            assert.deepEqual(s.board,expected);
            assert.equal(s.left,left-cost);
            G.input(s,"b");
            assert.deepEqual(s.board,before);
            assert.equal(s.pos,pos);
            assert.equal(s.left,left);
            assert.deepEqual(G.target(s).hit,hit);
            G.input(s,"a");
        }
        assert.ok(s.won);
        assert.equal(s.left,0);
    });
}

test("lab gems cost two directly, refuse underfunded cuts and chain for free",()=>{
    for(const tile of "tqw") {
        const direct=G.create(0,0,{rows:["@"+tile+">"],limit:1});
        assert.equal(G.target(direct).cost,2);
        G.input(direct,"a");
        assert.equal(direct.pos,0);
        assert.equal(direct.left,1);
        assert.equal(direct.history.length,0);
        assert.equal(G.count(direct),1);
        const relay=G.create(0,0,{rows:["@s"+tile+">"],limit:1,conductive:true});
        G.input(relay,"a");
        assert.equal(G.count(relay),0);
        assert.equal(relay.left,0);
    }
});

test("Prism relay clears the same gems for one less energy through sapphire",()=>{
    const board=globalThis.CorewardReactions.find(b=>b.name==="Prism relay");
    for(const [dir,left] of [["right",0],["up",1]]) {
        const s=G.create(board.mode,0,board);
        G.input(s,dir);
        G.input(s,"a");
        assert.equal(s.left,left);
        assert.equal(G.count(s),0);
        assert.equal(s.board[12],"d");
    }
});

// The start stays connected to the rig after each cut. Flood only reachable
// tunnels so sealed air pockets become accessible after breaking through.
function collectWins(s,remaining,wins,seen=new Set(),cuts=0) {
    const key=s.board.join("")+"/"+remaining+"/"+cuts;
    if(seen.has(key)) return;
    seen.add(key);
    const open=new Set([s.pos]);
    for(const pos of open) {
        if(s.board[pos]===">" && !G.count(s)) {
            wins.add(remaining+"/"+cuts);
            return;
        }
        for(const aim of [-s.width,1,s.width,-1]) {
            const i=G.next(pos,aim,s.width,s.height);
            if(i<0) continue;
            const tile=s.board[i];
            if(tile==="."||tile===">") {open.add(i);continue;}
            const price=G.terrain[tile][1];
            if(price>remaining) continue;
            const board=s.board.slice();
            board[i]=".";
            for(const j of G.target({...s,pos,aim}).hit) board[j]=".";
            collectWins({...s,board,pos:i},remaining-price,wins,seen,cuts+Number(!G.gem(tile)));
        }
    }
}

for(const b of globalThis.CorewardReactions) test(b.name+" requires its full energy budget",()=>{
    const s=G.create(b.mode,0,b);
    assert.deepEqual(new Set(s.board.filter(G.gem)),new Set(b.gems));
    assert.ok(b.rows.every(row=>row.length===s.width && !/[.#]/.test(row)));
    const wins=new Set();
    collectWins(s,b.limit-1,wins);
    assert.equal(wins.size,0);
});

require("./excavation.js");
for(const b of globalThis.CorewardDigging) test(b.name+" has a fixed number of direct terrain cuts",()=>{
    const s=G.create(b.mode,0,b);
    const wins=new Set();
    collectWins(s,b.limit,wins);
    assert.deepEqual([...wins],["0/"+b.cuts]);
});

test("air pockets change only solid terrain and walking through them costs nothing",()=>{
    for(const b of globalThis.CorewardDigging.filter(b=>b.comparison)) {
        const base=globalThis.CorewardDigging.find(level=>level.name===b.comparison);
        const original=base.rows.join("");
        const cells=b.rows.join("");
        assert.equal(cells.length,original.length);
        assert.ok(cells.includes("."));
        for(let i=0;i<cells.length;i++) {
            if(cells[i]===".") assert.ok("do+".includes(original[i]));
            else assert.equal(cells[i],original[i]);
        }
        const s=G.create(b.mode,0,b);
        let crossed=false;
        for(const step of b.route) {
            const {pos,left}=s, paid=s.history.length;
            G.input(s,({U:"up",R:"right",D:"down",L:"left"})[step]);
            if(s.pos===pos) G.input(s,"a");
            if(cells[s.pos]===".") {
                crossed=true;
                assert.equal(s.left,left);
                assert.equal(s.history.length,paid);
            }
        }
        assert.ok(crossed && s.won,b.name);
    }
});
