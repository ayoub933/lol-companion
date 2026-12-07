// Commun à tous les écrans : API de Tauri, phases du client, postes et files, images du client, mise en
// forme (nombres, durées, couleurs) et petits éléments (cases de chiffres, barres).

"use strict";

const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// Phase du client (/lol-gameflow/v1/gameflow-phase), telle que l'en-tête l'affiche.
const PHASES = {
  None: "CLIENT CONNECTÉ",
  Lobby: "SALON",
  Matchmaking: "EN RECHERCHE",
  CheckedIntoTournament: "INSCRIT AU TOURNOI",
  ReadyCheck: "PARTIE TROUVÉE",
  ChampSelect: "SÉLECTION",
  GameStart: "LANCEMENT",
  FailedToLaunch: "ÉCHEC DU LANCEMENT",
  InProgress: "EN PARTIE",
  Reconnect: "RECONNEXION",
  WaitingForStats: "FIN DE PARTIE",
  PreEndOfGame: "FIN DE PARTIE",
  EndOfGame: "FIN DE PARTIE",
  TerminatedInError: "PARTIE INTERROMPUE",
};

// Postes au sens d'OP.GG (sélection, historique).
const POSITIONS = { top: "TOP", jungle: "JUNGLE", mid: "MILIEU", adc: "BAS", support: "SUPPORT" };
// Postes tels que le client les nomme en sélection, en abrégé pour la liste des champions.
const CLIENT_POSITIONS = { top: "TOP", jungle: "JGL", middle: "MID", bottom: "BOT", utility: "SUP" };
// Postes au sens d'OP.GG, en abrégé pour les lignes de l'historique.
const SHORT_POSITIONS = { top: "TOP", jungle: "JGL", mid: "MID", adc: "BOT", support: "SUP" };
// Postes de la partie en cours, dans l'ordre du face-à-face.
const LANES = [
  ["TOP", "TOP"],
  ["JUNGLE", "JUNGLE"],
  ["MIDDLE", "MILIEU"],
  ["BOTTOM", "BAS"],
  ["UTILITY", "SUPPORT"],
];
const LANE_NAMES = Object.fromEntries(LANES);
// Style de jeu conseillé par OP.GG ("even" : rien à ajouter, le duel est déjà dit équilibré).
const PLAY_STYLES = { defensive: "joue prudemment", aggressive: "joue agressif", even: "" };
const TIERS = {
  IRON: "Fer",
  BRONZE: "Bronze",
  SILVER: "Argent",
  GOLD: "Or",
  PLATINUM: "Platine",
  EMERALD: "Émeraude",
  DIAMOND: "Diamant",
  MASTER: "Maître",
  GRANDMASTER: "Grand Maître",
  CHALLENGER: "Challenger",
};
// À partir de Maître : pas de division, seulement des LP.
const APEX = ["MASTER", "GRANDMASTER", "CHALLENGER"];
// Files d'attente (queues.json de Riot), en court.
const QUEUES = {
  0: "PERSONNALISÉE",
  400: "NORMALE",
  420: "SOLO/DUO",
  430: "AVEUGLE",
  440: "FLEXIBLE",
  450: "ARAM",
  480: "SWIFTPLAY",
  490: "PARTIE RAPIDE",
  700: "CLASH",
  900: "URF",
  1700: "ARENA",
  1710: "ARENA",
  1900: "URF",
};

const $ = (id) => document.getElementById(id);

// Crée un élément : el("span", "classe", "texte") ou el("div", "classe", [enfants ou textes]).
function el(tag, className, content) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (Array.isArray(content)) node.append(...content.filter((c) => c != null && c !== false && c !== ""));
  else if (content != null) node.textContent = String(content);
  return node;
}

// ---------- Images servies par l'app depuis le client (lcu://localhost/...) ----------

const iconUrl = (id) => convertFileSrc(String(id), "lcu");
const splashUrl = (skinId) => convertFileSrc(`splash-${skinId}`, "lcu");
const tileUrl = (skinId) => convertFileSrc(`tile-${skinId}`, "lcu");

// Met une image du client dans <img> (rien à faire si c'est déjà la bonne).
// Si le client était trop occupé pour la donner, on réessaie une fois, 2 secondes plus tard ; toujours rien
// (client fermé) : l'image est cachée, sa case reste.
function setImage(img, url) {
  if (img.dataset.url === url) return;
  img.dataset.url = url;
  img.classList.remove("missing");
  img.onerror = () => {
    img.onerror = () => img.classList.add("missing");
    setTimeout(() => {
      if (img.dataset.url === url) img.src = `${url}?retry`;
    }, 2000);
  };
  img.src = url;
}

// Illustration d'un skin : cachée tant qu'elle n'est pas chargée (les bandes de couleur restent derrière).
// 0 = pas d'illustration.
function setArt(img, skinId) {
  if (!skinId) {
    img.hidden = true;
    delete img.dataset.url;
    img.removeAttribute("src");
    return;
  }
  const url = splashUrl(skinId);
  if (img.dataset.url === url) return;
  img.hidden = true;
  img.onload = () => {
    if (img.dataset.url === url || img.dataset.url === `${url}?retry`) img.hidden = false;
  };
  setImage(img, url);
}

// Icône d'un champion ; inconnu du client : son initiale ; pas encore choisi : case vide.
function champIcon(id, name) {
  if (id > 0) {
    const img = el("img", "icon");
    img.alt = "";
    setImage(img, iconUrl(id));
    return img;
  }
  return el("span", name ? "icon" : "icon slot", name ? name.charAt(0) : "");
}

// Icône d'un champion avec son skin (le carré du skin dans le client) ; skin inconnu, ou carré que le client n'a pas
// donné : son icône habituelle.
function skinIcon(skinId, championId, name) {
  if (!(skinId > 0) || !(championId > 0)) return champIcon(championId, name);
  const img = el("img", "icon skin");
  img.alt = "";
  img.onerror = () => setImage(img, iconUrl(championId));
  img.src = tileUrl(skinId);
  return img;
}

// ---------- Mise en forme ----------

const number = (value, digits = 1) => value.toLocaleString("fr-FR", { maximumFractionDigits: digits });
// Toujours une décimale : « 5,0 ».
const decimal = (value) => value.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const whole = (value) => Math.round(value).toLocaleString("fr-FR");
const kda = (k, d, a) => decimal((k + a) / Math.max(d, 1));
const upper = (text) => (text ?? "").toLocaleUpperCase("fr-FR");
const plural = (count, word) => `${count} ${word}${count > 1 ? "s" : ""}`;
// « +950 », « −500 », « 0 ».
const signed = (n) => (n > 0 ? `+${whole(n)}` : n < 0 ? `−${whole(-n)}` : "0");
const signClass = (n) => (n > 0 ? "pos" : n < 0 ? "neg" : "even");
// Écart d'or : en dessous de 100 pièces, à égalité ; pas encore connu : « even » aussi.
const EVEN_GOLD = 100;
const gapClass = (gap) => (gap == null || Math.abs(gap) < EVEN_GOLD ? "even" : signClass(gap));
// « vs Sett » quand runes et build viennent du duel.
const versus = (runes) => (runes.matchup?.applied ? ` vs ${runes.matchup.opponent}` : "");

function clock(seconds) {
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

// Victoires en vert-bleu, défaites en rouge-rose : « 12–7 ».
const record = (wins, losses, separator = "–") => [el("span", "win", wins), separator, el("span", "loss", losses)];

// Emblème d'un rang (image du client, le nom au survol). Si l'image manque, même après un nouvel essai
// 2 secondes plus tard, le nom du rang en texte à sa place ; `quiet` (le rang est déjà écrit à côté) : rien.
function emblem(tier, size, quiet = false) {
  const name = TIERS[tier] ?? tier;
  const box = el("span", `emblem ${size}`);
  box.title = name;
  const img = document.createElement("img");
  img.alt = name;
  const url = iconUrl(`rank-${tier.toLowerCase()}`);
  img.onerror = () => {
    if (img.dataset.retried && quiet) return box.classList.add("missing");
    if (img.dataset.retried) return box.replaceWith(el("span", "tier-name", upper(name)));
    img.dataset.retried = "1";
    setTimeout(() => (img.src = `${url}?retry`), 2000);
  };
  img.src = url;
  box.append(img);
  return box;
}

// Rang : son emblème et sa division (« II ») ; à partir de Maître, ses LP. « NON CLASSÉ » sans rang.
// Rien n'est refait si le rang affiché n'a pas changé (l'image ne clignote pas).
function setRank(node, rank, size, withLp = false) {
  const key = rank ? `${rank.tier}|${rank.division}|${withLp ? rank.lp : ""}|${size}` : "";
  if (node.dataset.rank === key && node.childElementCount) return;
  node.dataset.rank = key;
  if (!rank?.tier) return node.replaceChildren(el("span", "tier-name", "NON CLASSÉ"));
  const apex = APEX.includes(rank.tier);
  const detail = apex ? (withLp ? `${rank.lp} LP` : "") : rank.division;
  node.replaceChildren(emblem(rank.tier, size), ...(detail ? [el("span", "division", detail)] : []));
}

// Taille du nom selon sa longueur, pour qu'il tienne sur une ligne.
function setName(node, text, waiting = false) {
  node.textContent = text;
  node.classList.toggle("waiting", waiting);
  node.classList.toggle("mid", text.length > 8 && text.length <= 11);
  node.classList.toggle("long", text.length > 11);
}

const cell = ([label, value, className]) =>
  el("div", "cell", [el("div", "k", label), el("div", `v ${className ?? ""}`, value)]);
const numCell = (label, value) => el("div", "num-cell", [el("span", "k", label), el("span", "v", value)]);
const bar = (rate) => {
  const fill = el("span");
  fill.style.width = `${Math.max(0, Math.min(100, rate))}%`;
  return el("div", "bar", [fill]);
};
