// Compare digging before the first reaction with digging between reactions.
globalThis.CorewardDigging=(()=>{
    const approach=[
        "oo+oo+oo+oo>",
        "+oaooo+oooro",
        "oo+oo+oo+oro",
        "o+roo+oo+og+",
        "+ogoo+oo+oro",
        "oosoo+oo+ora",
        "oossssoosssr",
        "+osooaoogooo",
        "oosoodooso+o",
        "oo+odddoo+oo",
        "+oood+o+odo+",
        "oodddoodddo+",
        "o+oddoo+odoo",
        "oo+od+oo+oo+"
    ];
    function entry(x,y,cuts,path) {
        const rows=approach.slice();
        rows[y]=rows[y].slice(0,x)+"@"+rows[y].slice(x+1);
        return {name:"Approach "+cuts,mode:0,profile:"Approach",gems:"srga",conductive:true,
            rows,cuts,limit:4+cuts,route:path+"UUDRRRUDDUURUUUUUURR",
            hint:"Find a way to strike the lower amethyst from below. Check the direction of the resulting beam."};
    }
    // Each swap closes a stone shortcut and opens a two-dirt detour.
    function bridge(n,route) {
        const rows=[
            "o+oo+oo+oo+>",
            "+oo+oo+oo+ro",
            "orood+oo+oro",
            "+so++od+dogo",
            "os+ssosssoso",
            "+soss+s+++so",
            "os++s+ss++so",
            "+s++soos++so",
            "o@d+oo+odddo"
        ].map(row=>row.split(""));
        for(const [x,y,u,v] of [[2,5,2,7],[5,4,5,7],[9,4,8,6]].slice(0,n)) {
            rows[y][x]="+";
            rows[v][u]=rows[v][u+1]="d";
        }
        const cuts=3+n;
        return {name:"Bridges "+cuts,mode:0,profile:"Bridges",gems:"srg",conductive:true,
            rows:rows.map(row=>row.join("")),cuts,limit:11,route,
            hint:"Compare the gaps between the blue veins. Two dirt tiles cost less than a single basalt block."};
    }
    const solid=[
        entry(5,8,0,""),
        entry(4,9,2,"RU"),
        entry(4,11,4,"UURU"),
        entry(4,13,6,"UUUURU"),
        bridge(0,"UUURRURRRRRRRUUUUR"),
        bridge(1,"URRRUUURRRRRRUUUUR"),
        bridge(2,"URRRRRUUURRRRUUUUR"),
        bridge(3,"URRRRRURRRRUUUUUUR")
    ];
    // Horizontal runs of open cells, given as [column, row, length].
    function pocket(base,name,runs,limit,cuts,route,hint) {
        const rows=base.rows.map(row=>row.split(""));
        for(const [x,y,n] of runs) rows[y].fill(".",x,x+n);
        return {...base,name,profile:"Air pocket",comparison:base.name,
            rows:rows.map(row=>row.join("")),limit,cuts,route,hint};
    }
    return [...solid,
        pocket(solid[3],"Open mouth",[[3,12,3],[4,11,2]],8,4,solid[3].route,
            "Walk to the upper edge of the pocket before spending energy."),
        pocket(solid[3],"Side door",[[4,10,3],[5,9,2],[6,8,1]],6,3,"UUURURUULUUUUUURRRRRDDDUUUUR",
            "The sealed chamber lets you approach the amethyst from another side."),
        pocket(solid[7],"Hollow seam",[[2,5,1],[2,6,2],[3,7,1]],9,4,"UUURRRDDRRURRRRUUUUUUR",
            "The first sapphire vein opens onto a free crossing. Save the dirt cuts for later."),
        pocket(solid[7],"Twin caves",[[5,3,2],[5,4,1],[8,5,2],[9,6,1]],7,2,"URRRUUURRRRDRRUUUUUR",
            "Spend energy on the first gap. Find a free path through each of the next two.")
    ];
})();
