// Experimental rules apply to this collection only.
globalThis.CorewardReactions=[
    {
        name:"Twin rays",mode:0,profile:"2 gems",gems:"sg",limit:4,
        hint:"Look for a single cut that sends both beams toward the surface.",
        rows:[
            "oo+oo+oo>",
            "+ogoo+ogo",
            "o+oo+oo+o",
            "o+goo+ogo",
            "oo+oo+oo+",
            "+ogssssgo",
            "ooodo@dso",
            "+ossoodso"
        ],
        route:"URRDULLLLDDUURRRRUUUUUR"
    },
    {
        name:"Long fuse",mode:0,profile:"2 gems",gems:"sr",limit:7,
        hint:"The main vein can reach both upper ruby clusters. Budget separately for the lower pair.",
        rows:[
            "oo+oo+oo>",
            "+or+oo+ro",
            "ooroo+oro",
            "o+rssooro",
            "+ooosssso",
            "oo+odo+oo",
            "o+rd@doro",
            "oo+oo+oo+"
        ],
        route:"UUDDLLUURRRRRDDUUUUUUR"
    },
    {
        name:"Elbow room",mode:2,profile:"2 gems",gems:"ga",limit:7,
        hint:"A leftward strike turns up. A rightward strike turns down.",
        rows:[
            "oo+oo+oo>",
            "+oaoooogo",
            "o+oo+oo+o",
            "oo+oo+oo+",
            "+ogoo+ogo",
            "oo+oo+oo+",
            "o+ad@dgao",
            "+oo+oo+oo"
        ],
        route:"RRLLLLRRRRRUUUUUUR"
    },
    {
        name:"Backdraft",mode:1,profile:"2 gems",gems:"ra",limit:4,
        hint:"Try setting off an amethyst from a blast below the rig.",
        rows:[
            "oo+oo+oo>",
            "+oaooooro",
            "oo+oo+oro",
            "+oror+oo+",
            "ooroo+oro",
            "oo+oo+oro",
            "ooad@daro",
            "oo+ooroo+"
        ],
        route:"RDURRLLLLUUURUURRURR"
    },
    {
        name:"Relay",mode:0,profile:"3 gems",gems:"srg",limit:6,
        hint:"Check which way the beam near the exit needs to fire before clearing the right vein.",
        rows:[
            ">oo+oo+oo",
            "oroo+oogo",
            "o+roo+oo+",
            "oo+oo+oro",
            "+osssosso",
            "oosogosoo",
            "+odo@dsoo",
            "oo+oo+oo+"
        ],
        route:"UDRRUUUURRULLLLLLULL"
    },
    {
        name:"Hairpin",mode:2,profile:"3 gems",gems:"rga",limit:5,
        hint:"Look for a way to turn an upward beam toward the upper right rubies.",
        rows:[
            "oo+oo+oo>",
            "+oaooooro",
            "oo+oo+oro",
            "oo+oo+oo+",
            "ooroo+oro",
            "+ogoo+ogo",
            "oodo@dgao",
            "oo+oo+oo+"
        ],
        route:"LLUUUUURRRRRDDDUUUUR"
    },
    {
        name:"Switchback",mode:0,profile:"3 gems",gems:"sra",limit:6,
        hint:"Check the direction that reaches the amethyst at the bottom of the left vein.",
        rows:[
            "oo+oo+oo>",
            "+oaooooro",
            "oo+oo+oro",
            "oosss+oo+",
            "+osoroora",
            "ooao+ooso",
            "+odsd@dso",
            "oo+oo+oo+"
        ],
        route:"RRUULLLDLDUUURRRUUURR"
    },
    {
        name:"Four corners",mode:0,profile:"4 gems",gems:"srga",limit:8,
        hint:"The lower amethyst opens a horizontal tunnel. Use it to get below the right vein.",
        rows:[
            "oo+oo+oo+oo>",
            "+oaooo+oooro",
            "oo+oo+oo+oro",
            "o+roo+oo+og+",
            "+ogoo+oo+oro",
            "oo+oo+oo+ora",
            "oossssoosssr",
            "+osooaoogooo",
            "oosod@doso+o",
            "oo+oo+oo+oo+"
        ],
        route:"UUDRRRUDDULLLULLLUUUUURRRRRRRURR"
    },
    // Append to preserve the original eight progress bits.
    ...["t","w"].map(center=>({
        name:center==="t"?"Topaz fan":"Aqua split",mode:2,profile:"2 gems",gems:center+"g",limit:3,
        hint:center==="t"?"Dig up first. Aim right to line up all three emeralds.":
            "Dig right first. Strike the aquamarine from below to send both rays sideways.",
        insight:"Compare the gold previews from the same approach in Topaz fan and Aqua split.",
        rows:[
            "oo+oo+oo+",
            "+oo+oo+oo",
            center==="t"?"o+oo+og+o":"o+oo+oo+o",
            "oo+oo+oo+",
            center==="t"?"ooodtoog>":"ogodwoog>",
            "oo+@doo+o",
            center==="t"?"o+oo+og+o":"o+oo+oo+o",
            "oo+oo+oo+"
        ],
        route:center==="t"?"URRRRR":"RURRRR"
    })),
    {
        name:"Rose windows",mode:1,profile:"2 gems",gems:"qr",limit:3,
        hint:"The diagonal rays reach all four rubies. Save one cut to connect to the upper left pocket.",
        rows:[
            "o>+oo+oo+",
            "+oo+oo+oo",
            "ooroo+roo",
            "oo+odo+oo",
            "o+ooqoo+o",
            "oo+o@o+oo",
            "ooroo+roo",
            "+oo+oo+oo"
        ],
        route:"UULLUULU"
    },
    {
        name:"Prism relay",mode:2,profile:"4 gems",gems:"stwq",limit:2,
        hint:"Compare striking up and right. Keep one energy for the dirt beside the exit.",
        insight:"The sapphire sends the fan upward. Its right diagonal hits aquamarine, which redirects a ray into rose quartz.",
        rows:[
            "oo+oo+oo+",
            "+o>dqo+oo",
            "o+oo+oo+o",
            "oo+oo+wo+",
            "+oosssooo",
            "ooo@toooo",
            "oo+oooo+o",
            "oo+oo+oo+"
        ],
        route:"URUUULL"
    }
].map(board=>({...board,conductive:true}));
