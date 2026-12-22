window.pixelScreen=function(canvas,overrides) {
    "use strict";
    const palette=["#080e24","#141c38","#28335a","#445184","#72518b","#42db93",
        "#aa244e","#ff4860","#ffae9b","#1863c7","#24cffc","#b7ffff","#93a3c9","#ff922c","#ffdf59","#fffbee"];
    for(const [i,color] of Object.entries(overrides||{})) palette[Number(i)]=color;
    const pixels=new Uint8Array(128*128);
    const screen=canvas.getContext("2d",{alpha:false});
    const image=screen.createImageData(128,128);
    const rgb=palette.map(h=>[1,3,5].map(i=>17*Math.round(parseInt(h.slice(i,i+2),16)/17)));
    // Same 3x5 bitmap alphabet as the drilling prototype.
    const FONT = {
        "0": ["111", "101", "101", "101", "111"],
        "1": ["010", "110", "010", "010", "111"],
        "2": ["111", "001", "111", "100", "111"],
        "3": ["111", "001", "111", "001", "111"],
        "4": ["101", "101", "111", "001", "001"],
        "5": ["111", "100", "111", "001", "111"],
        "6": ["111", "100", "111", "101", "111"],
        "7": ["111", "001", "001", "001", "001"],
        "8": ["111", "101", "111", "101", "111"],
        "9": ["111", "101", "111", "001", "111"],
        A: ["010", "101", "111", "101", "101"],
        B: ["110", "101", "110", "101", "110"],
        C: ["011", "100", "100", "100", "011"],
        D: ["110", "101", "101", "101", "110"],
        E: ["111", "100", "110", "100", "111"],
        F: ["111", "100", "110", "100", "100"],
        G: ["011", "100", "101", "101", "011"],
        H: ["101", "101", "111", "101", "101"],
        I: ["111", "010", "010", "010", "111"],
        J: ["001", "001", "001", "101", "010"],
        K: ["101", "101", "110", "101", "101"],
        L: ["100", "100", "100", "100", "111"],
        M: ["10001", "11011", "10101", "10001", "10001"],
        N: ["101", "111", "111", "111", "101"],
        O: ["010", "101", "101", "101", "010"],
        P: ["110", "101", "110", "100", "100"],
        Q: ["011", "101", "101", "110", "011"],
        R: ["110", "101", "110", "101", "101"],
        S: ["011", "100", "010", "001", "110"],
        T: ["111", "010", "010", "010", "010"],
        U: ["101", "101", "101", "101", "111"],
        V: ["101", "101", "101", "101", "010"],
        W: ["10001", "10001", "10101", "11011", "10001"],
        X: ["101", "101", "010", "101", "101"],
        Y: ["101", "101", "010", "010", "010"],
        Z: ["111", "001", "010", "100", "111"],
        " ": ["000", "000", "000", "000", "000"],
        "/": ["001", "001", "010", "100", "100"],
        ":": ["000", "010", "000", "010", "000"],
        "-": ["000", "000", "111", "000", "000"],
        ".": ["000", "000", "000", "000", "010"],
        "!": ["010", "010", "010", "000", "010"],
        "?": ["110", "001", "010", "000", "010"],
        "+": ["000", "010", "111", "010", "000"],
        "%": ["101", "001", "010", "100", "101"],
        "=": ["000", "111", "000", "111", "000"],
    };
    function p(x,y,c) {
        x=Math.round(x); y=Math.round(y);
        if(x>=0&&y>=0&&x<128&&y<128) pixels[x+128*y]=c;
    }
    function box(x,y,w,h,c) {
        for(let i=0;i<w;i++) for(let j=0;j<h;j++) p(x+i,y+j,c);
    }
    function disc(x,y,r,c) {
        for(let i=-r;i<=r;i++) for(let j=-r;j<=r;j++) if(i*i+j*j<=r*r) p(x+i,y+j,c);
    }
    function line(x,y,a,b,c,r=0) {
        const n=Math.ceil(Math.max(Math.abs(x-a),Math.abs(y-b)))||1;
        for(let i=0;i<=n;i++) disc(x+(a-x)*i/n,y+(b-y)*i/n,r,c);
    }
    function text(x,y,str,c=15) {
        for(const a of String(str).toUpperCase()) {
            const f=FONT[a]||FONT["?"];
            f.forEach((row,j)=>{for(let i=0;i<row.length;i++) if(row[i]==="1") p(x+i,y+j,c);});
            x+=f[0].length+1;
        }
    }
    function center(y,str,c) {
        const w=[...str.toUpperCase()].reduce((n,a)=>n+(FONT[a]||FONT["?"])[0].length+1,0);
        text(Math.round((129-w)/2),y,str,c);
    }
    function gem(x,y,r,c) {
        for(let i=-r;i<=r;i++) for(let j=-r;j<=r;j++)
            if(Math.abs(i)+Math.abs(j)<=r) p(x+i,y+j,c+(i<0&&j<=0?2:j>0&&i>=0?0:1));
        p(x-1,y-r+1,15);
    }
    function brackets(x,y,r,c) {
        for(const i of [-1,1]) for(const j of [-1,1]) {
            line(x+r*i,y+r*j,x+(r-2)*i,y+r*j,c);
            line(x+r*i,y+r*j,x+r*i,y+(r-2)*j,c);
        }
    }
    function sparkle(x,y,c) {
        box(x-2,y,5,1,c); box(x,y-2,1,5,c); p(x,y,15);
    }
    const AMETHYST=["...lllll...","..hwvvvvl..",".hlvvvvvvl.","lhvwwwwwvvl","lvvvvvvwvvl","lvvvvwvwvwv","lvvvvvwwwvv","lvvvvvvwvvv",".lvvvvvvvd.","..lvvvvvd..","...ddddd..."];
    function amethyst(x,y,size=11) {
        const r=Math.floor(size/2);
        if(r<=2){box(x-r,y-r,2*r+1,2*r+1,8);p(x-r,y-r,0);p(x+r,y+r,0);p(x,y,15);return;}
        const colors={l:8,h:12,v:4,d:1,w:15};
        for(let yy=-r;yy<=r;yy++)for(let xx=-r;xx<=r;xx++){
            const sx=Math.floor(((xx+r)*10+r)/(2*r)),sy=Math.floor(((yy+r)*10+r)/(2*r));
            const c=AMETHYST[sy][sx];if(c!==".")p(x+xx,y+yy,colors[c]);
        }
    }
    function present() {
        for(let i=0;i<pixels.length;i++) {
            const c=rgb[pixels[i]];
            image.data[4*i]=c[0]; image.data[4*i+1]=c[1]; image.data[4*i+2]=c[2]; image.data[4*i+3]=255;
        }
        screen.putImageData(image,0,0);
    }
    return {pixels,p,box,disc,line,text,center,gem,amethyst,brackets,sparkle,present};
};
