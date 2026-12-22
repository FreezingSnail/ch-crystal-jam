// Static design storyboard. No shared state with the drilling prototype.
(() => {
    const panel = document.getElementById("journey");
    const scenes = panel.querySelectorAll(".sequence:not(.regions) img");
    const region = panel.querySelector("#region");
    const restart = panel.querySelector("#restart");

    function showJourney() {
        const ruby = region.value === "ruby";
        const platform = restart.value === "80";
        const frames = ["map", "74", "80", "96", "return", "start-" + restart.value];
        scenes.forEach((image, i) => {
            image.src = "concepts/" + region.value + "-" + frames[i] + ".png";
        });
        scenes[1].alt = ruby ? "The drill approaches a red pocket" : "A blue vein curves to the right below the drill";
        scenes[2].alt = ruby ? "The first blast opens a chamber at 80 m" : "The rig carves a bend at 80 m";
        panel.querySelector("#approach").innerHTML = ruby
            ? "<strong>02 · Line up the blast</strong>At 74 m, dive straight toward the white centre. Tap A on contact to detonate the pocket."
            : "<strong>02 · Catch the vein</strong>At 74 m, steer hard right to stay on the blue line. Each crystal you hit extends the glide.";
        panel.querySelector("#crossing").innerHTML = ruby
            ? "<strong>03 · Link the chambers</strong>The first blast opens a room around the new platform. Steer down and right to detonate the second pocket."
            : "<strong>03 · Follow the bend</strong>The platform locks in behind you at 80 m. Keep right a moment longer, then sweep left to ride the rest of the vein.";
        panel.querySelector("#reward").textContent = ruby
            ? "Ruby Ridge pays red crystals for drill power. Your last platform here is 40 m deep."
            : "Sapphire Bay pays blue crystals for drill speed. Your last platform here is 40 m deep.";
        panel.querySelector("#reentry").textContent = platform
            ? "Launch at 80 m. Drop through 16 m of open tunnel for free. Energy starts draining at fresh rock."
            : "Launch at 96 m with full energy. The 80 m platform stays on the map as a permanent milestone.";
        panel.querySelector("#launch-depth").textContent = restart.value + " m";
        scenes[5].alt = platform ? "The rig over a clear shaft at the 80 m platform" : "The rig facing fresh crystals at 96 m";
    }
    for (const choice of [region, restart]) {
        // Keep arrow keys and Enter in the selector, away from the demo controls.
        choice.addEventListener("keydown", event => event.stopPropagation());
        choice.addEventListener("change", showJourney);
    }
    showJourney();
})();
