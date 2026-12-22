// Pure, deterministic rules. Each level's strike budget bounds undo storage.
(function(root) {
    "use strict";
    const modes=["Sapphire Bay","Ruby Ridge","Emerald Vault","Sliding Drill","Crystal Cascade"];
    const SLIDE=3, CASCADE=4;
    const mining=m=>m<SLIDE;
    const terrain={
        d:["Dirt",1], o:["Stone",2], "+":["Basalt",3],
        s:["Chain",1], r:["Blast",1], g:["Beam",1], a:["Turn",1],
        t:["Topaz",2], q:["Quartz",2], w:["Aqua",2],
        ".":["Tunnel",0], ">":["Exit",0], "#":["Bedrock",Infinity]
    };
    const levels=[
        [
            {name:"Blue seam",limit:12,rows:[
                "@ddoooddo",
                "o+dssso+d",
                "ddoodsood",
                "o++ddssdo",
                "oddoo++dd",
                "dd+sssddo",
                "oooddso+d",
                "dddoosdd>"
            ]},
            {name:"Dogleg",limit:14,rows:[
                "dood@dddo",
                "dsso+o+ss",
                "dosddo+sd",
                "ooss+ddsd",
                "dddo#oodo",
                "o+ddod++d",
                "dddssssd+",
                "o>doooddd"
            ]},
            {name:"Forked vein",limit:16,rows:[
                "sso+ddoo>",
                "dsd+osssd",
                "osdo+s+od",
                "dd+dddo+d",
                "o#od@oood",
                "ddsdo#ssd",
                "o+sdddsod",
                "ddss+oddo"
            ]}
        ],[
            {name:"First spark",limit:8,rows:[
                "@ddoo+doo",
                "ood++oddo",
                "ddrr+o++d",
                "dd++rdddo",
                "+ooodddoo",
                "od+o++r+d",
                "dodd+odrd",
                "doodddoo>"
            ]},
            {name:"Crossfire",limit:13,rows:[
                "dd+oooddo",
                "dr+o@o+rd",
                "o+rdodr+o",
                "o+o+d++od",
                "dd+dddodd",
                "d+ro#o+rd",
                "oor++dr+o",
                "dddo>oddd"
            ]},
            {name:"Fuse box",limit:12,rows:[
                "dooodd+o>",
                "r+d+ooord",
                "ddord#r+o",
                "o+#oo+ddo",
                "ddo+rr+oo",
                "o+rd++#dd",
                "ordd+o+rd",
                "@ddoooddo"
            ]}
        ],[
            {name:"Sightline",limit:11,rows:[
                "@ddoo+doo",
                "d+o+ooddo",
                "ddg++ogdo",
                "o+oodd+do",
                "od++oogod",
                "oood++o+o",
                "dddoooddo",
                "oo+ooo+o>"
            ]},
            {name:"Right angle",limit:14,rows:[
                "oodd@ddoo",
                "do+ooo+oo",
                "oog+++gdo",
                "o+o+#o+od",
                "ddo+doo+o",
                "oog+++gdo",
                "oo+ddd+oo",
                "doo+>oodd"
            ]},
            {name:"Prism fault",limit:19,rows:[
                "dooo+ood>",
                "dss++oord",
                "oos+##r+d",
                "ddo++ddoo",
                "o+g+og++d",
                "o+ood+ood",
                "dd+o+g+so",
                "@ddo+osso"
            ]}
        ],[
            {name:"Bank shot", limit:3, rows:[
                "#########",
                "#@..s...#",
                "#.###.#.#",
                "#...#.#s#",
                "###.#.#.#",
                "#...#...#",
                "#>..s...#",
                "#########"
            ]},
            {name:"Pinball", limit:6, rows:[
                "#########",
                "#..s....#",
                "#.#..##.#",
                "#..#....#",
                "#s...#..#",
                "##.#..#.#",
                "#>..@...#",
                "#########"
            ]},
            {name:"Switchback", limit:9, rows:[
                "#########",
                "#@...#s.#",
                "#.##.#..#",
                "#..#...##",
                "##.#.#..#",
                "#....##.#",
                "#.##...>#",
                "#########"
            ]}
        ],[
            {name:"The bridge", limit:1, rows:[
                ".........",
                ".........",
                ".........",
                "...sss...",
                "...rrr...",
                "..sssss..",
                "..sssss..",
                "..sssss.."
            ]},
            {name:"Split second", limit:2, rows:[
                ".........",
                ".........",
                "...gg....",
                "..grrs...",
                "..gsssg..",
                "..grrrg..",
                "..ggsgg..",
                "..sssss.."
            ]},
            {name:"Aftershock", limit:3, rows:[
                ".........",
                "....s....",
                "..rrsgg..",
                "..ggrss..",
                "..ssrgg..",
                "..grsrg..",
                "..ggsrg..",
                ".srsrgg.."
            ]}
        ]
    ];
    const W=9,H=8,dirs={up:-W,down:W,left:-1,right:1};
    const gem=v=>v==="s"||v==="r"||v==="g"||v==="a"||v==="t"||v==="q"||v==="w";
    const delta={up:[-1,0],right:[0,1],down:[1,0],left:[0,-1],
        ne:[-1,1],se:[1,1],sw:[1,-1],nw:[-1,-1]};
    // One step around the compass is 45°, including for diagonal chain hits.
    const compass=["up","ne","right","se","down","sw","left","nw"];
    function rays(tile,d) {
        const heading=compass.indexOf(d);
        const rotate=steps=>compass[(heading+steps+8)%8];
        switch(tile) {
            case "g": return [d];
            case "a": return [rotate(2)];
            case "t": return [d,rotate(-1),rotate(1)];
            case "q": return ["ne","se","sw","nw"];
            case "w": return [rotate(-2),rotate(2)];
            default: return [];
        }
    }
    function stepDir(i,dir,width=W,height=H) {
        if(i<0||i>=width*height) return -1;
        const move=delta[dir];
        if(!move) return -1;
        const row=Math.floor(i/width),col=i%width;
        const nr=row+move[0],nc=col+move[1];
        return nr<0||nr>=height||nc<0||nc>=width?-1:nr*width+nc;
    }
    function aimDir(aim,width) {
        if(width===1) return aim===-1?"up":aim===1?"down":null;
        if(aim===-width) return "up";
        if(aim===width) return "down";
        if(aim===-1) return "left";
        if(aim===1) return "right";
        return null;
    }
    function next(i,d,width=W,height=H) {
        // Numeric offsets are resolved against the row width, never added
        // blindly, so narrow rows cannot wrap. For width>=2: -width up,
        // +width down, -1 left, +1 right. On a 1-wide row horizontal motion
        // is impossible, so -1 is up and +1 is down.
        if(d===0) return i>=0&&i<width*height?i:-1;
        if(width===1) {
            if(d===-1) return stepDir(i,"up",width,height);
            if(d===1) return stepDir(i,"down",width,height);
            return -1;
        }
        if(d===-width) return stepDir(i,"up",width,height);
        if(d===width) return stepDir(i,"down",width,height);
        if(d===-1) return stepDir(i,"left",width,height);
        if(d===1) return stepDir(i,"right",width,height);
        if(width<3) return -1;
        // Preserve legacy arbitrary offsets on normal (>=3 wide) boards.
        const j=i+d;
        return j<0||j>=width*height||Math.abs(i%width-j%width)>1?-1:j;
    }
    function viewport(s) {
        return {
            x:Math.max(0,Math.min(s.width-W,s.pos%s.width-4)),
            y:Math.max(0,Math.min(s.height-H,Math.floor(s.pos/s.width)-3))
        };
    }
    function create(mode=0,level=0,sample=null) {
        const {rows,limit}=sample||levels[mode][level];
        const board=rows.join("").split("");
        let pos=board.indexOf("@");
        if(pos>=0) board[pos]=".";
        else pos=board.findIndex(gem);
        return {mode,level,sample,width:rows[0].length,height:rows.length,board,pos,aim:1,left:limit,won:false,history:[],effects:[],falls:[],slide:null,message:""};
    }
    const count=s=>s.board.filter(gem).length;
    function group(board,i,width=W) {
        const q=new Set([i]),height=board.length/width;
        for(const k of q) for(const dir of ["up","down","left","right"]) {
            const j=stepDir(k,dir,width,height);
            if(j>=0 && board[j]===board[i]) q.add(j);
        }
        return [...q];
    }
    function remove(s,i,delay=0) {
        s.effects.push({i,tile:s.board[i],delay});
        s.board[i]=".";
    }
    function cascade(s) {
        for(const i of group(s.board,s.pos,s.width)) remove(s,i);
        // A group only ignites if a falling piece lands in it.
        for(let wave=1;;wave++) {
            const moved=[];
            const fall={board:s.board.slice(),pieces:[]};
            for(let x=0;x<s.width;x++) {
                let dest=x+s.width*(s.height-1);
                for(let i=dest;i>=0;i-=s.width) if(gem(s.board[i])) {
                    if(dest!==i) {
                        fall.pieces.push({from:i,to:dest,tile:s.board[i]});
                        fall.board[i]=".";
                        s.board[dest]=s.board[i]; s.board[i]=".";
                        moved.push(dest);
                    }
                    dest-=s.width;
                }
            }
            if(moved.length) s.falls.push(fall);
            const burst=new Set();
            for(const i of moved) {
                if(burst.has(i)) continue;
                const connected=group(s.board,i,s.width);
                if(connected.length>=4) for(const j of connected) burst.add(j);
            }
            if(!burst.size) break;
            for(const i of burst) remove(s,i,wave*14);
        }
        s.won=!count(s);
    }
    function footprint(s,i) {
        const hit=[];
        // Each tile fires once, in the direction of the first pulse to reach it.
        const w=s.width,h=s.height;
        const queue=new Map([[i,aimDir(s.aim,w)]]);
        const add=(k,d)=>{if(!queue.has(k)) queue.set(k,d);};
        for(const [j,d] of queue) {
            const v=s.board[j];
            if(v==="."||v==="#"||v===">") continue;
            if(v==="s") {
                for(const k of group(s.board,j,w)) add(k,d);
                if(s.sample?.conductive) for(const dir of ["up","right","down","left"]) {
                    const k=stepDir(j,dir,w,h);
                    if(k>=0 && gem(s.board[k])) add(k,d);
                }
            }
            if(v==="r") {
                const row=Math.floor(j/w),col=j%w;
                for(let y=-1;y<=1;y++) for(let x=-1;x<=1;x++) {
                    const nr=row+y,nc=col+x;
                    if(nr>=0 && nr<h && nc>=0 && nc<w) add(nr*w+nc,d);
                }
            }
            for(const ray of rays(v,d)) {
                for(let k=stepDir(j,ray,w,h);k>=0 && s.board[k]!=="#";k=stepDir(k,ray,w,h)) {
                    add(k,ray);
                    if(s.board[k]==="a"||s.board[k]==="w") break;
                }
            }
            hit.push(j);
        }
        return hit;
    }
    function target(s) {
        const i=next(s.pos,s.aim,s.width,s.height), tile=s.board[i] || "#";
        const [name,cost]=terrain[tile];
        return {i,name,cost,hit:gem(tile)?footprint(s,i):[]};
    }
    function excavate(s,i) {
        for(const j of footprint(s,i)) remove(s,j,Math.min(18,s.effects.length*2));
        s.pos=i;
    }
    function walk(s,i) {
        s.pos=i;
        if(s.board[i]===">") {
            if(!count(s)) s.won=true;
            else s.message="COLLECT ALL GEMS";
        }
    }
    function fire(s) {
        const i=s.mode===CASCADE?s.pos:next(s.pos,s.aim,s.width,s.height);
        const tile=s.board[i];
        if(i<0||tile==="#") {s.message="BEDROCK";return;}
        if(mining(s.mode) && (tile==="."||tile===">")) {walk(s,i);return;}
        if(s.mode===CASCADE && !gem(tile)) {s.message="SELECT A GEM";return;}
        const cost=mining(s.mode)?terrain[tile][1]:1;
        if(s.left<cost) {s.message=mining(s.mode)?"NEED "+cost+" ENERGY  X UNDO":"OUT OF CUTS  X UNDO";return;}
        s.history.push({board:s.board.slice(),pos:s.pos,left:s.left,aim:s.aim});
        s.left-=cost;
        if(s.mode===CASCADE) cascade(s);
        else if(mining(s.mode)) excavate(s,i);
        else {
            let delay=0;
            s.slide=s.pos;
            for(let j=i;j>=0 && s.board[j]!=="#";j=next(j,s.aim,s.width,s.height)) {
                delay+=2;
                if(gem(s.board[j])) remove(s,j,delay);
                walk(s,j);
                if(s.won) break;
            }
        }
    }
    function input(s,key) {
        s.message="";
        s.effects=[];
        s.falls=[];
        s.slide=null;
        if(key==="start") { Object.assign(s,create(s.mode,s.level,s.sample)); return; }
        if(key==="b") {
            if(s.history.length) Object.assign(s,s.history.pop(),{won:false});
            else s.message="NO CUTS TO UNDO";
            return;
        }
        if(s.won) return;
        if(key==="a") return fire(s);
        const d=s.width===1
            ?(key==="up"?-1:key==="down"?1:0)
            :(key==="up"?-s.width:key==="down"?s.width:dirs[key]);
        if(!d) return;
        s.aim=d;
        const i=next(s.pos,d,s.width,s.height);
        if(i<0) return;
        if(s.mode===CASCADE) s.pos=i;
        else if(mining(s.mode) && [".",">"].includes(s.board[i])) walk(s,i);
    }
    const api={viewport,target,mining,terrain,SLIDE,CASCADE,levels,modes,create,input,count,gem,next,dirs,W,H};
    if(typeof module!=="undefined") module.exports=api;
    else root.Puzzles=api;
})(globalThis);
