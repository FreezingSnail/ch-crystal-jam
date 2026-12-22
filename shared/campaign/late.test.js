"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const vm=require("node:vm");
const G=require("./rules.js");

const fixturePath=path.join(__dirname,"../../CHCrystalJam/tools/puzzles/tests/data/late_master_30x30_seed_2026.json");
const DIRECTION_KEYS={U:"up",R:"right",D:"down",L:"left"};

function replay(candidate,route) {
    const state=G.create(0,0,{rows:candidate.rows,limit:candidate.limit,conductive:true,mode:0});
    for(const step of route) {
        const prev=state.pos;
        G.input(state,DIRECTION_KEYS[step]);
        if(state.pos===prev) {
            G.input(state,"a");
            assert.notEqual(state.pos,prev,"drill must move into the cut tile");
        }
    }
    return state;
}

test("seed-2026 30x30 late candidate routes replay in the browser rules",()=>{
    const bundle=JSON.parse(fs.readFileSync(fixturePath,"utf8"));
    assert.equal(bundle.format,"coreward-late-candidates");
    assert.equal(bundle.version,1);
    assert.equal(bundle.candidates.length,1);
    const candidate=bundle.candidates[0];
    assert.equal(candidate.campaign_level,80);
    assert.equal(candidate.rows.length,30);
    for(const row of candidate.rows) assert.equal(row.length,30);
    const tiles=candidate.rows.join("");
    for(const gem of "srgatqw") assert.ok(tiles.includes(gem),"missing gem "+gem);

    const minimum=candidate.analysis.minimum;
    assert.equal(minimum,86);
    assert.equal(candidate.primary.spend,minimum);

    const primary=replay(candidate,candidate.primary.route);
    assert.equal(primary.won,true);
    assert.equal(G.count(primary),0);
    const primarySpent=candidate.limit-primary.left;
    assert.equal(primarySpent,candidate.primary.spend);
    assert.equal(primarySpent,minimum);

    assert.ok(candidate.alternatives.length>0);
    for(const alternative of candidate.alternatives) {
        const state=replay(candidate,alternative.route);
        assert.equal(state.won,true);
        assert.equal(G.count(state),0);
        assert.equal(candidate.limit-state.left,alternative.spend);
    }

    assert.ok(candidate.recovery.length>0);
    for(const example of candidate.recovery) {
        const state=replay(candidate,example.route);
        assert.equal(state.won,true);
        assert.equal(G.count(state),0);
        assert.equal(candidate.limit-state.left,example.total_spend);
        assert.ok(candidate.limit-state.left<=candidate.limit);
    }
});

test("isolated 30x30 late sample shows a full preview and a full-map overview in the drill page",()=>{
    const bundle=JSON.parse(fs.readFileSync(fixturePath,"utf8"));
    const candidate=bundle.candidates[0];
    const isolatedSample={...candidate,mode:0,profile:"standard",gems:"srgatqw",
        minimum:candidate.analysis.minimum,route:candidate.primary.route,slot:42};

    const dir=path.join(__dirname,"../../CHCrystalJam/prototypes/drill");
    const html=fs.readFileSync(path.join(dir,"index.html"),"utf8");
    const ids={},events={},records=new Map();
    let now=0,frame,rgba;
    for(const [,id] of html.matchAll(/ id="([^"]+)"/g)) {
        assert.ok(!ids[id],"Duplicate "+id);
        ids[id]={};
    }
    for(const id of Object.keys(ids)) ids[id].appendChild=()=>{};
    const buttons=[];
    for(const [,key] of html.matchAll(/data-puzzle="([^"]+)"/g)) buttons.push({dataset:{puzzle:key},blur(){}});
    ids.puzzle.getBoundingClientRect=()=>({top:0,bottom:512});
    ids.puzzle.getContext=()=>({
        createImageData:()=>({data:new Uint8ClampedArray(65536)}),
        putImageData:image=>{rgba=image.data;}
    });
    ids["full-map"].blur=()=>{};

    const env={
        document:{
            getElementById:id=>ids[id],
            querySelectorAll:()=>buttons,
            createElement:tag=>({tag,dataset:{},blur(){},setAttribute(k,v){if(k==="data-profile")this.dataset.profile=v;}})
        },
        localStorage:{getItem:k=>records.get(k),setItem:(k,v)=>records.set(k,v)},
        performance:{now:()=>now},
        innerHeight:800,
        requestAnimationFrame:f=>{frame=f;},
        addEventListener:(k,f)=>{events[k]=f;}
    };
    env.window=env;
    vm.createContext(env);
    for(const [,src] of html.matchAll(/<script src="([^"]+)"/g)) {
        if(src==="../../../shared/campaign/catalog.js"||src==="../../../shared/campaign/main.js") continue;
        if(src.includes("/shared/campaign/")||src.endsWith("/pixels.js"))
            vm.runInContext(fs.readFileSync(path.join(dir,src),"utf8"),env);
    }
    env.CorewardCatalog={story:[isolatedSample],bonus:[]};
    vm.runInContext(fs.readFileSync(path.join(__dirname,"catalog-state.js"),"utf8"),env);
    vm.runInContext(fs.readFileSync(path.join(__dirname,"main.js"),"utf8"),env);

    const advance=()=>frame(now+=20);
    advance();

    assert.equal(ids["full-map"].hidden,false);
    assert.equal(ids["mine-view"].hidden,false);
    const preview=ids["mine-view"].innerHTML;
    assert.ok(preview.includes('viewBox="0 0 300 300"'));
    assert.equal(preview.split('width="9" height="9"').length-1,900);
    for(const color of ["#24cfff","#ff4860","#42db93","#c797ff","#ff922c","#ff88cc","#b7ffff","#fffbee"])
        assert.ok(preview.includes(color),"missing preview color "+color);
    assert.doesNotMatch(ids["puzzle-goal"].textContent,/\berror\b/i);
    assert.doesNotMatch(ids["puzzle-mode"].textContent,/\berror\b/i);

    const drillFrame=rgba.slice();
    ids["full-map"].onclick();
    advance();
    assert.equal(ids["full-map"].textContent,"Back to drill (M)");
    assert.notDeepEqual(rgba,drillFrame);
    assert.equal(rgba.length,65536);

    const background=[0,17,34];
    let painted=0,mapPainted=0;
    for(let y=0;y<128;y++) for(let x=0;x<128;x++) {
        const i=(y*128+x)*4;
        const bg=rgba[i]===background[0]&&rgba[i+1]===background[1]&&rgba[i+2]===background[2];
        if(!bg) {
            painted++;
            if(x>=19&&x<=108&&y>=19&&y<=108) mapPainted++;
        }
    }
    assert.ok(painted>3000,"expected more than 3000 painted pixels, got "+painted);
    assert.ok(mapPainted>0,"expected painted pixels inside the 90x90 overview footprint");

    events.keydown({key:"m",target:{matches:()=>false},preventDefault(){}});
    events.keyup({key:"m"});
    advance();
    assert.equal(ids["full-map"].textContent,"Full map (M)");
});
