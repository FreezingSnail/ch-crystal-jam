(() => {
    "use strict";
    const G=Puzzles, el=id=>document.getElementById(id);
    const catalog=window.CorewardCatalog;
    const slotState=window.CorewardCatalogState;
    const slot="coreward.puzzles.v2";
    const catalogSlot=slotState.STORAGE_KEY;
    const total=G.levels.length*3;
    function expertBatchHash(boards) {
        const rows=boards.map(b=>b.rows.join("/")).join("|");
        let hash=2166136261;
        for(const c of rows) hash=Math.imul(hash^c.charCodeAt(0),16777619)>>>0;
        return hash.toString(16);
    }
    const sets=[
        {list:"story-list",levels:catalog.story,collection:"story",slot:catalogSlot,stableSlots:true,wins:0},
        {list:"bonus-list",levels:catalog.bonus,collection:"bonus",slot:catalogSlot,stableSlots:true,wins:0},
        {list:"progression-list",levels:window.CorewardProgression,slot:"coreward.progression.v1."+expertBatchHash(window.CorewardProgression),wins:0},
        {list:"expert-list",levels:window.CorewardGeneratedExpert,slot:"coreward.generated-expert.v1."+expertBatchHash(window.CorewardGeneratedExpert),wins:0},
        {list:"approved-expert-list",levels:window.CorewardExpert,slot:"coreward.expert.v1",wins:0},
        {list:"dig-list",levels:window.CorewardDigging,slot:"coreward.digging.v1",wins:0},
        {list:"super-expert-list",levels:window.CorewardSuperExpert,slot:"coreward.super-expert.v1."+expertBatchHash(window.CorewardSuperExpert),wins:0},
        {list:"exact-list",levels:window.CorewardExact,slot:"coreward.exact.v1."+expertBatchHash(window.CorewardExact),wins:0},
        {list:"reaction-list",levels:window.CorewardReactions,slot:"coreward.reactions.v1",wins:0},
        {list:"challenge-list",levels:window.CorewardChallenges,slot:"coreward.handmade.v1",wins:0},
        {list:"sample-list",levels:window.CorewardSamples,slot:"coreward.review.2026.v1",wins:0}
    ];
    const names={s:"Sapphire",r:"Ruby",g:"Emerald",a:"Amethyst",t:"Topaz",q:"Rose Quartz",w:"Aquamarine"};
    const combination=b=>Array.from(b.gems,c=>names[c]).join(" + ");
    const collection=sample=>sets.find(set=>set.levels.includes(sample));
    const isSetSolved=(set,i)=>set.stableSlots
        ?slotState.isSolved(catalogSlots,set.levels[i].slot)
        :!!(set.wins&(1<<i));
    const setSolvedCount=set=>set.stableSlots
        ?slotState.collectionDone(catalogSlots,set.levels)
        :set.wins.toString(2).split("1").length-1;
    let s=G.create(), map=null, solved=0, tick=0, action=0;
    const renderFx={rejectAt:-10000,undoAt:-10000,undoCells:[]};
    function clearRenderFx() {
        renderFx.rejectAt=-10000;
        renderFx.undoAt=-10000;
        renderFx.undoCells=[];
    }
    let catalogSlots=slotState.parse(slotState.EMPTY);
    try {
        for(const set of sets) if(!set.stableSlots)
            set.wins=Number(localStorage.getItem(set.slot))&((1<<set.levels.length)-1);
        solved=Number(localStorage.getItem(slot))&((1<<total)-1);
        const savedSlots=localStorage.getItem(catalogSlot);
        if(savedSlots!=null) catalogSlots=slotState.parse(savedSlots);
    } catch {}
    function saveCatalogSlots() {
        try {localStorage.setItem(catalogSlot,slotState.encode(catalogSlots));} catch {}
    }
    let overview=false;
    const zoom=el("full-map");
    const queue=[];
    zoom.onclick=()=>{queue.push("zoom");zoom.blur();};
    const labels=["Chain the vein","Blast a pocket","Aim a beam","Find the stopping point","Set up a fall"];
    const tips=[
        "Hit one blue diamond to clear every blue linked by an edge. Follow the seam to tunnel through expensive rock.",
        "A ruby clears a 3×3 square. Catch another ruby in the blast to set it off too. Bedrock stays put.",
        "A green crystal fires straight ahead until bedrock. Approach from another side to change the direction. Beams trigger other crystals along the way.",
        "Aim with the arrows. The gold dots show the slide. Press Z to glide until bedrock. Collect diamonds in passing. Cross the exit after the last gem.",
        "Move the cursor anywhere. Z removes the whole matching group, even a single gem. Gravity pulls pieces down. A falling gem that joins a group of four or more clears it for free."
    ];
    const list=el("puzzle-list");
    const buttons=G.levels.flatMap((group,m)=>group.map((level,l)=>{
        if(l===0) {
            const heading=document.createElement("b");
            heading.textContent=(G.mining(m)?"":"Extra · ")+G.modes[m];
            list.appendChild(heading);
        }
        const button=document.createElement("button");
        button.onclick=()=>{ launch(m,l); button.blur(); };
        list.appendChild(button);
        return button;
    }));
    for(const set of sets) set.buttons=set.levels.map(sample=>{
        const b=document.createElement("button");
        b.setAttribute("data-profile",sample.gems?sample.profile+" · "+Array.from(sample.gems,c=>({s:"🔵",r:"🔴",g:"🟢",a:"🟣",t:"🟠",q:"🩷",w:"🔷"})[c]).join(" "):sample.profile);
        b.setAttribute("data-size",sample.rows[0].length+"×"+sample.rows.length);
        b.setAttribute("data-ore",sample.mode);
        b.setAttribute("aria-label",sample.name+", "+(sample.gems?combination(sample):sample.profile+", "+G.modes[sample.mode]));
        b.onclick=()=>{launch(sample.mode,0,sample);b.blur();};
        el(set.list).appendChild(b);
        return b;
    });
    function review(sample) {
        el("sample-guide").hidden=!sample;
        for(const set of sets) set.buttons.forEach((btn,i)=>{
            const label=(isSetSolved(set,i)?"✓ ":"")+set.levels[i].name;
            if(btn.textContent!==label) btn.textContent=label;
            const selected=sample===set.levels[i];
            if(btn.selectedMine!==selected) {
                btn.selectedMine=selected;
                btn.setAttribute("aria-pressed",String(selected));
            }
        });
        if(!sample) { el("lesson-prompt").hidden=true; el("lesson-prompt").textContent=""; return; }
        const {rooms,seed,minimum=sample.limit,limit,critical,route,hint,insight}=sample;
        const {width:w,height:h}=s;
        el("sample-metrics").textContent=w+"×"+h+" · "+sample.profile+" · "+(rooms?rooms+" chambers":"Full field")+
            (seed===undefined?"":" · Seed "+seed);
        if(sample.gems) el("sample-metrics").textContent=w+"×"+h+" · "+sample.profile+" · "+limit+" energy · "+(limit-minimum)+" spare"+
            (seed===undefined?"":" · Seed "+seed);
        if(sample.gems) {
            const cuts=s.history.filter(move=>!G.gem(move.board[move.pos+move.aim])).length;
            el("sample-metrics").textContent+=" · Terrain cuts "+cuts+
                (sample.cuts===undefined?"":" / "+sample.cuts)+" · Gem strikes "+(s.history.length-cuts);
        }
        el("hint").hidden=!hint;
        el("hint-text").textContent=hint||"";
        el("sample-insight").hidden=!insight;
        el("sample-insight").textContent=insight||"";
        el("lesson-prompt").hidden=!sample.lesson;
        el("lesson-prompt").textContent=sample.lesson||"";
        el("sample-proof").textContent="Minimum "+minimum+" energy · "+(limit-minimum)+" spare"+(sample.gems?" · Demo rules":" · "+critical+(critical===1?" critical choice":" critical choices"));
        el("sample-route").textContent=Array.from(route,c=>({U:"↑",R:"→",D:"↓",L:"←"})[c]).join("");
        const hideOverview=!!hint && w<=G.W && h<=G.H;
        el("mine-view").hidden=el("mine-key").hidden=hideOverview;
        if(hideOverview) return;
        const {x,y}=G.viewport(s);
        const preview=new Set(G.target(s).hit);
        const colors={"#":"#151e30",".":"#080e24",d:"#344568",o:"#60739a","+":"#926799",s:"#24cfff",r:"#ff4860",g:"#42db93",a:"#c797ff",t:"#ff922c",q:"#ff88cc",w:"#b7ffff",">":"#fffbee"};
        // Coordinates and colors come only from the board and the fixed palette.
        let svg='<svg viewBox="0 0 '+w*10+' '+h*10+'" role="img" aria-label="Full mine and drill preview">';
        s.board.forEach((v,i)=>{
            const u=i%w*10,a=Math.floor(i/w)*10;
            svg+='<rect x="'+(u+0.5)+'" y="'+(a+0.5)+'" width="9" height="9" fill="'+colors[v]+'"/>';
            if(preview.has(i)) svg+='<rect x="'+(u+1)+'" y="'+(a+1)+'" width="8" height="8" fill="none" stroke="#ffdf59"/>';
            if(i===s.pos) svg+='<circle cx="'+(u+5)+'" cy="'+(a+5)+'" r="4" fill="#ff922c" stroke="#fffbee"/>';
        });
        el("mine-view").innerHTML=svg+'<rect x="'+(10*x+0.5)+'" y="'+(10*y+0.5)+'" width="89" height="79" fill="none" stroke="#93a3c9"/></svg>';
    }
    function describe() {
        const {mode,level}=map||s;
        const sample=map?null:s.sample;
        zoom.hidden=!!map || s.won || (s.width<=G.W && s.height<=G.H);
        zoom.textContent=overview?"Back to drill (M)":"Full map (M)";
        review(sample);
        const n=sample?-1:mode*3+level;
        const mining=G.mining(mode);
        const stuck=!s.left && !s.won && (!mining||G.count(s)>0);
        const last=!sample&&level===2 && (mode===2||mode===G.CASCADE);
        el("drill-costs").hidden=!!map||!mining;
        if(mining&&!map) {
            const {name,cost,hit}=G.target(s);
            const gems = hit.filter(i => G.gem(s.board[i])).length;
            const preview = hit.length ? " · clears "+hit.length+(hit.length===1?" tile":" tiles") : "";
            const gemCount = sample?.slot < 26 && gems ? " · "+gems+(gems===1?" gem":" gems") : "";
            el("drill-target").textContent=s.won?"Exit reached":!Number.isFinite(cost)?"Bedrock · cannot drill":
                name+" · "+(cost?cost+" energy":"free")+gemCount+preview;
        }
        el("puzzle-mode").textContent=sample?.gems?combination(sample):G.modes[mode]+"  /  "+(sample?sample.profile:(level+1)+" of 3");
        el("puzzle-name").textContent=(sample||G.levels[mode][level]).name;
        el("puzzle-goal").textContent=map?"Pick any route toward the core. Green stops are solved.":s.won?(last?"Solved! Press Z for the planet.":"Solved! Press Z for the next puzzle."):stuck?"Out of moves. Undo with X or restart with Enter.":mode===G.CASCADE?"Clear the board. Every automatic chain is free.":G.count(s)?"Collect every crystal, then reach the exit.":!s.left?"Walk to the exit. If the route is blocked, undo with X.":"The exit is open. Reach the green chevron.";
        el("puzzle-help").textContent=map?"Left and right switch regions. Up and down select a level. Z launches it. C returns to your attempt.":(mining?"Aim with arrows and drill with Z. Walk through tunnels for free. ":"")+tips[mode];
        el("puzzle-action").textContent=map?"Planet map":labels[mode];
        if(sample?.gems) {
            el("puzzle-action").textContent=sample.profile;
            const help={
                s:"Blue veins activate every gem touching an edge, carrying the strike direction.",
                r:"Red blasts clear a 3×3 square.",
                g:"Green beams fire along the strike.",
                a:"Purple turns the incoming strike 90° clockwise and fires a beam. Right turns down.",
                t:"Orange topaz fires straight ahead and along both forward diagonals.",
                q:"Pink rose quartz fires along all four diagonals. Walk through tunnels one square at a time.",
                w:"Aquamarine splits the incoming beam or strike into a left and a right ray."
            };
            const price=/[tqw]/.test(sample.gems)?"Topaz, Rose Quartz and Aquamarine cost 2 to drill. Chain reactions are free. ":"";
            const pocket=sample.comparison?"Walk through dark air pockets for free. Compare with "+sample.comparison+". ":"";
            el("puzzle-help").textContent=price+pocket+Array.from(sample.gems,c=>help[c]).join(" ");
        }
        const set=collection(sample);
        const wins=set?setSolvedCount(set):solved.toString(2).split("1").length-1;
        el("puzzle-count").textContent=wins+" / "+(set?set.levels.length:total)+" solved";
        buttons.forEach((btn,i)=>{
            btn.textContent=(solved&(1<<i)?"✓ ":"")+(i%3+1)+" "+G.levels[Math.floor(i/3)][i%3].name;
            btn.setAttribute("aria-pressed",String(i===n));
        });
    }
    function launch(m,l,sample=null) {
        clearRenderFx();
        overview=false; map=null; s=G.create(m,l,sample);
        el("hint").open=el("proof").open=false;
        held.clear();
        queue.length=0;
        describe();
    }
    function input(key) {
        if(key==="start"||key==="select") clearRenderFx();
        if(key==="zoom" || overview) {
            if(!zoom.hidden && (key==="zoom" || key==="b" || key==="back")) {
                overview=!overview;
                held.clear();
                describe();
            }
            return;
        }
        if(key==="select") map=map?null:{mode:s.mode,level:s.level};
        else if(map) {
            if(key==="a") return launch(map.mode,map.level);
            if(key==="b") map=null;
            else if(key==="left"||key==="right") map.mode=(map.mode+(key==="left"?G.modes.length-1:1))%G.modes.length;
            else if(key==="up"||key==="down") map.level=(map.level+(key==="up"?2:1))%3;
        } else if(s.won && key==="a") {
            clearRenderFx();
            if(s.sample) {
                const set=collection(s.sample), samples=set.levels;
                let next;
                if(set.stableSlots) {
                    next=slotState.nextUnsolved(catalogSlots,samples,s.sample.slot);
                    if(!next) {
                        const index=samples.findIndex(level=>level.slot===s.sample.slot);
                        next=samples[(index+1)%samples.length];
                    }
                } else {
                    if(set.next && samples.indexOf(s.sample)===samples.length-1) next=sets.find(candidate=>candidate.list===set.next).levels[0];
                    else next=samples[(samples.indexOf(s.sample)+1)%samples.length];
                }
                return launch(next.mode,0,next);
            }
            const n=(s.mode*3+s.level+1)%total;
            if(!n||n===G.SLIDE*3) map={mode:s.mode,level:s.level};
            else return launch(Math.floor(n/3),n%3);
        } else {
            const beforeHistory=s.history.length;
            const beforeBoard=key==="b"?s.board.slice():null;
            const target=key==="a"&&G.mining(s.mode)?G.target(s):null;
            G.input(s,key);
            if(target&&s.history.length===beforeHistory&&(target.cost===Infinity||target.cost>s.left))
                renderFx.rejectAt=tick;
            if(key==="b"&&s.history.length<beforeHistory) {
                renderFx.undoCells=[];
                for(let i=0;i<s.board.length;i++)
                    if(beforeBoard[i]!==s.board[i]&&G.gem(s.board[i])) renderFx.undoCells.push(i);
                renderFx.undoAt=tick;
            }
            if(s.won&&s.sample) {
                const set=collection(s.sample);
                if(set.stableSlots) {
                    if(slotState.setSolved(catalogSlots,s.sample.slot,true)) saveCatalogSlots();
                } else {
                    set.wins|=1<<set.levels.indexOf(s.sample);
                    try {localStorage.setItem(set.slot,String(set.wins));} catch {}
                }
            } else if(s.won) {
                solved|=1<<(s.mode*3+s.level);
                try {localStorage.setItem(slot,String(solved));} catch {}
            }
        }
        describe();
    }
    const keys={m:"zoom",escape:"back",arrowup:"up",arrowdown:"down",arrowleft:"left",arrowright:"right",z:"a",x:"b",c:"select",enter:"start"};
    const held=new Map();
    window.addEventListener("keydown",e=>{
        const k=keys[e.key.toLowerCase()], rect=el("puzzle").getBoundingClientRect();
        if(!k||(k==="back"&&!overview)||rect.bottom<=0||rect.top>=innerHeight||e.altKey||e.metaKey||e.ctrlKey) return;
        if(e.target.matches("a,input,select,summary")||(k==="start"&&e.target.matches("button"))) return;
        e.preventDefault();
        if(!e.repeat) {held.set(k,tick);queue.push(k);}
    });
    window.addEventListener("keyup",e=>held.delete(keys[e.key.toLowerCase()]));
    window.addEventListener("blur",()=>{held.clear();queue.length=0;});
    document.querySelectorAll("[data-puzzle]").forEach(b=>{
        b.onclick=()=>{ queue.push(b.dataset.puzzle); b.blur(); };
    });
    let last=performance.now(),acc=0;
    function loop(now) {
        acc+=Math.min(now-last,100); last=now;
        while(acc>=1000/60) {
            tick++; acc-=1000/60;
            let k=queue.shift();
            if(!k&&!map&&s.mode!==G.SLIDE) for(const [dir,start] of held) {
                if(G.dirs[dir]&&tick-start>=18&&(tick-start)%6===0) k=dir;
            }
            if(k) {if(!overview && k!=="zoom") action=tick;input(k);}
        }
        drawPuzzle(s,map,solved,tick,tick-action,overview,renderFx);
        requestAnimationFrame(loop);
    }
    const first=sets[0].levels[0];
    launch(first.mode,0,first);
    requestAnimationFrame(loop);
})();
