// Offline only. All generated headers and sketches live under build/.
"use strict";
const fs=require("node:fs"), path=require("node:path"), assert=require("node:assert/strict");
const {execFileSync:run}=require("node:child_process");
const inputs=process.argv.slice(2).filter(x=>!x.startsWith("--")).map(x=>path.resolve(x));
const root=path.resolve(__dirname,"../..");
process.chdir(root);
const stress=process.argv.includes("--stress");
const dir=path.resolve(stress?"build/compression-stress":"build/compression"), sketch=dir+"/CHCrystalJam";
fs.mkdirSync(sketch,{recursive:true});
const demo=path.resolve(__dirname,"..","..","..","shared","campaign");
function load(file,key) {
    const context={};
    require("node:vm").runInNewContext(fs.readFileSync(file,"utf8"),context);
    return context[key];
}
const catalog=load(demo+"/catalog.js","CorewardCatalog");
const base=[...catalog.story,...catalog.bonus].sort((a,b)=>a.slot-b.slot);
const samples=[...load(demo+"/super-expert.js","CorewardSuperExpert"),
    ...load(demo+"/exact.js","CorewardExact")];
for(const file of inputs)
    samples.push(...load(file,"CorewardSuperExpert"));
const seen=new Set(base.map(b=>b.rows.join("/")));
const extra=samples.filter(b=>{
    const key=b.rows.join("/");
    if(seen.has(key)) return false;
    seen.add(key); return true;
});
const all=base.concat(extra);
const testBoards=stress?base.concat(Array.from({length:300-base.length},(_,i)=>extra[i%extra.length])):all;
const shapes=["9x8","10x8","10x9","11x9","12x9","13x10"];
const other="drgas.@>tqw#";
const bin=(v,n)=>v.toString(2).padStart(n,"0");
function stream(s,mode) {
    return [...s].map(c=>{
        if(mode==="swap")c=c==="+"?"o":c==="o"?"+":c;
        if(c==="+")return mode==="bitmap"?"00":"0";
        if(c==="o")return mode==="bitmap"?"01":"10";
        const i=other.indexOf(c);
        assert(i>=0);
        if(mode==="short"||mode==="swap")return "11"+(i<4?bin(i,3):bin(i+4,4));
        return (mode==="bitmap"?"1":"11")+bin(i,mode==="legacy"?5:4);
    }).join("");
}
function record(b,mode){
    const s=b.rows.join(""), shape=shapes.indexOf(b.rows[0].length+"x"+b.rows.length);
    assert(shape>=0 && b.limit>0 && b.limit<=15);
    assert(b.rows.every(r=>r.length===b.rows[0].length));
    let bits=stream(s,["mixed","adaptive"].includes(mode)?"short":mode), tag=mode==="bitmap"?128:0;
    if(mode==="mixed"||mode==="adaptive"){
        const alt=stream(s,mode==="mixed"?"bitmap":"swap");
        if(Math.ceil(alt.length/8)<Math.ceil(bits.length/8)){bits=alt;tag=128;}
    }
    const data=bits.match(/.{1,8}/g).map(v=>parseInt(v.padEnd(8,"0"),2));
    return [data.length,tag|(shape<<4)|b.limit,...data];
}
const read=f=>fs.readFileSync(f,"utf8");
const original=read("src/levels.hpp"), header=read("src/levels_data.hpp");
function stage(folder,mode,boards) {
    fs.mkdirSync(folder,{recursive:true});
    const pack=boards.flatMap(b=>record(b,mode));
    const src=original.slice(0,original.indexOf("namespace detail"))+
        '#define PROBE_SHORT '+Number(mode!=="prefix")+'\n#define PROBE_BITMAP '+Number(mode==="mixed"||mode==="bitmap")+'\n#define PROBE_SWAP '+Number(mode==="adaptive")+'\n'+
        read(__dirname+"/decoder.hpp")+
        original.slice(original.indexOf("inline uint16_t slotCount"),original.indexOf("inline uint8_t energy("))+
        "inline const uint8_t* packData() { return builtin::PACK; }\n}\n";
    fs.writeFileSync(folder+"/levels.hpp",src);
    fs.writeFileSync(folder+"/levels_data.hpp",header.replace(/PACK_SIZE = \d+;/,"PACK_SIZE = "+pack.length+";")
        .replace(/PACK\[PACK_SIZE\] = \{[^}]+\}/,"PACK[PACK_SIZE] = {"+pack.join(",")+"}"));
    return pack.length;
}
// Screen the four unused six-bit codes of the prefix format as escapes.
// DP gives an optimal parse for the chosen tokens. Excludes table/decoder cost.
function screenTokens() {
    const scores=new Map();
    for(const b of all) {
        const s=b.rows.join("");
        for(let i=0;i<s.length;i++) for(let n=2;n<=8 && i+n<=s.length;n++){
            const word=s.slice(i,i+n), saving=stream(word,"prefix").length-6;
            if(saving>0)scores.set(word,(scores.get(word)||0)+saving);
        }
    }
    const words=[...scores.keys()].sort((a,b)=>scores.get(b)-scores.get(a)).slice(0,4);
    const runs=["+","o","d","."].flatMap(c=>Array.from({length:16},(_,i)=>c.repeat(i+2)));
    for(const [label,tokens,cost] of [["dictionary",words,6],["runs",runs,10]]){
        function bytes(b) {
            const s=b.rows.join(""), best=[];
            best[s.length]=0;
            for(let i=s.length-1;i>=0;i--){
                best[i]=stream(s[i],"prefix").length+best[i+1];
                for(const t of tokens) if(s.startsWith(t,i)) best[i]=Math.min(best[i],cost+best[i+t.length]);
            }
            return 2+Math.ceil(best[0]/8);
        }
        const sum=items=>items.reduce((n,b)=>n+bytes(b),0);
        console.log(label,"300 estimate before decoder/tables",Math.ceil(sum(base)+count*sum(extra)/extra.length));
    }
}
const {buildPack,encodeRecord}=require("../levels/compact");
const initialBytes=buildPack(base).length;
assert(header.includes("PACK_SIZE = "+initialBytes+";"));
const mean=extra.reduce((n,b)=>n+encodeRecord(b).length,0)/extra.length;
const stats=[{mode:"production",initial:initialBytes,add:+mean.toFixed(2),
    pack300:Math.ceil(initialBytes+(300-base.length)*mean),alternate:0}];
const count=300-base.length;
screenTokens();
for(const mode of ["legacy","prefix","short","bitmap","mixed","adaptive"]) {
    const sizes=all.map(b=>record(b,mode));
    const size=arr=>arr.reduce((sum,r)=>sum+r.length+(mode==="legacy"?3:0),0);
    const initial=size(sizes.slice(0,base.length))+(mode==="legacy"?2:0);
    const add=size(sizes.slice(base.length))/extra.length;
    const row={mode,initial,add:+add.toFixed(2),pack300:Math.ceil(initial+count*add),alternate:sizes.filter(r=>r[1]&128).length};
    stats.push(row);
    if(mode==="legacy"){

        continue;
    }
    const folder=dir+"/"+mode;
    stage(folder,mode,testBoards);
    const lines=testBoards.map(b=>[b.rows[0].length,b.rows.length,b.limit,b.rows.join("")].join(" "));
    fs.writeFileSync(folder+"/boards.txt",lines.join("\n")+"\n");
    run("c++",["-std=c++17","-O2","-I"+folder,__dirname+"/check.cpp","-o",folder+"/check"]);
    console.log(mode,run(folder+"/check",[],{input:lines.join("\n"),encoding:"utf8"}).trim());
}
console.log("boards",base.length,extra.length);console.table(stats);
if(process.argv.includes("--firmware")){
    for(const file of ["CHCrystalJam.ino","Makefile","src","tst"])
        fs.cpSync(file,sketch+"/"+file,{recursive:true});
    const selected=process.env.PROBE_MODES?.split(",");
    for(const row of stats.filter(r=>stress?r.mode==="short":r.mode!=="legacy"&&r.mode!=="bitmap"&&(!selected||selected.includes(r.mode)))){
        if(stress)console.log("300 record bytes",stage(sketch+"/src",row.mode,testBoards));
        else if(row.mode!=="production")assert.equal(stage(sketch+"/src",row.mode,base),row.initial);
        for(const board of ["rev0","rev1"]){
            const log=run("make",["size","BOARD="+board],{cwd:sketch,encoding:"utf8",
                env:{...process.env,ARDUINO_BUILD_CACHE_PATH:dir+"/cache"}});
            fs.writeFileSync(dir+"/"+row.mode+"-"+board+".log",log);
            const bytes=fs.statSync(sketch+"/dist/"+board+"/CHCrystalJam.ino.bin").size;
            const free=50432-bytes;
            if(stress){
                console.log(row.mode,board,bytes,log.match(/ram=\d+/)[0],"300 records free",free,"with 2B/extra",free-count*2);
                continue;
            }
            const cost=row.mode==="production"?mean:extra.reduce((s,b)=>s+record(b,row.mode).length,0)/extra.length;
            console.log(row.mode,board,bytes,log.match(/ram=\d+/)[0],"free",free,
                "capacity (+4B index)",base.length+Math.floor(free/(cost+4)),
                "capacity (+2B index)",base.length+Math.floor(free/(cost+2)),
                "capacity (implicit index)",base.length+Math.floor(free/cost),
                "300 (+4B) remaining",free-(row.pack300-row.initial)-count*4);
        }
    }
}
