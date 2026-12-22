// Offline design check. No Rust dependency when opening the HTML page.
"use strict";
const assert=require("node:assert/strict");
const {execFileSync}=require("node:child_process");
const path=require("node:path");
require("./challenges.js");
const cwd=path.resolve(__dirname,"../../CHCrystalJam/tools/puzzles");
execFileSync("cargo",["build","--release","--locked"],{cwd,stdio:"inherit"});
for(const board of globalThis.CorewardChallenges) {
    const report=execFileSync(path.join(cwd,"target/release/puzzles"),["analyze","--budget",String(board.limit)],{
        cwd,encoding:"utf8",input:board.rows.join("\n")+"\n"
    });
    const fields=Object.fromEntries(report.split("\n").filter(line=>/^\w+=/.test(line)).map(line=>line.split("=")));
    assert.equal(fields.root_status,"win",board.name);
    assert.equal(fields.incomplete_passes,"none",board.name);
    assert.equal(+fields.minimum,board.limit,board.name);
    assert.equal(+fields.critical_min,board.critical,board.name);
    assert.equal(+fields.decision_depth_min,board.depth,board.name);
    const branches=[...report.matchAll(/^branch .*?dir=(\w).*?child_status=(\w+)/gm)];
    assert.equal(branches.length,4);
    assert.ok(branches.every(([,dir,status])=>status===(board.openings.includes(dir)?"win":"lose")),board.name);
    console.log(board.name,{minimum:board.limit,openings:board.openings,critical:board.critical,
        depth:board.depth,states:+fields.analysis_pairs});
}
