(function(){
    "use strict";
    const G=Puzzles;
    const {pixels,p,box,disc,line,text,center,gem,brackets,sparkle,present}=pixelScreen(document.getElementById("puzzle"),{8:"#cc66ff",16:"#ff88cc"});

    const shade=[11,7,5,14,12];
    // Latitude rings from tools/art/planet.lowpoly, north to south.
    const {crust,frames,first,turn}=window.CorewardTiles;
    const sprites=frames.map(frame=>Uint8Array.from(frame,c=>parseInt(c,16)||0));
    // Nearest source pixel at each tile scale, shared by both axes.
    const samples=Array.from({length:14},(_,size)=>
        Array.from({length:size-1},(_,i)=>Math.floor((i*11+5)/(size-1))));
    let lastState=null, lastGems=null, lastWon=false, portalStart=-10000, winStart=-1;
    // Cache the orthographic projection. Only the longitude changes each tick.
    const globe=[];
    for(let y=-42;y<=42;y++) {
        const radius=Math.sqrt(43*43-y*y);
        const band=Math.max(0,Math.min(11,Math.floor(6+Math.asin(y/43)/.24)));
        for(let x=1-Math.ceil(radius);x<radius;x++) {
            const longitude=20+10*Math.asin(x/radius)/Math.PI;
            globe.push({x:64+x,y:56+y,band,longitude});
        }
    }
    function planet(s,solved,t) {
        for(let i=0;i<100;i++) p(i*31%128,12+i*i%86,i%7?2:12);
        const turn=(t%480)/24;
        for(const {x,y,band,longitude} of globe) {
            const sector=Math.floor(longitude+turn)%20;
            p(x,y,crust[band][sector]);
        }
        gem(64,56,5,13);
        [[-32,-28],[32,-28],[0,42],[-40,13],[40,13]].forEach(([dx,dy],m)=>{
            line(64,56,64+dx,56+dy,0,3);
            line(64,56,64+dx,56+dy,shade[m]);
            for(let l=0;l<3;l++) {
                const x=Math.round(64+dx*(1-l*.32)),y=Math.round(56+dy*(1-l*.32));
                disc(x,y,6,0);
                if(solved&(1<<(3*m+l))) disc(x,y,5,5);
                text(x-1,y-2,l+1,solved&(1<<(3*m+l))?0:shade[m]);
                if(m===s.mode&&l===s.level) brackets(x,y,7,t%45<30?15:14);
            }
        });
        center(3,G.modes[s.mode],shade[s.mode]);
        center(108,(s.level+1)+"  "+G.levels[s.mode][s.level].name);
        center(119,"Z PLAY  C BACK",14);
    }
    function drawSprite(x,y,size,i,v,t,open) {
        let index=first[v];
        if(index===undefined) return;
        const spin=index>=7 && t!==null;
        const tick=t===null?0:t%160, phase=tick+i*7;
        if(spin) index+=turn[Math.floor(phase/5)&15];
        if(v===">" && open) index+=Math.floor(tick/5)%3;
        const frame=sprites[index];
        const n=size-1, sample=samples[size];
        for(let j=0;j<n;j++) {
            const row=sample[j];
            for(let k=0;k<n;k++) {
                const c=frame[row*11+sample[k]];
                if(c) p(x+k,y+j,v===">" && !open && c===5?12:c);
            }
        }
        if(spin && (i*11+tick)%160<4) sparkle(x+3,y+3,15);
    }
    function drawTile(xy,i,v,t,open,drop=0) {
        const [x,y]=xy(i);
        drawSprite(x-5,y-5+drop,12,i,v,t,open);
    }
    function board(s,t,age,fx={},perfect=false) {
        const n=G.count(s), m=s.mode, mining=G.mining(m);
        const view=G.viewport(s), w=s.width;
        const xy=i=>[16+(i%w-view.x)*12,21+(Math.floor(i/w)-view.y)*12];
        const visible=i=>i%w>=view.x&&i%w<view.x+9&&Math.floor(i/w)>=view.y&&Math.floor(i/w)<view.y+8;
        const tile=(...args)=>drawTile(xy,...args);
        const target=mining?G.target(s):null;
        const energyInk=mining&&n>0&&s.left<=1?(t&15)<8?7:14:14;
        text(3,3,(mining?"ENERGY ":m===G.SLIDE?"SLIDES ":"CUTS ")+s.left,energyInk);
        center(3,s.sample?s.sample.profile:(m+1)+"-"+(s.level+1),shade[m]);
        text(91,3,"GEMS "+n,11);
        box(0,11,128,1,2);
        const fall=s.falls[Math.floor(age/14)];
        const board=fall?fall.board:s.board;
        for(let i=0;i<board.length;i++) {
            if(!visible(i)) continue;
            tile(i,board[i],t,!n);
        }
        if(fall) for(const piece of fall.pieces) {
            const fraction=Math.max(0,(age%14-3)/10);
            tile(piece.from,piece.tile,t,false,Math.round((piece.to-piece.from)/9*12*fraction*fraction));
        }
        if(mining) {
            target.hit.forEach((i,index)=>{
                if(!visible(i)) return;
                const [u,v]=xy(i);
                // Ripple the predicted chain in its deterministic footprint order.
                const phase=(Math.floor((t%160)/2)+12-((index*2)%12))%12;
                brackets(u,v,5,phase<6?14:6);
            });
        }
        if(!n) {
            const exit=s.board.indexOf(">"), col=exit%w, row=Math.floor(exit/w);
            if(exit>=0&&!visible(exit)) {
                const cx=16+(col-view.x)*12, cy=21+(row-view.y)*12;
                if(col<view.x) box(10,Math.max(16,Math.min(107,cy)),2,3,5);
                else if(col>=view.x+9) box(116,Math.max(16,Math.min(107,cy)),2,3,5);
                if(row<view.y) box(Math.max(11,Math.min(114,cx)),15,3,2,5);
                else if(row>=view.y+8) box(Math.max(11,Math.min(114,cx)),109,3,2,5);
            }
        }
        if(m!==G.CASCADE) {
            let [x,y]=xy(s.pos);
            const dx=s.aim%w,dy=Math.trunc(s.aim/w);
            const cutting=mining && s.effects.length && age<10;
            if(cutting) {
                // Bore into the face, shaving the block away from the entry side.
                const depth=Math.round(12*(1-age/10));
                tile(s.pos,s.effects[0].tile,t,false);
                const extent=12-depth;
                box(x-6+(dx<0?depth:0),y-6+(dy<0?depth:0),dx?extent:12,dy?extent:12,0);
                x-=dx*depth;
                y-=dy*depth;
            }
            if(s.slide!==null) {
                const [u,v]=xy(s.slide);
                const f=Math.min(1,age*6/(Math.abs(x-u)+Math.abs(y-v)));
                x=Math.round(u+(x-u)*f);
                y=Math.round(v+(y-v)*f);
            }
            // The left-facing menu profile rotates with the aim. Only the bit flashes.
            const idleSpin=(t%160)%96;
            const bitPhase=cutting?t>>1:idleSpin<8?idleSpin>>1:0;
            const rig=sprites[sprites.length-1];
            const rejectAge=t-(fx.rejectAt??-10000);
            const shake=rejectAge>=0&&rejectAge<6?(rejectAge&1?1:-1):0;
            for(let i=0;i<121;i++) {
                let color=rig[i];
                if(!color) continue;
                let u=i%11-5, v=Math.floor(i/11)-5;
                if(u < -1 && (bitPhase&1)) color=color===12?15:12;
                if(dx>0 || dy>0) u=-u;
                p(x+(dx?u:v)+shake,y+(dx?v:u),color);
            }
            let dest=G.next(s.pos,s.aim,w,s.height);
            if(m===G.SLIDE) {
                let i=dest;
                while(i>=0&&s.board[i]!=="#") {
                    dest=i;
                    const [u,v]=xy(i);
                    if(s.board[i]===".") box(u-1,v-1,2,2,14);
                    i=G.next(i,s.aim);
                }
            }
            if(dest>=0&&!cutting) brackets(...xy(dest),6,s.board[dest]==="#" || (mining&&target.cost>s.left)?7:14);
        } else brackets(...xy(s.pos),6,t%45<32?14:15);
        for(const e of s.effects) {
            if(!visible(e.i)) continue;
            const a=age-e.delay;
            if(a>=15) continue;
            const [x,y]=xy(e.i);
            if(a<0) { if(m!==G.CASCADE) tile(e.i,e.tile,t,false); continue; }
            const color=({s:10,r:7,g:5,a:8,t:13,q:7,w:11,d:3,o:12,"+":4})[e.tile]||14;
            for(let k=0;k<4;k++) {
                const angle=e.i*.37+k*Math.PI/2;
                const distance=1+a*.65;
                p(Math.round(x+Math.cos(angle)*distance),Math.round(y+Math.sin(angle)*distance),k%2?color:14);
            }
        }
        const undoAge=t-(fx.undoAt??-10000);
        if(undoAge>=0&&undoAge<6) for(const i of fx.undoCells||[]) if(visible(i)) sparkle(...xy(i),15);
        const portalAge=t-portalStart;
        if(portalAge>=0&&portalAge<16) {
            const exit=s.board.indexOf(">"), [x,y]=xy(exit);
            if(exit>=0&&visible(exit)) {
                const radius=1+Math.floor(portalAge/4);
                sparkle(x,y,15);
                for(let d=-radius;d<=radius;d++) {
                    p(x+d,y,15); p(x,y+d,15);
                }
                p(x-radius,y,5);p(x+radius,y,5);p(x,y-radius,5);p(x,y+radius,5);
            }
        }
        const stuck=!s.left && (!mining||n>0);
        box(0,112,128,16,0);
        let hint=m===G.SLIDE?"AIM THEN Z TO SLIDE":"SELECT A GROUP  Z CUT";
        if(mining) {
            const {cost,name,hit}=target;
            const preview = s.sample?.slot < 26
                ? "  GEMS " + hit.filter(i => G.gem(s.board[i])).length
                : "  CLEAR " + hit.length;
            hint=!Number.isFinite(cost)?"BEDROCK":cost===0?"MOVE FREE":
                "Z "+name+"  COST "+cost+(hit.length ? preview : "");
        }
        center(113,s.message||(stuck?"X UNDO  ENTER RETRY":hint),stuck?7:15);
        center(122,!n&&mining?"REACH THE GREEN EXIT":"X UNDO   C PLANET",!n&&mining?5:12);
        if(s.won && age>=Math.max(0,...s.effects.map(e=>e.delay+10))) {
            const entrance=Math.min(10,Math.max(0,t-winStart));
            const h=Math.round(42*entrance/10), top=63-Math.floor(h/2);
            box(11,top,106,h,5);box(12,top+1,104,Math.max(0,h-2),0);
            if(entrance>=6) {
                center(49,perfect?"PERFECT":"PUZZLE SOLVED",5);
                center(61,(s.sample||G.levels[m][s.level]).name,15);
                center(73,"Z NEXT   C PLANET",14);
            }
        }
    }
    function fullMap(s) {
        const {width:w,height:h}=s;
        const size=Math.floor(Math.min(13,124/w,104/h));
        const left=Math.floor((128-w*size)/2), top=Math.floor((128-h*size)/2);
        const r=Math.floor((size-2)/2);
        const n=G.count(s);
        text(3,3,"ENERGY "+s.left,14);
        center(3,"FULL MAP",15);
        text(91,3,"GEMS "+n,11);
        s.board.forEach((v,i)=>{
            const u=left+i%w*size, a=top+Math.floor(i/w)*size;
            const x=u+r,y=a+r;
            const inset=size===12?1:0;
            drawSprite(u+inset,a+inset,size,i,v,null,!n);
            if(i===s.pos) {
                box(x-r,y-r,2*r+1,2*r+1,13);
                box(x-r+1,y-1,2*r-1,3,0);
                box(x-r+1,y,2*r-1,1,15);
            }
        });
        center(120,"M OR X  BACK TO DRILL",14);
    }
    window.drawPuzzle=(s,map,solved,t,age,overview,fx)=>{
        const gems=s?G.count(s):null;
        if(s!==lastState) { lastState=s; lastGems=gems; lastWon=!!s?.won; winStart=s?.won?t-10:-1; portalStart=-10000; }
        else if(s) {
            if(lastGems>0&&gems===0&&G.mining(s.mode)) portalStart=t;
            if(s.won&&!lastWon) winStart=t;
            if(gems>0) portalStart=-10000;
            lastGems=gems; lastWon=s.won;
        }
        const sample=s?.sample;
        const minimum=sample?.minimum??(sample?.collection==="bonus"&&sample.profile==="Expert"&&
            sample.slot>=26&&sample.slot<=48?9:null);
        const perfect=!!s?.won&&Number.isFinite(minimum)&&sample.limit-s.left===minimum;
        pixels.fill(0);
        if(map) planet(map,solved,t);
        else if(overview) fullMap(s);
        else board(s,t,age,fx,perfect);
        present();
    };
})();
