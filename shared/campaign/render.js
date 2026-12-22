(function(){
    "use strict";
    const G=Puzzles;
    const {pixels,p,box,disc,line,text,center,gem,brackets,sparkle,present}=pixelScreen(document.getElementById("puzzle"),{8:"#cc66ff",16:"#ff88cc"});

    const shade=[11,7,5,14,12];
    function planet(s,solved,t) {
        for(let i=0;i<100;i++) p(i*31%128,12+i*i%86,i%7?2:12);
        for(let y=13;y<=99;y++) for(let x=21;x<=107;x++) {
            const u=x-64,v=y-56,r=Math.hypot(u,v);
            const d=r+1.6*Math.sin(Math.atan2(v,u)*8+r*.2)+x*y%3;
            if(r<43) p(x,y,r>42?11:d>36?3:d>32?2:d>27?1:d>25?4:d>17?2:d>11?6:d>6?7:14);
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
    // Hex palette indices match the handheld crystal faces.
    const faces={
        a:[
            "...88888...",
            "..8FF8888..",
            ".8F8844488.",
            "8884FFF4488",
            "884F444F448",
            "84F444FFF48",
            "8444444F448",
            ".844444448.",
            ".488444884.",
            "..4488844..",
            "....444...."
        ],
        t:[
            ".....F.....",
            "....EFE....",
            "D...EFE...D",
            "FE.DDED.DEF",
            "FED.DED.DEF",
            "DEEDDEDDDED",
            ".DEEDEDEED.",
            "..DEEEEED..",
            "...DDDDD...",
            "....6D6....",
            ".....6....."
        ],
        q:[
            ".77.....77.",
            "7FF7...7FF7",
            "7F887.788F7",
            ".788878887.",
            "..788F887..",
            "...7FFF7...",
            "..678F876..",
            ".678878876.",
            "67887.78876",
            "6776...6776",
            ".66.....66."
        ],
        w:[
            "BFFB...BFFB",
            "BFFB...BFFB",
            "BFAAB.BFAB9",
            "ABBAABFAB99",
            ".9ABAFAA99.",
            "..99BFA99..",
            "...9BFA9...",
            "...9BFA9...",
            "....BA9....",
            "....BA9....",
            ".....9....."
        ],
    };
    const crystalColors={a:8,t:13,q:7,w:11};
    function drawCrystal(x,y,tile,r) {
        if(r<2) {
            box(x-r,y-r,2*r+1,2*r+1,crystalColors[tile]);
            if(r) p(x,y,15);
            return;
        }
        const sample=i=>Math.round(i*5/r);
        for(let j=0;j<=2*r;j++) for(let i=0;i<=2*r;i++) {
            const c=faces[tile][sample(j)][sample(i)];
            if(c!==".") p(x+i-r,y+j-r,parseInt(c,16));
        }
    }
    function drawTile(xy,i,v,t,open,drop=0) {
        const [x,base]=xy(i),y=base+drop;
        if(v==="d") {
            box(x-6,y-6,12,12,1);
            box(x-5,y-5,11,11,2);
            box(x-5,y-5,10,1,3);
            p(x-3+i%6,y+1,3);
            p(x+2,y-2+i%5,1);
        } else if(v==="o") {
            box(x-5,y-5,11,11,3);
            box(x-4,y-5,9,1,12);
            line(x-4,y+1,x-1,y-2,2);
            line(x,y+3,x+3,y,2);
        } else if(v==="#") {
            box(x-5,y-5,11,11,1);
            for(let j=-4;j<=4;j+=4) box(x+j,y-4,2,9,3);
        } else if(v==="+") {
            box(x-5,y-5,11,11,4); line(x-4,y+1,x+1,y-4,12);
            line(x,y+4,x+4,y,2); line(x-4,y+4,x+4,y-4,2);
        } else if(v===">") {
            brackets(x,y,5,open?5:12);
            for(let j=-3;j<=3;j++) box(x+j,y+1-Math.abs(j),1,2,open?5:12);
        } else if(v==="s") gem(x,y,5,9);
        else if(v==="r") {disc(x,y,5,6);disc(x,y,4,7);sparkle(x-1,y-1,15);}
        else if(v==="g") {
            box(x-4,y-4,9,9,5); box(x-2,y-2,5,5,1); p(x-3,y-3,15);
        } else if(faces[v]) drawCrystal(x,y,v,5);
        else p(x,y,2);
        if(!faces[v]&&G.gem(v) && (i*7+t)%159<4) sparkle(x-2,y-2,15);
    }
    function board(s,t,age) {
        const n=G.count(s), m=s.mode, mining=G.mining(m);
        const view=G.viewport(s), w=s.width;
        const xy=i=>[16+(i%w-view.x)*12,21+(Math.floor(i/w)-view.y)*12];
        const visible=i=>i%w>=view.x&&i%w<view.x+9&&Math.floor(i/w)>=view.y&&Math.floor(i/w)<view.y+8;
        const tile=(...args)=>drawTile(xy,...args);
        const target=mining?G.target(s):null;
        text(3,3,(mining?"ENERGY ":m===G.SLIDE?"SLIDES ":"CUTS ")+s.left,14);
        center(3,s.sample?s.sample.profile:(m+1)+"-"+(s.level+1),shade[m]);
        text(91,3,"GEMS "+n,11);
        box(0,11,128,1,2);
        const fall=s.falls[Math.floor(age/14)];
        const board=fall?fall.board:s.board;
        for(let i=0;i<board.length;i++) {
            if(!visible(i)) continue;
            tile(i,board[i],t,!n);
            if(mining && board[i]==="s") {
                const [x,y]=xy(i);
                if(board[G.next(i,1,w,s.height)]==="s") box(x+4,y-1,5,3,10);
                if(board[G.next(i,w,w,s.height)]==="s") box(x-1,y+4,3,5,10);
            }
        }
        if(fall) for(const piece of fall.pieces) {
            const fraction=Math.max(0,(age%14-3)/10);
            tile(piece.from,piece.tile,t,false,Math.round((piece.to-piece.from)/9*12*fraction*fraction));
        }
        if(mining) {
            for(const i of target.hit) {
                if(!visible(i)) continue;
                const [u,v]=xy(i);
                brackets(u,v,5,t%36<25?14:13);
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
            box(x-4,y-4,9,9,13); box(x-4,y-4,9,1,14);
            box(x-3,y-2,7,5,0); box(x-2,y-1,5,2,10); p(x-2,y-1,15);
            for(let j=0;j<4;j++) for(let k=j-3;k<=3-j;k++) p(x+dx*(4+j)+dy*k,y+dy*(4+j)+dx*k,(j+(cutting?age:0))%2?12:15);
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
            for(let k=0;k<6;k++) {
                const angle=e.i+k*1.047;
                const color=crystalColors[e.tile]||({s:10,r:7,g:5,a:4,d:3,o:12,"+":4})[e.tile]||14;
                box(x+Math.cos(angle)*a*.7,y+Math.sin(angle)*a*.7,2,2,k%2?color:14);
            }
        }
        const stuck=!s.left && (!mining||n>0);
        box(0,112,128,16,0);
        let hint=m===G.SLIDE?"AIM THEN Z TO SLIDE":"SELECT A GROUP  Z CUT";
        if(mining) {
            const {cost,name,hit}=target;
            hint=!Number.isFinite(cost)?"BEDROCK":cost===0?"MOVE FREE":
                "Z "+name+"  COST "+cost+(hit.length?"  CLEAR "+hit.length:"");
        }
        center(113,s.message||(stuck?"X UNDO  ENTER RETRY":hint),stuck?7:15);
        center(122,!n&&mining?"REACH THE GREEN EXIT":"X UNDO   C PLANET",!n&&mining?5:12);
        if(s.won && age>=Math.max(0,...s.effects.map(e=>e.delay+10))) {
            box(11,42,106,42,5);box(12,43,104,40,0);
            center(49,"PUZZLE SOLVED",5);
            center(61,(s.sample||G.levels[m][s.level]).name,15);
            center(73,"Z NEXT   C PLANET",14);
        }
    }
    function fullMap(s) {
        const {width:w,height:h}=s;
        const size=Math.floor(Math.min(124/w,104/h));
        const left=Math.floor((128-w*size)/2), top=Math.floor((128-h*size)/2);
        const r=Math.floor((size-2)/2), rock={"#":1,d:2,o:3,"+":4};
        const n=G.count(s);
        text(3,3,"ENERGY "+s.left,14);
        center(3,"FULL MAP",15);
        text(91,3,"GEMS "+n,11);
        s.board.forEach((v,i)=>{
            const u=left+i%w*size, a=top+Math.floor(i/w)*size;
            const x=u+r,y=a+r;
            if(rock[v]) {
                box(u,a,size-1,size-1,rock[v]);
                if(v==="+") line(x-r,y+r,x+r,y-r,12);
                if(v==="o") box(u+1,a,size-3,1,12);
            } else if(v==="s") {
                for(let j=-r;j<=r;j++) {
                    const half=r-Math.abs(j);
                    box(x-half,y+j,2*half+1,1,10);
                }
            } else if(v==="r") disc(x,y,r,7);
            else if(v==="g") {
                box(x-r,y-r,2*r+1,2*r+1,5);
                box(x-1,y-1,3,3,0);
            } else if(faces[v]) drawCrystal(x,y,v,r);
            else if(v===">") {
                const color=n?15:5;
                line(x-r,y+r,x,y-r,color);
                line(x,y-r,x+r,y+r,color);
            }
            if(i===s.pos) {
                box(x-r,y-r,2*r+1,2*r+1,13);
                box(x-r+1,y-1,2*r-1,3,0);
                box(x-r+1,y,2*r-1,1,15);
            }
        });
        center(120,"M OR X  BACK TO DRILL",14);
    }
    window.drawPuzzle=(s,map,solved,t,age,overview)=>{
        pixels.fill(0);
        if(map) planet(map,solved,t);
        else if(overview) fullMap(s);
        else board(s,t,age);
        present();
    };
})();
