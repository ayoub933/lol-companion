// Barre de recherche : un joueur (Riot ID), tes amis et les champions proposés en tapant, le retour à ton
// salon.

"use strict";

// ---------- Recherche d'un joueur ----------

// Salon du joueur cherché (search_player) à la place du tien ; null = le tien.
let viewing = null;
let lastState = null;
// Numéro de la dernière recherche : une réponse arrivée après une autre recherche (ou un retour) est ignorée.
let searchTurn = 0;
const REGIONS = ["EUW", "EUNE", "NA", "KR", "BR", "LAN", "LAS", "OCE", "TR", "RU", "JP", "ME", "SEA", "TW", "VN"];
// Écran du moment : salon, sélection des champions ou partie. La recherche ramène à celui d'où elle a été faite.
const screenOf = (state) => (state?.game ? "game" : state?.runes ? "selection" : "lobby");
const BACK = {
  lobby: ["MON PROFIL", "Revenir à ton profil"],
  selection: ["LA SÉLECTION", "Revenir à la sélection des champions"],
  game: ["LA PARTIE", "Revenir à la partie"],
};

function setupSearch() {
  const region = $("search-region");
  region.replaceChildren(...REGIONS.map((code) => el("option", "", code)));
  try {
    region.value = localStorage.getItem("search-region") || "EUW";
  } catch {
    region.value = "EUW";
  }
  region.addEventListener("change", () => {
    try {
      localStorage.setItem("search-region", region.value);
    } catch {
      // Pas de mémoire du navigateur : la région revient à EUW au prochain lancement.
    }
  });
  $("search").addEventListener("submit", async (event) => {
    event.preventDefault();
    closeFriends();
    const text = $("search-input").value.trim();
    // Sans « # » : le premier champion proposé pour ce texte, s'il y en a un.
    if (text && !text.includes("#")) {
      await loadChampions();
      const champ = championMatches(text)[0];
      if (champ) {
        $("search-input").value = champ.name;
        return openChampion(champ.id);
      }
    }
    searchPlayer(text, $("search-region").value);
  });
  $("search-input").addEventListener("click", openFriends);
  $("search-input").addEventListener("input", (event) => {
    searchMessage("");
    friendsQuery = event.target.value.trim().toLowerCase();
    if (friendsOpen) renderFriends();
    else openFriends(true);
  });
  $("search-input").addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    // Échap ferme d'abord la liste d'amis.
    if (friendsOpen) return closeFriends();
    event.target.value = "";
    goBack();
  });
  $("search-back").addEventListener("click", goBack);
  // Un clic ailleurs que sur la barre ou la liste la ferme.
  document.addEventListener(
    "pointerdown",
    (event) => {
      if (friendsOpen && !event.target.closest("#search, #friends")) closeFriends();
    },
    true,
  );
}

// ---------- Tes amis et les champions (sous la barre de recherche) ----------

// Liste du client, ouverte d'un clic sur la barre : ceux qui jouent d'abord, puis ceux en ligne, puis les autres
// (la molette la fait défiler). Le texte tapé après l'ouverture la filtre (pas le joueur déjà affiché dans la
// barre) ; un clic sur un ami ouvre son profil. Relue toutes les 20 s tant qu'elle est ouverte, rien sinon.
// Au-dessus, les champions dont le nom commence par le texte tapé (« da » : Darius) : un clic ouvre leur page.
const FRIEND_STATUS = {
  game: "En partie",
  select: "En sélection",
  queue: "En file",
  lobby: "Dans un salon",
  online: "En ligne",
  away: "Absent",
  mobile: "Sur mobile",
  offline: "Hors ligne",
};
const FRIEND_GROUPS = [
  ["EN JEU", ["game", "select", "queue", "other"]],
  ["EN LIGNE", ["lobby", "online", "away", "mobile"]],
  ["HORS LIGNE", ["offline"]],
];
let friendList = [];
let friendsOpen = false;
let friendsTimer = 0;
let friendsQuery = "";

async function loadFriends() {
  try {
    friendList = await invoke("friends");
  } catch {
    friendList = [];
  }
  if (friendsOpen) renderFriends();
}

// `typed` : ouverte en tapant (le texte tapé filtre déjà) ; sinon d'un clic, toute la liste.
function openFriends(typed = false) {
  if (friendsOpen) return;
  friendsOpen = true;
  if (typed !== true) friendsQuery = "";
  renderFriends();
  loadChampions();
  loadFriends();
  friendsTimer = setInterval(loadFriends, 20000);
}

function closeFriends() {
  if (!friendsOpen) return;
  friendsOpen = false;
  clearInterval(friendsTimer);
  $("friends").hidden = true;
}

function renderFriends() {
  const box = $("friends");
  const query = friendsQuery;
  const champions = championMatches(query);
  const shown = friendList.filter((f) => !query || f.riotId.toLowerCase().includes(query));
  box.hidden = !friendsOpen || (!shown.length && !champions.length);
  // Rien à refaire si les listes, le filtre et la minute n'ont pas changé (les icônes ne sont pas rechargées).
  const key = `${query}|${champions.map((c) => c.id)}|${Math.floor(Date.now() / 60000)}|${JSON.stringify(shown)}`;
  if (box.dataset.key === key) return;
  if (!box.dataset.key?.startsWith(`${query}|`)) box.scrollTop = 0;
  box.dataset.key = key;
  const rows = [];
  if (champions.length) {
    rows.push(el("div", "friend-group", ["CHAMPIONS", el("small", "", String(champions.length))]));
    rows.push(...champions.map(championRow));
  }
  for (const [title, statuses] of FRIEND_GROUPS) {
    const group = shown.filter((f) => statuses.includes(f.status));
    if (!group.length) continue;
    rows.push(el("div", "friend-group", [title, el("small", "", String(group.length))]));
    rows.push(...group.map(friendRow));
  }
  box.replaceChildren(...rows);
}

function friendRow(friend) {
  const row = el("button", `friend ${friend.status}`);
  row.type = "button";
  row.title = `Voir le profil de ${friend.riotId}`;
  const icon = el("img", "friend-icon");
  icon.alt = "";
  icon.loading = "lazy";
  if (friend.icon > 0) setImage(icon, iconUrl(`profile-${friend.icon}`));
  const [name, tag] = friend.riotId.split("#");
  row.append(
    icon,
    el("span", "friend-main", [
      el("span", "friend-name", [name, el("small", "", `#${tag}`)]),
      el("span", "friend-status", [el("i", "friend-dot"), el("span", "friend-text", friendStatus(friend))]),
    ]),
  );
  row.addEventListener("click", () => {
    closeFriends();
    $("search-input").value = friend.riotId;
    searchPlayer(friend.riotId, "", friend.puuid);
  });
  return row;
}

// Tous les champions (client, sinon OP.GG), lus une fois. Pour la recherche, leur nom sans accents ni signes
// (« Kai'Sa » : « kaisa »), chacun de ses mots (« Maître Yi » : « yi ») et leur nom interne (« MonkeyKing »).
let championList = [];
const fold = (text) => (text ?? "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const squash = (text) => fold(text).replace(/[^a-z0-9]/g, "");
async function loadChampions() {
  if (championList.length) return;
  try {
    const list = await invoke("champions");
    championList = list.map((c) => ({
      ...c,
      key: squash(c.name),
      words: fold(c.name).split(/[^a-z0-9]+/).filter(Boolean),
      aliasKey: squash(c.alias),
    }));
  } catch {
    // Client fermé et OP.GG sans réponse : réessayé à la prochaine ouverture de la liste.
    championList = [];
  }
  if (friendsOpen) renderFriends();
}

// Champions proposés pour le texte tapé (pas pour un Riot ID) : ceux dont le nom commence par lui, puis ceux dont un
// mot ou le nom interne commence par lui ; 6 au plus, par ordre alphabétique.
const CHAMPIONS_SHOWN = 6;
function championMatches(text) {
  const query = squash(text);
  if (!query || text.includes("#")) return [];
  const score = (c) =>
    c.key.startsWith(query) ? 0 : c.words.some((w) => w.startsWith(query)) ? 1 : c.aliasKey.startsWith(query) ? 2 : -1;
  return championList
    .map((c) => [score(c), c])
    .filter(([rank]) => rank >= 0)
    .sort((a, b) => a[0] - b[0] || a[1].name.localeCompare(b[1].name, "fr"))
    .slice(0, CHAMPIONS_SHOWN)
    .map(([, c]) => c);
}

function championRow(champ) {
  const row = el("button", "friend champ-suggest");
  row.type = "button";
  row.title = `Voir la page de ${champ.name} : stats, build, duels et meilleurs joueurs`;
  const icon = el("img", "friend-icon");
  icon.alt = "";
  setImage(icon, iconUrl(champ.id));
  row.append(icon, el("span", "friend-name", champ.name));
  row.addEventListener("click", () => {
    closeFriends();
    $("search-input").value = champ.name;
    openChampion(champ.id);
  });
  return row;
}

// File de la partie d'un ami (« SOLO/DUO », « ARAM », « TFT »…) ; vide si inconnue.
const friendQueue = (friend) => QUEUES[friend.queueId] ?? (["TFT", "ARAM"].includes(friend.mode) ? friend.mode : "");
// Depuis combien de minutes un ami est en partie (1 au moins).
const friendMinutes = (friend) => Math.max(1, Math.round((Date.now() - friend.since) / 60000));

// « En partie · Vayne · SOLO/DUO · 12 min », « Sur Valorant », « Hors ligne · il y a 3 jours »…
function friendStatus(friend) {
  const parts = [friend.status === "other" ? `Sur ${friend.product}` : FRIEND_STATUS[friend.status]];
  if (friend.champion) parts.push(friend.champion);
  if (["game", "select", "queue"].includes(friend.status)) {
    const queue = friendQueue(friend);
    if (queue) parts.push(queue);
  }
  if (friend.status === "game" && friend.since > 0) parts.push(`${friendMinutes(friend)} min`);
  if (friend.status === "offline" && friend.lastSeen > 0) parts.push(ago(friend.lastSeen));
  return parts.join(" · ");
}

// `region` vide : celle de ton client ; `puuid` : son compte, quand il est connu (joueur d'une de tes parties).
async function searchPlayer(riotId, region, puuid = "") {
  if (!riotId && !puuid) return;
  if (!puuid && !riotId.includes("#")) {
    return searchMessage("Ajoute son tag : Pseudo#TAG (ex. Faker#KR1), ou tape le nom d'un champion", true);
  }
  const turn = ++searchTurn;
  // Depuis le profil d'un joueur cherché (ou la page d'un champion), le retour mène toujours à l'écran de départ.
  const from = viewing?.from ?? champView?.from ?? screenOf(lastState);
  $("search").classList.add("busy");
  searchMessage(`Recherche de ${riotId || "ce joueur"}${region ? ` en ${region}` : ""}…`);
  try {
    const found = await invoke("search_player", { riotId, region, puuid: puuid || null });
    if (turn !== searchTurn) return;
    champView = null;
    viewing = { ...found, from };
    $("search-input").value = found.riotId;
    if (REGIONS.includes(found.region)) $("search-region").value = found.region;
    searchMessage("");
    closeMatch();
    if (lastState) render(lastState);
    watchLive();
  } catch (error) {
    if (turn === searchTurn) searchMessage(String(error), true);
  } finally {
    if (turn === searchTurn) $("search").classList.remove("busy");
  }
}

// Retour à ton salon ; `redraw` : tout de suite (sinon, le rendu en cours s'en charge).
function leaveSearch(redraw) {
  searchTurn++;
  viewing = null;
  clearInterval(liveTimer);
  champView = null;
  roleView = null;
  $("search-input").value = "";
  $("search").classList.remove("busy");
  searchMessage("");
  if (openGame) closeMatch();
  if (redraw && lastState) render(lastState);
}

// ---------- Partie en cours du joueur affiché ----------

// Le client ne donne la partie en cours que de deux sortes de joueurs : ceux de ta partie (en direct, par l'API de la
// partie) et tes amis (leur statut). Celui des amis est relu à l'ouverture d'un profil, puis chaque minute tant que
// le profil d'un ami reste affiché.
const LIVE_REFRESH = 60000;
let liveTimer = 0;

const samePlayer = (found, puuid, riotId) =>
  (Boolean(found.puuid) && puuid === found.puuid) || (Boolean(riotId) && riotId.toLowerCase() === found.riotId.toLowerCase());

// Sa partie en cours, déjà mise en forme pour la ligne au-dessus de son historique (js/lobby.js, renderLive) ;
// null s'il ne joue pas, ou si le client ne le dit pas.
function liveGameOf(found, state) {
  const game = state?.game;
  const ally = game?.allies.find((p) => samePlayer(found, p.puuid, p.riotId));
  const player = ally ?? game?.enemies.find((p) => samePlayer(found, p.puuid, p.riotId));
  if (player) {
    // Son vis-à-vis : le joueur d'en face au même poste (aucun dans les modes sans postes).
    const facing = LANE_NAMES[player.position] ? (ally ? game.enemies : game.allies).find((p) => p.position === player.position) : null;
    return {
      champion: player.champion,
      championId: player.championId,
      skinId: player.skinId,
      opponent: facing && { champion: facing.champion, championId: facing.championId, skinId: facing.skinId, me: facing.me },
      // Son équipe et son poste ; la file, c'est la tienne.
      meta: [player.me ? "TOI" : ally ? "TON ÉQUIPE" : "EN FACE", CLIENT_POSITIONS[player.position.toLowerCase()]],
      // Pendant l'écran de chargement : ni temps de jeu ni score.
      score: game.ready ? `${player.kills}/${player.deaths}/${player.assists}` : "",
      level: player.level,
      // En minutes, comme pour un ami : la ligne n'est refaite qu'une fois par minute (et à chaque kill).
      time: game.ready ? `${Math.max(1, Math.floor(game.gameTime / 60))} min` : "—",
      when: game.ready ? "en cours" : "chargement",
      source: "Dans ta partie, en direct",
    };
  }
  const friend = friendList.find((f) => f.status === "game" && samePlayer(found, f.puuid, f.riotId));
  if (!friend) return null;
  return {
    champion: friend.champion,
    championId: friend.championId,
    skinId: 0,
    opponent: null,
    meta: [friendQueue(friend)],
    score: "",
    level: 0,
    time: friend.since > 0 ? `${friendMinutes(friend)} min` : "—",
    when: "en cours",
    source: "D'après son statut dans ta liste d'amis",
  };
}

// À l'ouverture d'un profil, client connecté : le statut de tes amis (sa partie en cours, s'il en est un), relu
// ensuite chaque minute tant que son profil reste affiché.
async function watchLive() {
  clearInterval(liveTimer);
  const shown = viewing;
  if (!shown || !lastState?.clientFound) return;
  await loadFriends();
  if (viewing !== shown) return;
  render(lastState);
  if (!friendList.some((f) => samePlayer(shown, f.puuid, f.riotId))) return;
  liveTimer = setInterval(async () => {
    await loadFriends();
    if (viewing === shown && lastState) render(lastState);
  }, LIVE_REFRESH);
}

// Profil d'un joueur d'un clic (détail d'une partie, joueurs de la partie en cours).
function profileLink(node, riotId, puuid, region) {
  if (!riotId && !puuid) return node;
  node.classList.add("profile-link");
  node.title = `Voir le profil de ${riotId || "ce joueur"}`;
  node.addEventListener("click", (event) => {
    event.stopPropagation();
    if (openGame) closeMatch();
    searchPlayer(riotId, region, puuid);
  });
  return node;
}

function searchMessage(text, error = false) {
  $("search-msg").hidden = !text;
  $("search-msg").textContent = text;
  $("search-msg").classList.toggle("error", error);
}
