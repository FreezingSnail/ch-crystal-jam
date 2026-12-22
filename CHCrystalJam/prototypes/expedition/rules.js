// Each depth keeps its own excavation. A completed layer can be mined again.
(function (root) {
    "use strict";
    const regions = ["Sapphire Bay", "Ruby Ridge", "Emerald Vault"];
    // Dirt, hard rock, bedrock, sapphire, ruby, power cell, beacon, exit.
    const levels = [
        [
            [
                "..ss.@..##.",
                ".##s..##ss.",
                ".!..sss.s..",
                ".s##..s..#.",
                ".sss#..#+#.",
                "###...##.s.",
                "..+.#..sss!",
                ".##.##s..#.",
                ".sssss..##.",
                "...#.=....."
            ], [
                "..#..@.ss..",
                ".!#.#.#.ss!",
                ".ss##.#..##",
                "#.ss.+.##..",
                "###ss#...s.",
                "..#.s##.ss.",
                ".ss.s..#s#.",
                "##sss##.s..",
                ".!#..+..s#.",
                "...##=.#..."
            ]
        ], [
            [
                ".##..@..#..",
                ".!..rr#...!",
                ".#r##.##r#.",
                "..#..+.r#..",
                "##..#.#..#.",
                ".+r#..r###.",
                ".#..##..r#.",
                ".##r..#....",
                "..#.#r####.",
                ".....=....."
            ], [
                "#..#.@.#..#",
                ".!#r...r#!.",
                ".r.##.##.r.",
                "#.#..r..#.#",
                "..r#.+.#r..",
                ".#..###..#.",
                ".##r...r##.",
                ".r..#r#..r.",
                ".!#..+.##..",
                ".#..#=..#.."
            ]
        ], [
            [
                ".!#..@.ss.!",
                ".sr#..##s#.",
                ".s..|.rss..",
                ".ss.|..#.#.",
                "#.s#|#.+#r.",
                "r.r...#..#.",
                ".##.|.rsss.",
                "..#.|###.s#",
                ".!..|..r.s!",
                ".##..=..#.."
            ]
        ]
    ];
    const W = 11, N = 110, directions = {left:-1, right:1, up:-W, down:W};
    const next = (i,d) => {
        const j = i+d;
        return j<0 || j>=N || Math.abs(i%W-j%W)>1 ? -1 : j;
    };
    const fresh = () => ({pos:5, dug:new Uint8Array(14)});
    const beaconIndices=levels.map(region=>region.map(board=>Array.from(board.join(""),
        (tile,i)=>tile==="!"?i:-1).filter(i=>i>=0)));
    const depths=[["Shallows","Deep"],["Shallows","Deep"],["Core"]];
    const create = () => ({
        sites: levels.map(region=>({layer:0, boards:region.map(fresh)})), bank:[0,0], gear:[0,0], clock:0, turns:0, trips:0,
        region:0, depth:0, scene:"map", energy:0, aim:W, cursor:0, undo:[], message:"", effect:[]
    });
    const site = s => s.sites[s.region].boards[s.depth];
    const complete = (s,r) => s.sites[r].layer === levels[r].length;
    const production = (s,r) => [0,1,3][s.sites[r].layer];
    const replay = s => s.depth<s.sites[s.region].layer;
    const lit = s => s.sites.reduce((total,a,r)=>total+beaconIndices[r].reduce((sum,indices,d)=>
        sum+(d<a.layer ? indices.length : indices.filter(i=>a.boards[d].dug[i>>3] & (1<<(i&7))).length),0),0);
    const capacity = s => 7+lit(s)+2*s.gear[0];
    const cost = level => [3,8,16][level];
    function lock(s,r,depth=s.sites[r].layer) {
        if(depth>=levels[r].length) return "COMPLETE";
        if(depth>s.sites[r].layer) return "CLEAR SHALLOWS FIRST";
        if (r===2) return complete(s,0) && complete(s,1) ? "" : "FINISH BOTH REGIONS";
        if (depth && !s.sites[1-r].layer) return r ? "CLEAR BAY 1 FOR FINS" : "CLEAR RIDGE 1 FOR BIT";
        return "";
    }
    function cell(s,i) {
        if (i<0 || i>=N) return "|";
        const a=site(s);
        if (a.dug[i>>3] & (1<<(i&7))) return " ";
        const t=levels[s.region][s.depth][Math.floor(i/W)][i%W];
        return t==="@" ? " " : t;
    }
    function remaining(s) {
        let n=0;
        for(let i=0;i<N;i++) if(cell(s,i)==="!") n++;
        return n;
    }
    function strike(s) {
        const a=site(s), target=next(a.pos,s.aim), tile=cell(s,target);
        const price=tile==="#" ? 4-s.gear[1] : 1;
        if(tile==="|") return "BEDROCK";
        if(tile==="=" && remaining(s)) return "LIGHT ALL BEACONS";
        if(tile===" ") { a.pos=target; return ""; }
        if(s.energy<price) return "LOW ENERGY  C RETURN";
        // Undo restores the whole economic turn including production.
        s.undo.push(pack(s));
        if(s.undo.length>4) s.undo.shift();
        s.turns++;
        s.energy-=price;
        if(++s.clock===4) {
            s.clock=0;
            for(let r=0;r<2;r++) s.bank[r]=Math.min(65535,s.bank[r]+production(s,r));
        }
        if(tile==="=") {
            s.repeatClear=replay(s);
            if(!s.repeatClear) s.sites[s.region].layer++;
            a.dug.fill(0);
            a.pos=5;
            s.undo=[];
            s.scene=s.region===2 ? "win" : "cleared";
            return "";
        }
        const before=capacity(s);
        const queue=[target];
        let gems=0;
        for(let k=0;k<queue.length;k++) {
            const i=queue[k], t=cell(s,i);
            if(t===" " || t==="|" || t==="=") continue;
            a.dug[i>>3]|=1<<(i&7);
            s.effect.push(i);
            if(t==="+") s.energy=Math.min(before,s.energy+4);
            if(t!=="s" && t!=="r") continue;
            const r=t==="s"?0:1;
            s.bank[r]=Math.min(65535,s.bank[r]+1);
            gems++;
            for(const d of Object.values(directions)) {
                const j=next(i,d);
                if(t==="r" || cell(s,j)==="s") queue.push(j);
            }
            if(t==="r") {
                for(const dx of [-1,1]) for(const dy of [-W,W]) {
                    const side=next(i,dx);
                    if(side>=0) queue.push(next(side,dy));
                }
            }
        }
        a.pos=target;
        const gain=capacity(s)-before;
        if(gain) {
            s.energy+=gain;
            return "BEACON  +"+gain+" MAX ENERGY";
        }
        if(!s.energy) return "EMPTY  C RETURN  X UNDO";
        if(tile==="!") return remaining(s) ? "BEACON LIT" : "EXIT OPEN";
        if(tile==="+") return "BATTERY CHARGED";
        return gems ? "+"+gems+" CRYSTALS" : "";
    }
    function input(s,key) {
        const d=directions[key];
        s.message="";
        s.effect=[];
        if(s.scene==="win") { if(key==="a") s.scene="map"; return; }
        if(s.scene==="cleared") {
            if(key==="a" || key==="b") {
                s.scene="map";
                s.depth=Math.min(1,s.sites[s.region].layer);
            }
            return;
        }
        if(s.scene==="map") {
            if(key==="left" || key==="right") {
                s.region=(s.region+(d<0?2:1))%3;
                s.depth=Math.min(levels[s.region].length-1,s.sites[s.region].layer);
            }
            if(key==="up") s.depth=0;
            if(key==="down") s.depth=levels[s.region].length-1;
            if(key==="b" || key==="start") {
                s.scene="shop";
                const ready=s.gear.findIndex((lv,i)=>s.bank[i]>=cost(lv));
                if(ready>=0) s.cursor=ready;
            }
            if(key==="a") {
                s.message=lock(s,s.region,s.depth);
                if(!s.message) {
                    s.scene="dig"; s.energy=capacity(s); s.trips++; s.aim=W;
                }
            }
            return;
        }
        if(s.scene==="shop") {
            if(d) s.cursor=1-s.cursor;
            if(key==="b" || key==="start") s.scene="map";
            if(key==="a") {
                const r=s.cursor, n=cost(s.gear[r]);
                if(!n) s.message="MAX LEVEL";
                else if(s.bank[r]<n) s.message="NEED MORE CRYSTALS";
                else { s.bank[r]-=n; s.gear[r]++; s.message=r?"ROCK COST -1":"MAX ENERGY +2"; }
            }
            return;
        }
        if(key==="start") { s.scene=s.scene==="dig"?"pause":"dig"; return; }
        if(s.scene==="pause") return;
        if(key==="select") { s.scene="map"; s.undo=[]; return; }
        if(key==="b") {
            if(!s.undo.length) { s.message="NO CUT TO UNDO"; return; }
            const snapshot=unpack(s.undo.pop());
            Object.assign(s,snapshot,{undo:s.undo,message:"CUT UNDONE"});
        }
        if(d) {
            s.aim=d;
            const i=next(site(s).pos,d);
            if(cell(s,i)===" ") site(s).pos=i;
        }
        if(key==="a") s.message=strike(s);
    }

    // 16-byte header, five 15-byte excavation records and three clear counts.
    const bytes=94;
    function pack(s) {
        const b=new Uint8Array(bytes), v=new DataView(b.buffer);
        b.set([2,s.region,(s.depth<<1) | Number(s.scene==="dig"||s.scene==="pause"),s.energy,
            s.aim+W,s.clock,...s.gear]);
        [s.bank[0],s.bank[1],s.turns,s.trips].forEach((n,i)=>v.setUint16(8+i*2,Math.min(65535,n),true));
        let offset=16;
        for(const a of s.sites) {
            b[offset++]=a.layer;
            for(const board of a.boards) {
                b[offset++]=board.pos;
                b.set(board.dug,offset);
                offset+=14;
            }
        }
        return b;
    }
    function unpack(b) {
        const legacy=b[0]===1 && b.length===64;
        if((!legacy && (b.length!==bytes || b[0]!==2)) || b[1]>2 || b[6]>3 || b[7]>3) throw Error("Invalid save");
        const s=create(),v=new DataView(b.buffer,b.byteOffset,b.length);
        s.region=b[1]; s.scene=b[2]&1?"dig":"map"; s.energy=b[3]; s.aim=b[4]-W; s.clock=b[5];
        s.gear=[b[6],b[7]];
        [s.bank[0],s.bank[1],s.turns,s.trips]=[8,10,12,14].map(i=>v.getUint16(i,true));
        let offset=16;
        for(const a of s.sites) {
            a.layer=b[offset++];
            if(a.layer>a.boards.length) throw Error("Invalid layer");
            // Original saves only carried the current unfinished layer.
            const boards=legacy?[a.boards[a.layer]||fresh()]:a.boards;
            for(const board of boards) {
                board.pos=b[offset++];
                board.dug=b.slice(offset,offset+14);
                offset+=14;
                if(board.pos>=N) throw Error("Invalid position");
            }
        }
        s.depth=legacy?Math.min(s.sites[s.region].layer,levels[s.region].length-1):b[2]>>1;
        if(!site(s) || (s.scene==="dig" && lock(s,s.region,s.depth))) throw Error("Invalid region");
        return s;
    }
    const api={bytes,production,replay,depths,lit,create,input,cell,site,next,lock,complete,capacity,remaining,cost,regions,levels,pack,unpack,W,N};
    if(typeof module!=="undefined") module.exports=api;
    else root.Expedition=api;
})(globalThis);
