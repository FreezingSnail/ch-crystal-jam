globalThis.CorewardExpert=[
    {
        name:"Split signal",limit:9,
        hint:"Compare the two sides of the central amethyst. Which approach sends a beam toward the top row?",
        insight:"The ruby on the right opens a path to strike the central amethyst from its right side. Save three energy for basalt near the bottom.",
        rows:[
            "oooor+o+>",
            "+go+ooor+",
            "o++g+o.+o",
            "+ss+o+.go",
            "o+osao+ao",
            "+o+d@dr+o",
            "+gr+d++g+",
            "oo+ooo+oo"
        ],
        route:"RRURUDLLLUUULDDDDDDLUURUUUUURRRRR"
    },
    {
        name:"False dawn",limit:9,
        hint:"Check where the green beam beside the rig would go if fired from below.",
        insight:"The left beam clears a large area too soon. Drill through basalt below the rig and use the bottom ruby to get underneath the emerald.",
        rows:[
            ">o+o++ooo",
            "+ro+o++ro",
            "o+ag+oggo",
            "+o..o+osr",
            "oss+dooso",
            "+oag@dssa",
            "++od++ooo",
            "o++oro++o"
        ],
        route:"DDULUUULURRRRRUDDULLLLULLUL"
    },
    {
        name:"Long circuit",limit:9,
        hint:"Look for a way to enter the upper right pocket and fire down through the ruby.",
        insight:"Drill up, then fire the emerald left. Break through basalt to reach the upper sapphire cluster from its left side.",
        rows:[
            ">roooo+oo+o+",
            "or+o+oa+ooro",
            "+o+ogoo+oo+o",
            "+o+ss+o..ogo",
            "o+o+so+o+or+",
            "groogd+do+oo",
            "oo+od@asogoo",
            "+o+rodosao+o",
            "oaooo+ogoo+o"
        ],
        route:"ULLURUURRRRRRDDDDLLDLDLLLLUUUULLUUUUL"
    },
    {
        name:"Last turn",limit:9,
        hint:"Plan the approach to the ruby beside the exit. The direction of that blast matters even if it opens the exit.",
        insight:"Start with the amethyst on the right. Use the rubies to reach the right wall, drill up through basalt and strike the top ruby from the right.",
        rows:[
            "or+o++oor>",
            "+oro++og++",
            "+r+oa+oaoo",
            "+ooo++o.r+",
            "+o+gd+o.o+",
            "ogrd@arsso",
            "+o+ro+ogo+",
            "+o+o++oro+"
        ],
        route:"RRURURURUULDLLLLLDRDDDDLUURUUURRRURR"
    }
].map(board=>({...board,mode:2,profile:"Expert",gems:"srga",conductive:true}));
