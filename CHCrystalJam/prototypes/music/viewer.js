"use strict";

const byId = id => document.getElementById(id);
const audio = document.querySelector("audio");
const seek = byId("seek");
const colors = ["#99ffff", "#b595ff", "#ff94b8", "#ffc477"];
let frame;
let current = 0;

function drawChannels(channels) {
    byId("labels").replaceChildren();
    byId("lanes").replaceChildren();
    channels.forEach((levels, index) => {
        const label = document.createElement("div");
        label.textContent = "CH " + (index + 1);
        label.style.color = colors[index];
        byId("labels").append(label);

        const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        svg.setAttribute("viewBox", "0 0 " + levels.length + " 135");
        svg.setAttribute("preserveAspectRatio", "none");
        const path = document.createElementNS(svg.namespaceURI, "path");
        // Each horizontal step holds one 50 Hz volume sample.
        path.setAttribute("d", "M0 135" + levels.map(v => "V" + (135 - v) + "h1").join("") + "V135Z");
        path.setAttribute("fill", colors[index]);
        svg.append(path);
        byId("lanes").append(svg);
    });
}

function clock(seconds) {
    return Math.floor(seconds / 60) + ":" + String(Math.floor(seconds % 60)).padStart(2, "0");
}

function update() {
    const t = audio.currentTime;
    seek.value = t;
    byId("head").style.left = (100 * t / seek.max) + "%";
    byId("time").textContent = clock(t) + " / " + clock(seek.max);
    byId("play").textContent = audio.paused ? "Play" : "Pause";
    cancelAnimationFrame(frame);
    if (!audio.paused) frame = requestAnimationFrame(update);
}

async function play() {
    byId("error").textContent = "";
    try {
        await audio.play();
    } catch (error) {
        if (error.name !== "AbortError") byId("error").textContent = error.message;
    }
}

function select(index, resume = !audio.paused) {
    current = index;
    const track = window.COREWARD_TRACKS[index];
    const button = byId("tracks").children[index];
    for (const item of byId("tracks").children) {
        item.setAttribute("aria-pressed", item === button);
    }
    for (const key of ["title", "placement", "style"]) byId(key).textContent = track[key];
    byId("credit").hidden = !track.credit;
    byId("credit").textContent = track.credit;
    byId("seed").hidden = !track.seed;
    byId("seed").textContent = track.seed;
    byId("bytes").textContent = track.bytes.toLocaleString() + " bytes";
    byId("error").textContent = "";
    drawChannels(track.channels);
    seek.max = track.channels[0].length / 50;
    audio.src = track.wav;
    audio.load();
    update();
    if (resume) play();
}

byId("play").onclick = () => audio.paused ? play() : audio.pause();
byId("loop").onchange = event => audio.loop = event.target.checked;
seek.oninput = () => {
    audio.currentTime = Number(seek.value);
    update();
};
audio.onloadedmetadata = () => {
    if (Number.isFinite(audio.duration) && audio.duration > 0) {
        seek.max = audio.duration;
        update();
    }
};
audio.onplay = audio.onpause = audio.onseeked = update;
audio.onended = () => select((current + 1) % window.COREWARD_TRACKS.length, true);
audio.onerror = () => byId("error").textContent = "Unable to load this track.";

if (!window.COREWARD_TRACKS?.length) {
    byId("error").textContent = "No tracks loaded. Check that tracks.js is beside index.html.";
    byId("play").disabled = seek.disabled = true;
} else {
    window.COREWARD_TRACKS.forEach((track, index) => {
        const button = document.createElement("button");
        button.textContent = track.title;
        button.onclick = () => select(index);
        byId("tracks").append(button);
    });
    const fromHash = () => {
        const name = location.hash.slice(1).toLowerCase();
        const index = window.COREWARD_TRACKS.findIndex(t => t.title.toLowerCase() === name);
        select(Math.max(0, index));
    };
    window.addEventListener("hashchange", fromHash);
    fromHash();
}
