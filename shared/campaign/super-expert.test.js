"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const G=require("./rules.js");
// Pass a generated JS file to check an offline batch before installing it.
if(process.argv[2]) {
    require(require("node:path").resolve(process.argv[2]));
    checkBoards(globalThis.CorewardSuperExpert,(i,n)=>(i+1)%4===0 || (n>1&&n<4&&i+1===n));
} else {
    require("./super-expert.js");
    require("./exact.js");
    checkBoards(globalThis.CorewardSuperExpert,()=>false);
    checkBoards(globalThis.CorewardExact,()=>true);
    require("./catalog.js");
    const campaign = globalThis.CorewardCatalog.bonus.filter(b => b.slot >= 49);
    assert.equal(campaign.length, 201);
    for (const board of campaign) {
        // Each generated mine features the latest gem in its own mix.
        const featured = [..."wqt"].find(g => board.gems.includes(g));
        checkBoard(board, featured, board.limit === board.minimum);
    }
}

function checkBoards(boards,isExact) {
    assert.ok(boards.length>=1&&boards.length<=30);
    assert.equal(new Set(boards.map(b=>b.rows.join("/"))).size,boards.length);
    for(const [index,board] of boards.entries()) {
        const featured="tqw"[Math.floor(index*3/boards.length)];
        checkBoard(board,featured,isExact(index,boards.length));
    }
}

// Count different crystals the player can afford to strike from the
// current tunnel network. Walking to another side of one gem counts once.
function options(s) {
    const open=new Set([s.pos]), hits=new Map();
    let directional=false;
    for(const pos of open) {
        for(const d of [-s.width,1,s.width,-1]) {
            const i=G.next(pos,d,s.width,s.height);
            if(i<0) continue;
            const tile=s.board[i];
            if(tile==="."||tile===">") open.add(i);
            if(!G.gem(tile)||G.terrain[tile][1]>s.left) continue;
            const impact=G.target({...s,pos,aim:d}).hit.sort((a,b)=>a-b).join(",");
            if(hits.has(i)&&hits.get(i)!==impact) directional=true;
            hits.set(i,impact);
        }
    }
    return {gems:hits.size,directional};
}

function replay(board,route,featured) {
    const s=G.create(board.mode,0,board);
    const cuts=[],strikes=new Set();
    let choices=0,angles=0,chained=false;
    for(const key of route) {
        const before=s.pos;
        G.input(s,({U:"up",R:"right",D:"down",L:"left"})[key]);
        if(s.pos!==before) continue;
        const {gems,directional}=options(s);
        if(gems>=2) choices++;
        if(directional) angles++;
        const {i,hit}=G.target(s);
        if(hit.some(j=>j!==i&&s.board[j]===featured)) chained=true;
        if(G.gem(s.board[i])) strikes.add(i);
        cuts.push(i);
        G.input(s,"a");
        assert.notEqual(s.pos,before);
    }
    assert.ok(s.won);
    return {cuts,strikes,choices,angles,chained,spent:board.limit-s.left};
}

function checkBoard(board,featured,exact) {
    test(board.name+" offers distinct drilling routes",()=>{
        const band="tqw".indexOf(featured);
        const tiles=board.rows.join("");
        assert.equal(board.gems,[..."srgatqw"].filter(g=>tiles.includes(g)).join(""));
        assert.ok([...("srga"+featured)].every(g=>board.gems.includes(g)));
        assert.ok(![..."tqw".slice(band+1)].some(g=>board.gems.includes(g)));
        assert.ok(!tiles.includes("#"));
        assert.equal(board.limit,board.minimum+(exact?0:1));
        const main=replay(board,board.route,featured);
        const alt=replay(board,board.alternate,featured);
        assert.equal(main.spent,board.minimum);
        if(exact) assert.equal(alt.spent,board.minimum);
        assert.ok(main.chained);
        assert.ok(main.choices>=3);
        assert.ok(main.angles>=2);
        assert.notEqual(main.cuts[0],alt.cuts[0]);
        // Reject a spare-energy detour followed by the same solution.
        assert.ok(main.cuts.some(i=>!alt.cuts.includes(i)));
        assert.ok(alt.cuts.some(i=>!main.cuts.includes(i)));
        // The seeded recipe also requires distinct gem strikes. The original
        // hand-selected collection allowed different terrain cuts alone.
        if(process.argv[2]||board.seed!==undefined) {
            assert.equal(board.choices,main.choices);
            assert.ok(main.cuts.length>=5);
            assert.ok([...main.strikes].some(i=>!alt.strikes.has(i)));
            assert.ok([...alt.strikes].some(i=>!main.strikes.has(i)));
        }
    });
}
