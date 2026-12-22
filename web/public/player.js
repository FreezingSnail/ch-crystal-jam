(function () {
  'use strict';
  const configuredPlayerURL = 'https://play.chgame.website/CHGame_Emulator.html';

  function resolveCartUrl(baseURI) {
    return new URL('./coreward.chgame', baseURI);
  }

  function buildPlayerUrl(configuredPlayerURL, cartHref) {
    var player = new URL(configuredPlayerURL);
    player.searchParams.set('rom', cartHref);
    player.searchParams.set('board', 'rev1');
    return player;
  }

  function findEl(doc, id) {
    if (doc && typeof doc.getElementById === 'function') {
      var el = doc.getElementById(id);
      if (el) return el;
    }
    if (doc && typeof doc.querySelector === 'function') {
      return doc.querySelector('#' + id);
    }
    return null;
  }

  function setProp(el, name, value) {
    if (!el) return;
    try { el[name] = value; } catch (e) { /* ignore */ }
    if (typeof el.setAttribute === 'function') el.setAttribute(name, value);
  }

  function initPlayer(documentRef) {
    var doc = documentRef || (typeof document !== 'undefined' ? document : null);
    if (!doc) return null;
    var baseURI = doc.baseURI;
    var cart = resolveCartUrl(baseURI);
    var player = buildPlayerUrl(configuredPlayerURL, cart.href);
    var url = player.toString();
    var iframe = findEl(doc, 'game-frame');
    var link = findEl(doc, 'player-direct-link');
    if (iframe) setProp(iframe, 'src', url);
    if (link) {
      setProp(link, 'href', url);
      setProp(link, 'target', '_blank');
      setProp(link, 'rel', 'noopener');
    }
    return url;
  }

  var api = {
    configuredPlayerURL: configuredPlayerURL,
    resolveCartUrl: resolveCartUrl,
    buildPlayerUrl: buildPlayerUrl,
    initPlayer: initPlayer
  };

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
  if (typeof window !== 'undefined') {
    window.CorewardPlayer = api;
  }
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', function () { initPlayer(document); });
    } else {
      initPlayer(document);
    }
  }
})();
