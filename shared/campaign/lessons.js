"use strict";
(function(root){
function board(name,rig,exit,tiles,lesson,hint,insight,route,minimum,profile="Lesson"){
 const a=Array.from({length:8},(_,y)=>Array.from({length:9},(_,x)=>((x*7+y*11+3)%5===0?"+":"o")));
 const put=([x,y],v)=>a[y][x]=v; put(rig,"@");put(exit,">");for(const [xy,v] of tiles)put(xy,v);
 // Carve dirt pockets around the rig and exit.
 const pos=(x,y)=>{if(a[y][x]==="o"||a[y][x]==="+")a[y][x]="d"};
 for(let y=0;y<8;y++)for(let x=0;x<9;x++)if(Math.abs(x-rig[0])+Math.abs(y-rig[1])<=2||Math.abs(x-exit[0])+Math.abs(y-exit[1])<=2)pos(x,y);
 return {name,mode:0,profile,gems:[...new Set(tiles.map(x=>x[1]).filter(x=>"srga".includes(x)))].sort((x,y)=>"srga".indexOf(x)-"srga".indexOf(y)).join(""),conductive:true,lesson,hint,insight,rows:a.map(r=>r.join("")),limit:minimum+2,minimum,route};
}
root.CorewardLessons=[
board("Dirt First",[1,4],[5,4],[[[2,4],"d"],[[3,4],"d"],[[4,4],"s"]],"Aim with the arrows. Press Z or tap A to drill one tile. Walk through open tunnels for free.","Strike the sapphire, then walk right to the exit.","Dirt costs one energy per strike. A crystal costs one.","RRRR",3),
board("Sapphire Seam",[2,6],[5,2],[[[2,5],"s"],[[2,4],"s"],[[3,4],"s"],[[4,4],"s"],[[4,3],"s"],[[4,2],"s"]],"Sapphires linked along an edge clear together. Diagonals stay put.","Aim up and drill the blue crystal. Follow the open tunnel to the exit.","One cut removes the whole connected sapphire group.","UURRUUR",1),
board("Ruby Trail",[1,5],[6,1],[[[2,5],"r"],[[3,4],"r"],[[4,3],"r"],[[5,2],"r"]],"A ruby clears a 3×3 square. Even a diagonal ruby can catch the blast.","Follow the ruby trail upward, then head right to the exit.","The blast reaches nearby gems even across terrain.","RRURURURU",1),
board("Emerald Sightline",[3,6],[3,0],[[[3,5],"d"],[[3,4],"g"],[[3,1],"g"]],"Emerald beams follow the direction of the strike.","Keep aiming up as you walk and strike the beam source.","A straight emerald ray can collect gems above it.","UUUUUU",2),
board("Amethyst Corner",[1,2],[2,6],[[[2,2],"a"],[[2,5],"s"]],"Amethyst turns a beam clockwise.","Strike toward the right; the turn sends the ray down.","The amethyst changes the ray direction once.","RDDDD",1),
board("Conductive Relay",[1,5],[8,3],[[[2,5],"s"],[[2,4],"s"],[[2,3],"s"],[[3,3],"s"],[[4,3],"g"]],"Sapphire groups pass a pulse to adjacent crystals.","Strike right into the blue seam to aim the green beam right.","The seam relays its incoming direction to the emerald.","RUURRRRRR",1),
board("Blast Direction",[4,6],[6,0],[[[4,5],"d"],[[4,4],"r"],[[5,3],"g"],[[5,1],"r"]],"A ruby blast can start another crystal reaction.","Go up to strike the first ruby, then follow the route right and up.","A crystal reached by a blast fires in the pulse's direction.","UUURUUUR",2),
board("Mixed Signals",[1,5],[7,0],[[[2,5],"s"],[[3,5],"s"],[[4,5],"g"],[[6,5],"a"],[[6,7],"r"],[[7,5],"d"],[[7,4],"g"]],"Collect the seam and directional crystals, then reach the exit.","Use the sapphire relay, turn down at the amethyst, then head up the emerald line.","Different crystal effects can chain within a single cut.","RRRRRRUUUUU",3)
];
})(globalThis);
