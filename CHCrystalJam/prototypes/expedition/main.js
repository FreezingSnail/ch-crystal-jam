(() => {
    "use strict";
    const G=Expedition, byId=id=>document.getElementById(id);
    const slot="coreward.expedition.v1";
    let s=G.create(), frame=0, actionFrame=0;
    try {
        const saved=localStorage.getItem(slot);
        if(saved) s=G.unpack(Uint8Array.from(atob(saved),a=>a.charCodeAt(0)));
    } catch { byId("status").textContent="No readable local save"; }
    function save() {
        try {
            localStorage.setItem(slot,btoa(String.fromCharCode(...G.pack(s))));
            byId("status").textContent="Saved locally · "+G.bytes+" B";
        } catch { byId("status").textContent="Session only · storage unavailable"; }
    }
    function describe() {
        const r=s.region, depth=G.depths[r][s.depth];
        let title=G.regions[r], guide, keys;
        if(s.scene==="map") {
            const locked=G.lock(s,r,s.depth);
            guide=locked ? (s.depth>s.sites[r].layer?"Press ↑ and clear the Shallows here first.":
                ["Clear Ruby Ridge’s Shallows to earn the blast bit.","Clear Sapphire Bay’s Shallows to earn cooling fins.","Finish both layers in each starting region to enter the vault."][r])
                : G.replay(s) ? "Replay for crystals. Your mines and deeper tunnels stay intact. Each beacon grants its permanent bonus only once."
                : ["Trace the blue veins. One cut can open an entire passage.","Aim for red clusters. A single chain reaction can smash rock and light beacons.","Mix both reactions to light the four beacons and reach the core."][r];
            guide=depth+" · "+guide;
            keys=[["← →","Choose region"],["↑ ↓","Choose depth"],["Z / A",locked?"Locked":G.replay(s)?"Replay":"Launch"],["X / B","Upgrade rig"]];
        } else if(s.scene==="shop") {
            title="Rig workshop";
            guide="Sapphires increase energy by two. Rubies reduce the cost of cutting hard rock by one. Upgrades last for the whole game.";
            keys=[["↑ ↓","Choose upgrade"],["Z / A","Buy"],["X / B","Planet"]];
        } else if(s.scene==="dig") {
            title+=" · "+depth;
            guide=!s.energy?"Return to the map, then launch again with full energy. The rig stays where you left it.":
                G.remaining(s)?"Light the gold beacons, then drill the exit at the bottom. Aim with an arrow and tap Z to cut. Open tunnels are free.":"All beacons lit. Reach the green chevron on the bottom row and drill it to finish.";
            keys=[["Arrows","Aim / move"],["Z / A","Drill + move"],["X / B","Undo cut"],["C / Select","Bank & return"],["Enter / Start","Pause"]];
        } else if(s.scene==="pause") {
            title="Paused"; guide="Take your time. Only drilling costs energy."; keys=[["Enter / Start","Resume"]];
        } else {
            title=s.scene==="win"?"Core reached!":s.repeatClear?"Replay complete":"Mine online";
            guide=s.scene==="win"?"All five boards cleared. Your expedition log is below.":
                G.regions[r]+" now produces "+G.production(s,r)+" "+(r?"red":"blue")+" every four paid cuts anywhere.";
            keys=[["Z / A","Back to planet"]];
        }
        byId("step").textContent= s.scene.toUpperCase()+" / "+s.sites.reduce((n,a)=>n+a.layer,0)+" OF 5 CLEARED";
        byId("title").textContent=title;
        byId("guide").textContent=guide;
        byId("keys").innerHTML=keys.map(([k,v])=>"<div><b>"+k+"</b>"+v+"</div>").join("");
        byId("resources").innerHTML='<span class="cyan">◆ '+s.bank[0]+' blue</span><span class="red">● '+s.bank[1]+' red</span><span>'+s.trips+' trips</span>';
        const blue=G.production(s,0), red=G.production(s,1);
        byId("output").textContent=s.turns+" cuts · "+(blue+red?
            "Next payout in "+(4-s.clock)+" cuts (+"+blue+" blue, +"+red+" red).":"Install your first mine to start automatic payouts.");
        byId("rig").textContent="Max energy "+G.capacity(s)+" (7 base + "+G.lit(s)+" beacons + "+(2*s.gear[0])+" battery) · Rock costs "+(4-s.gear[1]);
        const ready=s.gear.findIndex((lv,i)=>s.bank[i]>=G.cost(lv));
        byId("upgrade").textContent=ready<0?"":(ready?"Drill":"Battery")+" upgrade ready · "+
            (s.scene==="dig"?"C to return, then X":s.scene==="map"?"X for workshop":"Buy in the workshop");
    }
    const mapping={arrowup:"up",arrowdown:"down",arrowleft:"left",arrowright:"right",z:"a",x:"b",c:"select",enter:"start"};
    const queue=[],held=new Map();
    window.addEventListener("keydown",e=>{
        const rect=byId("game").getBoundingClientRect();
        if(e.defaultPrevented || rect.bottom<=0 || rect.top>=window.innerHeight || e.target.matches("a,select,input")) return;
        const k=mapping[e.key.toLowerCase()];
        if(!k || e.metaKey || e.ctrlKey || e.altKey) return;
        if(e.key==="Enter" && e.target.matches("summary,button")) return;
        e.preventDefault();
        if(e.repeat) return;
        held.set(k,frame); queue.push(k);
    });
    window.addEventListener("keyup",e=>held.delete(mapping[e.key.toLowerCase()]));
    window.addEventListener("blur",()=>{ held.clear(); queue.length=0; });
    document.querySelectorAll("[data-key]").forEach(button=>{
        button.onclick=()=>{ queue.push(button.dataset.key); button.blur(); };
    });
    byId("reset").onclick=()=>{
        if(confirm("Erase this expedition and begin again?")) {
            s=G.create(); queue.length=0; held.clear(); save(); describe();
        }
        byId("reset").blur();
    };
    function tick() {
        frame++;
        let key=queue.shift();
        if(!key && s.scene==="dig") {
            for(const [k,start] of held) {
                const age=frame-start;
                if(age>=18 && age%6===0 && ["up","down","left","right"].includes(k)) key=k;
            }
        }
        if(key) {
            G.input(s,key);
            actionFrame=frame; save(); describe();
        }
        if(frame-actionFrame>90) s.message="";
    }
    let last=performance.now(), elapsed=0;
    function loop(now) {
        elapsed+=Math.min(100,now-last); last=now;
        while(elapsed>=1000/60) { tick(); elapsed-=1000/60; }
        drawExpedition(s,frame,frame-actionFrame);
        requestAnimationFrame(loop);
    }
    describe();
    requestAnimationFrame(loop);
})();
