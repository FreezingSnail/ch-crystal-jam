"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");

test("numeric offsets resolve against row width without wrapping",()=>{
    assert.equal(G.next(0, 4, 3, 3), -1); // No diagonal jumps.
    // Width 1 can only move vertically.
    assert.equal(G.next(0,-1,1,4),-1);
    assert.equal(G.next(1,-1,1,4),0);
    assert.equal(G.next(1,1,1,4),2);
    assert.equal(G.next(3,1,1,4),-1);
    // Width 2: horizontal moves stay on their row.
    assert.equal(G.next(2,-1,2,4),-1);
    assert.equal(G.next(3,1,2,4),-1);
    assert.equal(G.next(3,-1,2,4),2);
    assert.equal(G.next(2,1,2,4),3);
    assert.equal(G.next(2,-2,2,4),0);
    assert.equal(G.next(2,2,2,4),4);
    assert.equal(G.next(0,-2,2,4),-1);
    assert.equal(G.next(6,2,2,4),-1);
});

test("width1 ignores horizontal input and walks vertically for free",()=>{
    const s=G.create(0,0,{rows:["@",".","s",">"],limit:2});
    assert.equal(s.pos,0);
    const aim=s.aim;
    G.input(s,"right");
    assert.equal(s.pos,0);
    assert.equal(s.aim,aim);
    G.input(s,"left");
    assert.equal(s.pos,0);
    assert.equal(s.aim,aim);
    G.input(s,"up");
    assert.equal(s.pos,0);
    assert.equal(s.aim,-1);
    G.input(s,"right");
    assert.equal(s.pos,0);
    assert.equal(s.aim,-1);
    G.input(s,"down");
    assert.equal(s.pos,1);
    assert.equal(s.aim,1);
    assert.equal(s.left,2);
    assert.equal(s.history.length,0);
    G.input(s,"up");
    assert.equal(s.pos,0);
    assert.equal(s.aim,-1);
    G.input(s,"down");
    assert.equal(s.pos,1);
    assert.equal(s.aim,1);
    G.input(s,"a");
    assert.equal(s.left,1);
    assert.equal(s.history.length,1);
    assert.equal(s.board[2],".");
    assert.equal(s.pos,2);
    G.input(s,"down");
    assert.equal(s.pos,3);
    assert.equal(s.won,true);
    assert.equal(s.left,1);
});

test("width2 input stays within its row without wrapping",()=>{
    const s=G.create(0,0,{rows:["@.","..","s>"],limit:1});
    G.input(s,"right");
    assert.equal(s.pos,1);
    assert.equal(s.aim,1);
    G.input(s,"right");
    assert.equal(s.pos,1);
    G.input(s,"down");
    assert.equal(s.pos,3);
    assert.equal(s.aim,2);
    G.input(s,"left");
    assert.equal(s.pos,2);
    G.input(s,"left");
    assert.equal(s.pos,2);
    G.input(s,"up");
    assert.equal(s.pos,0);
    G.input(s,"up");
    assert.equal(s.pos,0);
    assert.equal(s.left,1);
    assert.equal(s.history.length,0);
});

test("width2 sapphire groups do not connect across row wrap",()=>{
    const direct=G.create(0,0,{rows:["@s","s>"],limit:1});
    G.input(direct,"right");
    assert.deepEqual(G.target(direct).hit,[1]);
});

test("width1 conductive sapphire relay and isolated sapphire",()=>{
    const rows=["@","s","g","s",">"];
    const live=G.create(0,0,{rows,limit:2,conductive:true});
    G.input(live,"down");
    assert.deepEqual(G.target(live).hit,[1,2,3]);
    G.input(live,"a");
    assert.equal(live.left,1);
    assert.deepEqual(live.effects.map(e=>e.i),[1,2,3]);
    assert.equal(live.board[1],".");
    assert.equal(live.board[2],".");
    assert.equal(live.board[3],".");

    const plain=G.create(0,0,{rows,limit:2,conductive:false});
    G.input(plain,"down");
    assert.deepEqual(G.target(plain).hit,[1]);
});

test("amethyst turns clockwise and preserves FIFO first-incoming direction on narrow rows",()=>{
    const s=G.create(0,0,{rows:[".s","ag","r.","@."],limit:2});
    G.input(s,"up");
    assert.equal(s.aim,-2);
    const preview=G.target(s);
    assert.equal(preview.i,4);
    assert.deepEqual(preview.hit,[4,2,3,1]);
    G.input(s,"a");
    assert.equal(s.left,1);
    assert.deepEqual(s.effects.map(e=>e.i),[4,2,3,1]);
    for(const i of [1,2,3,4]) assert.equal(s.board[i],".");
});

test("emerald rays stop at uncleared amethyst on narrow rows",()=>{
    const s=G.create(0,0,{rows:[".@",".g",".a",".s"],limit:2});
    G.input(s,"down");
    assert.equal(s.aim,2);
    const preview=G.target(s);
    assert.equal(preview.i,3);
    assert.deepEqual(preview.hit,[3,5]);
    G.input(s,"a");
    assert.equal(s.board[3],".");
    assert.equal(s.board[5],".");
    assert.equal(s.board[7],"s");
    assert.equal(s.left,1);
});

test("narrow bedrock stops walking, target and rays",()=>{
    const ray=G.create(0,0,{rows:["@","g","s","#","s"],limit:2});
    G.input(ray,"down");
    const preview=G.target(ray);
    assert.deepEqual(preview.hit,[1,2]);
    G.input(ray,"a");
    assert.equal(ray.board[2],".");
    assert.equal(ray.board[3],"#");
    assert.equal(ray.board[4],"s");

    const blocked=G.create(0,0,{rows:["@.","#s"],limit:1});
    G.input(blocked,"down");
    assert.equal(blocked.pos,0);
    assert.equal(G.target(blocked).name,"Bedrock");
    assert.equal(G.target(blocked).cost,Infinity);
    G.input(blocked,"a");
    assert.equal(blocked.message,"BEDROCK");
    assert.equal(blocked.left,1);
    assert.equal(blocked.history.length,0);
    assert.equal(blocked.pos,0);
});
