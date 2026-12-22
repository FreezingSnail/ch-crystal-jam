'use strict';

(async function () {
  const guide = window.CorewardSolutions;
  const demo = document.getElementById('opening-demo');
  const board = document.getElementById('opening-board');
  const slider = document.getElementById('opening-step');
  const back = document.getElementById('previous-move');
  const next = document.getElementById('next-move');
  const status = document.getElementById('opening-status');
  const routes = await guide.loadMaps('./openings.json');

  function draw() {
    const record = routes[demo.querySelector('input:checked').value];
    slider.max = record.route.length;
    const step = Number(slider.value);
    board.innerHTML = guide.renderBoardSVG(record, step);
    const state = guide.reconstructBoard(record, step);
    const move = guide.moveInfo(record, step);
    const action = !move ? 'Start' : move.directionName + (move.cost ? ' · Cut for ' + move.cost : ' · Walk');
    status.textContent = 'Move ' + step + ' of ' + record.route.length + ' · ' + action +
      ' · ' + state.energy + ' energy left · ' + (state.won ? 'Solved' : state.gemsLeft + ' gems left');
    back.disabled = step === 0;
    next.disabled = step === record.route.length;
  }

  demo.querySelector('fieldset').addEventListener('change', draw);
  slider.addEventListener('input', draw);
  back.addEventListener('click', () => { slider.stepDown(); draw(); });
  next.addEventListener('click', () => { slider.stepUp(); draw(); });
  draw();
  demo.hidden = false;
})().catch(() => {
  document.getElementById('opening-demo').replaceWith('The replay could not load.');
});
