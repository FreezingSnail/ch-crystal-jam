"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const vm=require("node:vm");

const catalogEnv={};
vm.createContext(catalogEnv);
vm.runInContext(fs.readFileSync(path.join(__dirname,"catalog.js"),"utf8"),catalogEnv);

function harness(){
    const calls=[];
    const primitive=name=>(...args)=>calls.push([name,...args]);
    const api={pixels:{fill(){}},p:primitive("p"),box:primitive("box"),disc:primitive("disc"),line:primitive("line"),text:primitive("text"),center:primitive("center"),gem:primitive("gem"),brackets:primitive("brackets"),sparkle:primitive("sparkle"),present(){}};
    const env={document:{getElementById:()=>({})},pixelScreen:()=>api,
        Puzzles:{SLIDE:3,CASCADE:4,gem:require("./rules").gem,count:s=>s.board.filter(v=>"srgatqw".includes(v)).length,mining:m=>m<3,
            viewport:()=>({x:0,y:0}),target:()=>({hit:[10,11],cost:1,name:"Chain"}),next:()=>-1,
            levels:[[{name:"Test"}]]},
        CorewardTiles:{crust:Array.from({length:12},()=>Array(20).fill(1)),frames:Array(12).fill("1".repeat(121)),first:{},turn:Array(16).fill(0)}};
    env.window=env;
    vm.createContext(env);
    vm.runInContext(fs.readFileSync(path.join(__dirname,"render.js"),"utf8"),env);
    const s={mode:0,level:0,width:9,height:8,board:Array(72).fill("d"),pos:9,aim:1,left:8,
        effects:[],falls:[],slide:null,message:"",won:false};
    s.board[10]="s";s.board[11]="s";s.board[71]=">";
    return {calls,draw:env.drawPuzzle,s};
}

test("aim ripple follows queue order and dims between beats",()=>{
    const {calls,draw,s}=harness();
    draw(s,null,0,0,0,false);
    let marks=calls.filter(c=>c[0]==="brackets"&&c[1]===28&&c[2]===33);
    assert.equal(marks.at(-1)[4],14);
    calls.length=0;
    draw(s,null,0,12,0,false);
    marks=calls.filter(c=>c[0]==="brackets"&&c[1]===28&&c[2]===33);
    assert.equal(marks.at(-1)[4],6);
});

test("idle rig bit spins for eight ticks then rests",()=>{
    const {calls,draw,s}=harness();
    const bitColor=t=>{
        calls.length=0;
        draw(s,null,0,t,20,false);
        return calls.filter(c=>c[0]==="p"&&c[1]===21&&c[2]===28).at(-1)?.[3];
    };
    const still=bitColor(0),turned=bitColor(2),rested=bitColor(8);
    assert.notEqual(turned,still);
    assert.equal(rested,still);
});

test("last-gem exit sparkle is visible for sixteen ticks and SOLVED enters over ten",()=>{
    const {calls,draw,s}=harness();
    draw(s,null,0,20,0,false);
    s.board[10]=".";s.board[11]=".";
    draw(s,null,0,21,0,false);
    calls.length=0;
    draw(s,null,0,36,0,false);
    assert.equal(calls.some(c=>c[0]==="sparkle"),true);
    calls.length=0;
    draw(s,null,0,37,0,false);
    assert.equal(calls.some(c=>c[0]==="sparkle"),false);
    s.won=true;
    calls.length=0;
    draw(s,null,0,38,0,false);
    assert.equal(calls.some(c=>c[0]==="box"&&c[1]===11&&c[3]===106),true);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),false);
    calls.length=0;
    draw(s,null,0,44,0,false);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),true);
});

test("low mining energy pulses red and gold while gems remain",()=>{
    const {calls,draw,s}=harness();
    s.left=1;
    draw(s,null,0,0,0,false);
    assert.equal(calls.find(c=>c[0]==="text"&&c[1]===3&&c[2]===3)[4],7);
    calls.length=0;
    draw(s,null,0,8,0,false);
    assert.equal(calls.find(c=>c[0]==="text"&&c[1]===3&&c[2]===3)[4],14);
    s.board[10]=s.board[11]=".";
    calls.length=0;
    draw(s,null,0,0,0,false);
    assert.equal(calls.find(c=>c[0]==="text"&&c[1]===3&&c[2]===3)[4],14);
    const expert=catalogEnv.CorewardCatalog.bonus.find(b=>b.slot===26);
    s.sample=expert;s.mode=expert.mode;s.width=expert.rows[0].length;s.height=expert.rows.length;
    s.board=expert.rows.join("").replace("@",".").split("");s.left=1;calls.length=0;
    draw(s,null,0,0,0,false);
    assert.equal(calls.find(c=>c[0]==="text"&&c[1]===3&&c[2]===3)[4],7);
});

test("rejected mining cut shakes the drill for six ticks",()=>{
    const plain=harness(), shaken=harness();
    plain.draw(plain.s,null,0,20,0,false);
    shaken.draw(shaken.s,null,0,20,0,false,{rejectAt:20});
    const pixels=calls=>calls.filter(c=>c[0]==="p").map(c=>c.slice(1,3));
    assert.notDeepEqual(pixels(shaken.calls),pixels(plain.calls));
    plain.calls.length=0; shaken.calls.length=0;
    plain.draw(plain.s,null,0,26,0,false);
    shaken.draw(shaken.s,null,0,26,0,false,{rejectAt:20});
    assert.deepEqual(pixels(shaken.calls),pixels(plain.calls));
});

test("undo glints restored gem cells only during the short render hint",()=>{
    const {calls,draw,s}=harness();
    const fx={undoAt:30,undoCells:[10]};
    draw(s,null,0,30,0,false,fx);
    assert.equal(calls.some(c=>c[0]==="sparkle"&&c[1]===28&&c[2]===33&&c[3]===15),true);
    calls.length=0;
    draw(s,null,0,36,0,false,fx);
    assert.equal(calls.some(c=>c[0]==="sparkle"&&c[1]===28&&c[2]===33),false);
});

test("green exit marker appears only when the unlocked exit is off-screen",()=>{
    const {calls,draw,s}=harness();
    s.board[10]=s.board[11]=".";
    draw(s,null,0,20,0,false);
    assert.equal(calls.some(c=>c[0]==="box"&&c[1]===116&&c[5]===5),false);
    s.width=12;s.height=8;s.board=Array(96).fill("d");s.board[11]=">";s.pos=0;
    calls.length=0;
    draw(s,null,0,21,0,false);
    assert.equal(calls.some(c=>c[0]==="box"&&c[1]===116&&c[2]===21&&c[3]===2&&c[4]===3&&c[5]===5),true);
    s.board[10]="s";calls.length=0;
    draw(s,null,0,22,0,false);
    assert.equal(calls.some(c=>c[0]==="box"&&c[1]===116&&c[5]===5),false);
});

test("perfect replaces solved for catalog optimal wins only",()=>{
    const {calls,draw,s}=harness();
    s.sample={minimum:3,limit:5};s.left=2;s.won=true;
    draw(s,null,0,20,10,false);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PERFECT"),true);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),false);
    s.left=1;calls.length=0;
    draw(s,null,0,21,10,false);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),true);
    const expert=catalogEnv.CorewardCatalog.bonus.find(b=>b.slot===26);
    assert.equal(expert.profile,"Expert");
    assert.equal(expert.minimum,undefined);
    s.sample=expert;s.left=expert.limit-9;calls.length=0;
    draw(s,null,0,22,10,false);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PERFECT"),true);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),false);
    s.sample={collection:"prototype",profile:"Expert",slot:26,limit:9};calls.length=0;
    draw(s,null,0,23,10,false);
    assert.equal(calls.some(c=>c[0]==="center"&&c[2]==="PUZZLE SOLVED"),true);
});


test("early HUD counts gems while Expert counts all cleared tiles",()=>{
    const {calls,draw,s}=harness();
    s.board[11]="d";
    for(const [slot, count] of [[3,"GEMS 1"], [25,"GEMS 1"], [26,"CLEAR 2"]]) {
        calls.length=0;
        s.sample={slot};
        draw(s,null,0,0,0,false);
        assert.ok(calls.find(c=>c[0]==="center" && c[1]===113)[2].endsWith(count));
    }
});
