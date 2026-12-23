const fs = require('fs');
const vm = require('vm');
const { execFileSync } = require('child_process');
const root = __dirname;
const cli = `${root}/../../CHCrystalJam/tools/puzzles/target/release/puzzles`;
execFileSync('cargo', ['build', '--locked', '--release', '--manifest-path', `${root}/../../CHCrystalJam/tools/puzzles/Cargo.toml`], {stdio:'inherit'});
function run(args) { return execFileSync(cli,args,{encoding:'utf8',maxBuffer:32*1024*1024}); }
function extract(source, name) { const context={globalThis:{}}; vm.runInNewContext(source,context); return context.globalThis[name]; }
// After the eight pairs, use only three-gem recipes. Four-gem play starts in Expert.
function triples(seed) {
  return extract(run(['progression','--seed',String(seed),'--max-attempts','5000']),'CorewardProgression')
    .filter(b => b.profile === 'Medium' && new Set(b.gems).size === 3);
}
const medium = [...triples(73), ...triples(72).slice(0,2)];
medium.forEach((b,i)=>{b.name=`M${String(i+9).padStart(2,"0")} ${b.name.replace(/^(Easy|Medium)\s+\d+\s*/,"")}`;});
const hard=extract(run(['expert','--seed','407','--count','16','--max-attempts','10000','--gems','mixed']),'CorewardGeneratedExpert');
hard.forEach((b,i)=>{b.name=`E${String(i+1).padStart(2,'0')}`;});
if(medium.length!==6||hard.length!==16) throw new Error('unexpected board count');
const seen=new Set();
for(const b of [...medium,...hard]) { const key=b.rows.join('\n'); if(seen.has(key)) throw new Error(`duplicate board: ${b.name}`); seen.add(key); }
for(const file of ['generated-progression.js','generated-expert.js']) if(fs.existsSync(`${root}/${file}`)) {
  const previous=extract(fs.readFileSync(`${root}/${file}`,'utf8'),file.includes('expert')?'CorewardGeneratedExpert':'CorewardProgression');
  for(const b of previous||[]) if(seen.has(b.rows.join('\n'))) throw new Error(`duplicate previous board: ${b.name}`);
}
const artifact=`globalThis.CorewardMedium=${JSON.stringify(medium,null,2)};\nglobalThis.CorewardHard=${JSON.stringify(hard,null,2)};\n`;
const target=`${root}/generated-campaign.js`, tmp=`${target}.tmp`;
fs.writeFileSync(tmp,artifact); fs.renameSync(tmp,target);
console.log(`wrote ${medium.length} Medium and ${hard.length} Expert boards`);
