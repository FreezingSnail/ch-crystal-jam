(function () {
    "use strict";
    const G=Expedition;
    const {pixels,p,box,disc,line,text,center,gem,brackets,sparkle,present}=pixelScreen(document.getElementById("game"));
    function planet(s,t) {
        const r=s.region, color=[11,8,5][r], lock=G.lock(s,r,s.depth);
        const ready=s.gear.some((lv,i)=>s.bank[i]>=G.cost(lv));
        gem(6,5,3,9); text(12,3,s.bank[0],11);
        gem(41,5,3,6); text(47,3,s.bank[1],8);
        text(80,3,ready?"X UPGRADE!":"X WORKSHOP",ready?14:12);
        for(let i=0;i<68;i++) p(i*47%77,13+(i*i*17)%71,i%7?2:12);
        sparkle(7,15,12); sparkle(71,76,3);
        for(let y=14;y<=82;y++) for(let x=5;x<=73;x++) {
            const u=x-39,v=y-48,radius=Math.hypot(u,v),a=Math.atan2(v,u);
            const d=radius+Math.sin(a*9+radius*.3)+(x*y%5)*.3;
            if(radius<34) p(x,y,radius>33?12:d>27?3:d>25?2:d>20?1:d>18?4:d>13?2:d>9?6:d>6?7:d>4?13:14);
        }
        gem(39,48,3,13);
        [[16,25,9],[62,25,6],[39,80,3]].forEach(([x,y,c],i)=>{
            const a=s.sites[i],deep=i!==2;
            const dx=(39-x)/2,dy=(48-y)/2;
            for(let k=0;k<4;k++) gem(Math.round(x+dx*.6+(k%2?8:-8)),Math.round(y+dy*.6+k*3),2,c);
            const board=a.boards[a.layer];
            const cleared=board?board.dug.reduce((n,b)=>n+b.toString(2).split("1").length-1,0):0;
            const progress=(a.layer+cleared/G.N)/a.boards.length;
            line(x,y,39,48,0,2);
            if(progress) line(x,y,x+dx*2*progress,y+dy*2*progress,i===2?5:c+1,1);
            disc(x,y,6,0);
            if(deep) {
                gem(x,y,4,c);
                disc(x+dx,y+dy,4,0);
                gem(x+dx,y+dy,2,c);
            } else disc(x,y,3,5);
            if(i===r) brackets(x+dx*s.depth,y+dy*s.depth,s.depth?5:7,t%60<45?14:15);
        });
        text(81,15,"DEPTH",12);
        G.depths[r].forEach((name,d)=>{
            const y=24+d*24, selected=s.depth===d, blocked=G.lock(s,r,d);
            box(78,y,49,21,selected?3:1);
            if(selected) box(78,y,2,21,14);
            text(83,y+4,name,selected?15:12);
            text(83,y+12,blocked?"LOCKED":d<s.sites[r].layer?"REPLAY":s.sites[r].boards[d].dug.some(Boolean)?"RESUME":"OPEN",blocked?8:5);
        });
        text(81,75,"ENERGY "+G.capacity(s),14);
        box(0,88,128,40,1);
        center(92,G.regions[r]+" / "+G.depths[r][s.depth],color);
        center(102,lock||("Z "+(G.replay(s)?"REPLAY":"LAUNCH")+"   ROCK COST "+(4-s.gear[1])),lock?14:15);
        center(113,"LEFT / RIGHT  REGION",12);
        center(121,"UP / DOWN  DEPTH",14);
    }
    const xy=i=>[14+i%11*10,15+Math.floor(i/11)*10];
    function board(s,t,age) {
        const a=G.site(s), left=G.remaining(s);
        text(3,2,s.energy+"/"+G.capacity(s),14);
        for(let k=0;k<G.capacity(s);k++) box(26+k*2,2,1,5,k<s.energy?14:2);
        text(82,2,"BEACONS "+left,11);
        for(let i=0;i<G.N;i++) {
            const [x,y]=xy(i), v=G.cell(s,i);
            if(v===" ") { p(x-2,y+2,1); continue; }
            box(x-5,y-5,10,10,1);
            if(v==="." || v==="#") {
                const c=v==="#"?4:2;
                box(x-4,y-4,9,9,c);
                box(x-4,y-4,8,1,v==="#"?8:3);
                p(x-3+i%6,y-1,1); p(x+1,y+2,3);
                if(v==="#") { line(x-3,y+2,x+2,y-3,2); line(x,y+3,x+3,y,2); }
            } else if(v==="|") {
                for(let k=-3;k<=3;k+=3) box(x+k,y-4,2,9,3);
            } else if(v==="s"||v==="r") {
                if(v==="s") {
                    if(i%11!==10 && G.cell(s,i+1)==="s") box(x,y-1,6,3,10);
                    if(i%11 && G.cell(s,i-1)==="s") box(x-5,y-1,5,3,10);
                    if(G.cell(s,i+11)==="s") box(x-1,y,3,5,10);
                    if(G.cell(s,i-11)==="s") box(x-1,y-5,3,5,10);
                    gem(x,y,4,9);
                } else { disc(x,y,4,6); disc(x,y,3,7); sparkle(x,y,8); }
                if((i*19+t)%150<5) sparkle(x-1,y-2,15);
            } else if(v==="+") {
                box(x-3,y-1,7,3,5); box(x-1,y-3,3,7,5);
            } else if(v==="!") {
                brackets(x,y,4,13); sparkle(x,y,t%50<25?14:15);
            } else if(v==="=") {
                brackets(x,y,4,left?12:5);
                for(let k=-2;k<=2;k++) p(x+k,y+2-Math.abs(k),left?12:5);
            }
        }
        const [x,y]=xy(a.pos), dx=s.aim%11,dy=Math.trunc(s.aim/11);
        box(x-4,y-4,9,9,0); box(x-3,y-3,7,7,13); box(x-3,y-3,7,1,14);
        box(x-2,y-2,5,4,0); box(x-1,y-1,3,2,10); p(x-1,y-1,15);
        for(let k=0;k<3;k++) for(let j=k-2;j<=2-k;j++) p(x+dx*(4+k)+dy*j,y+dy*(4+k)+dx*j,15);
        if(age<18) for(const i of s.effect) {
            const [u,v]=xy(i);
            for(let k=0;k<4;k++) {
                const angle=i+k*1.57, r=age*.55;
                p(u+Math.cos(angle)*r,v+Math.sin(angle)*r,k%2?15:14);
            }
        }
        const target=G.next(a.pos,s.aim),v=G.cell(s,target);
        if(target>=0) brackets(...xy(target),5,t%40<30?14:15);
        const hint={".":"DIRT 1","#":"ROCK "+(4-s.gear[1]),"|":"BEDROCK","s":"VEIN 1","r":"BLAST 1",
            "+":"CHARGE +4","!":"BEACON 1","=":left?"EXIT LOCKED":"EXIT 1"," ":"MOVE FREE"};
        center(112,s.message||(!s.energy?"C RETURN  X UNDO":"Z  "+hint[v]),s.message?14:15);
        if(s.sites[0].layer || s.sites[1].layer) {
            gem(6,123,3,9); text(12,121,s.bank[0],11);
            gem(42,123,3,6); text(48,121,s.bank[1],8);
            if(s.clock===0 && s.effect.length && age<60)
                text(77,121,"MINE +"+G.production(s,0)+"B +"+G.production(s,1)+"R",5);
            else text(77,121,"PAYOUT IN "+(4-s.clock),14);
        } else center(121,"X UNDO   C RETURN",12);
    }
    function menu(s) {
        center(7,"RIG WORKSHOP",14);
        for(let i=0;i<2;i++) {
            const y=21+i*37,n=G.cost(s.gear[i]);
            box(4,y,120,34,s.cursor===i?2:1);
            gem(13,y+10,5,i?6:9);
            text(23,y+5,(i?"DRILL":"BATTERY")+" LV "+(1+s.gear[i]),i?8:11);
            const value=i?4-s.gear[1]:G.capacity(s);
            text(23,y+14,(i?"ROCK ":"ENERGY ")+value+(n?" TO "+(value+(i?-1:2)):""));
            text(23,y+23,n?"COST "+n+"  HAVE "+s.bank[i]:"MAX LEVEL",14);
        }
        center(101,s.message||"UP / DOWN TO SELECT",11);
        center(115,"Z BUY    X BACK");
    }
    function draw(s,t,age) {
        pixels.fill(0);
        if(s.scene==="map") planet(s,t);
        else if(s.scene==="shop") menu(s);
        else if(s.scene==="dig") board(s,t,age);
        else {
            const win=s.scene==="win", paused=s.scene==="pause";
            if(paused) board(s,t,age); else planet(s,t);
            box(3,32,122,64,14); box(4,33,120,62,0);
            center(41,win?"CORE REACHED":paused?"PAUSED":s.repeatClear?"REPLAY COMPLETE":"MINE ONLINE",14);
            center(55,win?s.turns+" CUTS":paused?"LIGHT ALL BEACONS":"+"+G.production(s,s.region)+(s.region?" RED":" BLUE")+" EVERY 4 CUTS",11);
            center(66,win?s.trips+" TRIPS":paused?"THEN DIG TO THE EXIT":s.repeatClear?"HAUL BANKED":s.sites[s.region].layer===1?(s.region?"BLAST BIT EARNED":"COOLING FINS EARNED"):"DEEP MINE ONLINE");
            center(82,paused?"ENTER  RESUME":"Z  PLANET",14);
        }
        present();
    }
    window.drawExpedition=draw;
})();
