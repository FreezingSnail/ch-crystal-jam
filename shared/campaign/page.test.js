"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const vm=require("node:vm");

test("the Coreward page launches all three modes, selects a map node and records a win",()=>{
    const dir=path.join(__dirname,"../../CHCrystalJam/prototypes/drill");
    const html=fs.readFileSync(path.join(dir,"index.html"),"utf8");
    const ids={},events={},story=[],bonus=[],progression=[],expert=[],approved=[],digging=[],reactions=[],challenges=[],samples=[],levels=[],buttons=[],records=new Map();
    let now=0, frame, rgba;
    for(const [,id] of html.matchAll(/ id="([^"]+)"/g)) {
        assert.ok(!ids[id],"Duplicate "+id);
        ids[id]={};
    }
    for(const [,k] of html.matchAll(/data-puzzle="([^"]+)"/g)) buttons.push({dataset:{puzzle:k},blur(){}});
    ids.puzzle.getBoundingClientRect=()=>({top:0,bottom:512});
    ids.puzzle.getContext=()=>({
        createImageData:()=>({data:new Uint8ClampedArray(65536)}),
        putImageData:image=>{rgba=image.data;}
    });
    ids["expert-list"].appendChild=e=>expert.push(e);
    ids["progression-list"].appendChild=e=>progression.push(e);
    ids["story-list"].appendChild=e=>story.push(e);
    ids["bonus-list"].appendChild=e=>bonus.push(e);
    ids["approved-expert-list"].appendChild=e=>approved.push(e);
    ids["dig-list"].appendChild=e=>digging.push(e);
    const superExpert=[],exact=[];
    ids["exact-list"].appendChild=e=>exact.push(e);
    ids["super-expert-list"].appendChild=e=>superExpert.push(e);
    ids["reaction-list"].appendChild=e=>reactions.push(e);
    ids["challenge-list"].appendChild=e=>challenges.push(e);
    ids["sample-list"].appendChild=e=>samples.push(e);
    ids["puzzle-list"].appendChild=e=>{if(e.tag==="button") levels.push(e);};
    const env={
        document:{getElementById:id=>ids[id],querySelectorAll:()=>buttons,createElement:tag=>({tag,dataset:{},blur(){},setAttribute(k,v){if(k==="data-profile")this.dataset.profile=v;}})},
        localStorage:{getItem:k=>records.get(k),setItem:(k,v)=>records.set(k,v)},
        performance:{now:()=>now},innerHeight:800,requestAnimationFrame:f=>{frame=f;},
        addEventListener:(k,f)=>{events[k]=f;}
    };
    env.window=env;
    vm.createContext(env);
    for(const [,src] of html.matchAll(/<script src="([^"]+)"/g)) {
        if(src.includes("/shared/campaign/")||src.endsWith("/pixels.js"))
            vm.runInContext(fs.readFileSync(path.join(dir,src),"utf8"),env);
    }
    ids["full-map"].blur=()=>{};
    const advance=()=>frame(now+=20);
    function key(key) {
        events.keydown({key,target:{matches:()=>false},preventDefault(){}});
        events.keyup({key});
        advance();
    }
    assert.equal(levels.length,15);
    assert.equal(story.length,12);
    assert.equal(bonus.length,env.CorewardCatalog.bonus.length);
    assert.equal(samples.length,8);
    assert.equal(challenges.length,8);
    assert.equal(reactions.length,12);
    assert.equal(digging.length,12);
    assert.ok(expert.length>0 && expert.length<=30);
    assert.equal(expert.length,env.CorewardGeneratedExpert.length);
    assert.equal(approved.length,4);
    assert.equal(ids["puzzle-name"].textContent,env.CorewardCatalog.story[0].name);
    assert.equal(ids.hint.hidden,false);
    assert.equal(ids.proof.open,false);
    story[3].onclick();
    advance();
    assert.match(ids["drill-target"].textContent, /2 gems · clears 6 tiles/);
    key("ArrowUp");
    assert.match(ids["drill-target"].textContent, /7 gems · clears 19 tiles/);
    digging[1].onclick();
    key("ArrowRight");key("z");
    assert.match(ids["sample-metrics"].textContent,/Terrain cuts 1 \/ 2 · Gem strikes 0/);
    key("x");
    assert.match(ids["sample-metrics"].textContent,/Terrain cuts 0 \/ 2 · Gem strikes 0/);
    for(const [i,b] of samples.entries()){
        b.onclick();advance();
        assert.match(ids["mine-view"].innerHTML,/viewBox/);
        assert.equal(ids["puzzle-name"].textContent,env.CorewardSamples[i].name);
        assert.ok(new Set(new Uint32Array(rgba.buffer)).size<=16);
    }
    samples[0].onclick();
    for(const k of ["ArrowUp","z","ArrowUp","z","ArrowUp","z","ArrowLeft"]) key(k);
    assert.equal(records.get("coreward.review.2026.v1"),"1");
    assert.equal(records.get("coreward.puzzles.v2"),undefined);
    key("z");assert.equal(ids["puzzle-name"].textContent,"First light");
    key("c");key("c");assert.equal(ids["puzzle-name"].textContent,"First light");
    for(const button of levels) {
        button.onclick();advance();
        assert.ok(new Set(new Uint32Array(rgba.buffer)).size<=16);
        assert.ok(rgba.every(n=>n%17===0));
    }
    levels[0].onclick();
    assert.match(ids["drill-target"].textContent,/Dirt/);
    key("z"); key("z");
    assert.match(ids["drill-target"].textContent,/Stone/);
    key("c");key("ArrowRight");key("z");
    assert.equal(ids["puzzle-name"].textContent,"First spark");
    key("c");key("ArrowRight");key("ArrowRight");key("z");
    assert.equal(ids["puzzle-name"].textContent,"Bank shot");
    for(const k of ["z","ArrowDown","z","ArrowLeft","z"]) key(k);
    assert.equal(records.get("coreward.puzzles.v2"),"512");
    levels[12].onclick();
    buttons.find(b=>b.dataset.puzzle==="down").onclick();advance();
    key("z");
    for(let i=0;i<30;i++) advance();
    assert.equal(ids["puzzle-count"].textContent,"2 / 15 solved");
    key("Enter");
    assert.match(ids["puzzle-goal"].textContent,/Clear the board/);
    const arrows={D:"down",U:"up",R:"right",L:"left"};
    function playSet(levelSet,controls,nextLevelSet){
        for(const [i,sample] of levelSet.entries()) {
            controls[i].onclick();
            assert.equal(ids.proof.open,false);
            assert.equal(ids.hint.open,false);
            assert.equal(ids.hint.hidden,!sample.hint);
            assert.equal(ids["lesson-prompt"].hidden,!sample.lesson);
            if(sample.lesson) assert.equal(ids["lesson-prompt"].textContent,sample.lesson);
            ids.proof.open=true;
            ids.hint.open=true;
            const s=env.Puzzles.create(sample.mode,0,sample);
            const zoom=ids["full-map"];
            const fits=s.width<=env.Puzzles.W && s.height<=env.Puzzles.H;
            assert.equal(zoom.hidden,fits);
            if(!fits) {
                zoom.onclick();advance();
                assert.equal(zoom.textContent,"Back to drill (M)");
                const paused=rgba.slice();
                key("ArrowLeft");key("z");key("Enter");
                assert.deepEqual(rgba,paused);
                key("Escape");
                assert.equal(zoom.textContent,"Full map (M)");
                assert.notDeepEqual(rgba,paused);
            }
            const small=!!sample.hint && s.width<=env.Puzzles.W && s.height<=env.Puzzles.H;
            assert.equal(ids["mine-view"].hidden,small);
            assert.equal(ids["mine-key"].hidden,small);
            if(!small) assert.ok(ids["mine-view"].innerHTML.includes(`viewBox="0 0 ${10*s.width} ${10*s.height}"`));
            for(const step of sample.route) {
                const prev=s.pos, d=arrows[step];
                key("Arrow"+d);
                env.Puzzles.input(s,d);
                if(s.pos===prev) {key("z");env.Puzzles.input(s,"a");}
                if(!fits && s.history.length===1 && !s.won) {
                    const before=ids["mine-view"].innerHTML;
                    key("m");
                    assert.equal(zoom.textContent,"Back to drill (M)");
                    key("x");
                    assert.equal(zoom.textContent,"Full map (M)");
                    assert.equal(ids["mine-view"].innerHTML,before);
                }
                if(!small) {
                    const {x,y}=env.Puzzles.viewport(s);
                    assert.ok(ids["mine-view"].innerHTML.includes(`<rect x="${10*x+0.5}" y="${10*y+0.5}" width="89" height="79"`),sample.name);
                }
            }
            for(let t=0;t<35;t++) advance();
            assert.equal(s.left,sample.limit-(sample.minimum??sample.limit));
            if(sample.cuts!==undefined) {
                assert.ok(ids["sample-metrics"].textContent.includes("Terrain cuts "+sample.cuts+" / "+sample.cuts));
            }
            assert.match(ids["puzzle-goal"].textContent,/Solved!/);
            key("z");
            const expected=i===levelSet.length-1&&nextLevelSet?nextLevelSet[0]:levelSet[(i+1)%levelSet.length];
            assert.equal(ids["puzzle-name"].textContent,expected.name);
            key("Enter");
        }
    }
    playSet(env.CorewardCatalog.story,story);
    assert.equal(records.get("coreward.catalog.slots.v1"),"ff0f"+"0".repeat(60));
    playSet(env.CorewardCatalog.bonus,bonus);
    assert.equal(records.get("coreward.catalog.slots.v1"),"ff".repeat(31)+"03");
    assert.ok(![...records.keys()].some(k=>/^coreward\.(lessons|medium|hard)\.v1\./.test(k)));
    playSet(env.CorewardProgression,progression);
    const progressionHash=env.CorewardProgression.map(b=>b.rows.join("/")).join("|").split("").reduce((h,c)=>(Math.imul(h^c.charCodeAt(0),16777619)>>>0),2166136261).toString(16);
    assert.equal(records.get("coreward.progression.v1."+progressionHash),String((1<<progression.length)-1));
    playSet(env.CorewardGeneratedExpert,expert);
    const generatedHash=env.CorewardGeneratedExpert.map(b=>b.rows.join("/")).join("|").split("").reduce((h,c)=>(Math.imul(h^c.charCodeAt(0),16777619)>>>0),2166136261).toString(16);
    assert.equal(records.get("coreward.generated-expert.v1."+generatedHash),String((1<<expert.length)-1));
    playSet(env.CorewardExpert,approved);
    assert.equal(records.get("coreward.expert.v1"),"15");
    playSet(env.CorewardDigging,digging);
    assert.equal(records.get("coreward.digging.v1"),"4095");
    assert.equal(superExpert.length,12);
    for(const [i,b] of env.CorewardSuperExpert.entries()) {
        assert.equal(b.limit,b.minimum+1);
        assert.ok(b.gems.includes("tqw"[i>>2]));
        const tiles=b.rows.join("");
        assert.ok(tiles.split("#").length-1<=tiles.length*0.2,b.name+" has too much bedrock");
    }
    playSet(env.CorewardSuperExpert,superExpert);
    assert.equal([...records].find(([key])=>key.startsWith("coreward.super-expert."))[1],"4095");
    assert.equal(exact.length,3);
    for(const b of env.CorewardExact) assert.equal(b.limit,b.minimum);
    playSet(env.CorewardExact,exact);
    assert.equal([...records].find(([key])=>key.startsWith("coreward.exact."))[1],"7");
    playSet(env.CorewardReactions,reactions);
    assert.equal(records.get("coreward.reactions.v1"),"4095");
    playSet(env.CorewardChallenges,challenges);
    assert.equal(ids["puzzle-count"].textContent,"8 / 8 solved");
    assert.equal(records.get("coreward.handmade.v1"),"255");
    assert.equal(records.get("coreward.review.2026.v1"),"1");
    playSet(env.CorewardSamples,samples);
    assert.equal(ids.hint.hidden,true);
    assert.equal(ids["puzzle-count"].textContent,"8 / 8 solved");
    assert.equal(records.get("coreward.puzzles.v2"),"4608");
});
