"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const vm=require("node:vm");
const path=require("node:path");

test("page scripts render device frames, respond to keys and buttons, and persist a cut",()=>{
    let record, frame, now=0, rgba;
    const events={}, elements={};
    const dir=path.join(__dirname,"../drill");
    const html=fs.readFileSync(path.join(dir,"index.html"),"utf8");
    assert.ok(html.includes('id="screen"'));
    let top=20;
    for(const [,id] of html.matchAll(/id="([^"]+)"/g)) elements[id]={};
    const buttons=Array.from(html.matchAll(/data-key="([^"]+)"/g),m=>({dataset:{key:m[1]},blur(){}}));
    elements.game.getBoundingClientRect=()=>({top,bottom:top+512});
    elements.game.getContext=()=>({
        createImageData:(w,h)=>({data:new Uint8ClampedArray(w*h*4)}),
        putImageData:image=>{ rgba=image.data; }
    });
    function boot() {
        const env={
            document:{getElementById:id=>elements[id],querySelectorAll:()=>buttons},
            localStorage:{getItem:()=>record,setItem:(_,data)=>{record=data;}},
            addEventListener:(name,fn)=>{events[name]=fn;},
            innerHeight:800,performance:{now:()=>now},requestAnimationFrame:fn=>{frame=fn;},atob,btoa
        };
        env.window=env;
        vm.createContext(env);
        for(const [,file] of html.matchAll(/<script src="(\.\.\/expedition\/[^"]+)"/g))
            vm.runInContext(fs.readFileSync(path.join(dir,file),"utf8"),env);
        frame(now+=20);
    }
    function key(key) {
        events.keydown({key,target:{matches:()=>false},preventDefault(){}});
        events.keyup({key});
        frame(now+=20);
    }
    function checkFrame() {
        assert.equal(rgba.length,128*128*4);
        const colors=new Set(new Uint32Array(rgba.buffer));
        assert.ok(colors.size>5 && colors.size<=16);
        assert.ok(rgba.every(channel=>channel%17===0));
    }
    boot();
    checkFrame();
    top=-900;
    key("ArrowRight");
    assert.equal(elements.title.textContent,"Sapphire Bay");
    top=20;
    key("ArrowRight");
    assert.equal(elements.title.textContent,"Ruby Ridge");
    buttons.find(b=>b.dataset.key==="a").onclick();
    frame(now+=20);
    key("z");
    checkFrame();
    assert.match(elements.resources.innerHTML,/2 red/);
    assert.equal(atob(record).length,94);
    boot();
    assert.match(elements.step.textContent,/DIG/);
    assert.match(elements.resources.innerHTML,/2 red/);
    key("c"); key("x");
    assert.equal(elements.title.textContent,"Rig workshop");
    checkFrame();
});
