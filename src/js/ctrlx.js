// L'app par-dessus le jeu (Ctrl+X) : les 10 joueurs en cartes et ton build.

"use strict";

// ---------- L'app par-dessus le jeu (Ctrl+X) ----------

// Les 10 joueurs en cartes, ton équipe en haut, chaque équipe rangée par poste : l'illustration de leur skin, puis
// leur saison en classée d'après OP.GG (% de victoires et KDA, en tout et sur le champion joué) et leurs champions
// préférés. À droite, ton build (le même que sur l'écran de partie). Un clic sur une carte : le profil du joueur.
let panelOpen = false;
// KDA des cartes (réglage) : true = ratio (2,6) ; false = éliminations, morts et assistances par partie (4,5 / 7,1 / 8).
let kdaRatio = false;
// % de victoires : bleu clair à partir de 55 %, rouge à 45 % ou moins ; gris en dessous de 10 parties (trop peu).
const rateClass = (wins, games) => (games < 10 ? "rate-few" : wins >= 0.55 * games ? "rate-hi" : wins <= 0.45 * games ? "rate-lo" : "");
// KDA : bleu clair à partir de 3,5, rouge en dessous de 2.
const kdaClass = (value) => (value >= 3.5 ? "rate-hi" : value < 2 ? "rate-lo" : "");
const ratio = (k, d, a) => (k + a) / Math.max(d, 1);

function renderPanel(game) {
  $("panel-board").hidden = !game;
  if (!game) return;
  const everyone = [...game.allies, ...game.enemies];
  fillTeam($("pb-allies"), game.allies, false, game.ready, everyone);
  fillTeam($("pb-enemies"), game.enemies, true, game.ready, everyone);
  // Ton build : dès le début de la partie (pendant le chargement, rien encore).
  const build = game.ready && game.build;
  $("pb-gb").hidden = !build;
  $("pb-gb-empty").hidden = Boolean(build);
  $("pb-gb-empty").textContent = game.ready
    ? "Pas de build pour cette partie : mode sans postes, ou OP.GG sans réponse."
    : "Ton build arrive au début de la partie.";
  if (build) fillBuild($("pb-gb"), $("pb-build-aside"), game);
  else $("pb-build-aside").textContent = "";
  // En bas : l'or en objets de chaque équipe et l'écart (bleu : ton équipe devant ; rouge : eux).
  const [ours, theirs] = [teamValue(game.allies), teamValue(game.enemies)];
  const known = game.ready && ours != null && theirs != null;
  $("pb-gold").hidden = !known;
  if (known) {
    const gap = ours - theirs;
    const line = $("pb-gold");
    line.replaceChildren(
      glyph("gold"),
      el("span", "pb-gold-k", "OR"),
      el("span", "pb-gold-mine", whole(ours)),
      el("span", "pb-gold-vs", "–"),
      el("span", "pb-gold-theirs", whole(theirs)),
      el("span", `pb-gold-gap ${gapClass(gap)}`, signed(gap)),
    );
    line.title = "Valeur des objets achetés par chaque équipe (au prix de la boutique) et l'écart";
  }
}

// Une carte par joueur, gardée d'un tour à l'autre : son illustration ne se recharge pas. Ta carte (en bleu) et celle
// de ton vis-à-vis, le joueur d'en face à ton poste (en orange), sont mises en valeur (voir css/ctrlx.css).
function fillTeam(row, players, enemy, ready, everyone) {
  const ids = players.map((p) => p.championId).join(",");
  if (row.dataset.ids !== ids) {
    row.dataset.ids = ids;
    row.replaceChildren(...players.map(() => panelCard(enemy)));
  }
  const myLane = everyone.find((p) => p.me)?.position;
  const facing = (player) => enemy && Boolean(LANE_NAMES[player.position]) && player.position === myLane;
  players.forEach((player, i) => fillCard(row.children[i], player, ready, everyone, facing(player)));
}

function panelCard(enemy) {
  const card = el("button", `pb-card ${enemy ? "enemy" : "ally"}`);
  card.type = "button";
  const skin = el("img", "pb-skin");
  skin.alt = "";
  card.append(
    el("div", "pb-art", [skin, el("span", "pb-fade"), el("div", "pb-marks"), el("div", "pb-who")]),
    el("div", "pb-info"),
  );
  return card;
}

function fillCard(card, player, ready, everyone, opponent) {
  const key = JSON.stringify([player, ready, kdaRatio, opponent]);
  if (card.dataset.key === key) return;
  card.dataset.key = key;
  card.classList.toggle("me", player.me);
  card.classList.toggle("opp", opponent);
  setImage(card.querySelector(".pb-skin"), iconUrl(`loadscreen-${player.skinId || player.championId * 1000}`));
  const mates = player.group ? everyone.filter((q) => q !== player && q.group === player.group).map((q) => q.champion) : [];
  const recent = player.recent;
  const streak = recent && Math.abs(recent.streak) >= 3 ? recent.streak : 0;
  const streakMark = streak
    ? el("span", `streak ${streak > 0 ? "win" : "loss"}`, `${Math.abs(streak)} ${streak > 0 ? "V" : "D"}`)
    : null;
  if (streakMark) streakMark.title = `${Math.abs(streak)} ${streak > 0 ? "victoires" : "défaites"} d'affilée`;
  card.querySelector(".pb-marks").replaceChildren(
    ...[groupMark(player, mates), metMark(player), smurfMark(player), otpMark(player), streakMark].filter(Boolean),
  );
  // En bas de l'illustration : son champion, puis son pseudo et, en partie, son niveau et son score à droite (pas au
  // milieu de l'illustration : ses pastilles peuvent y prendre deux lignes).
  const name = player.riotId ? player.riotId.split("#")[0] : player.rankHidden ? "Joueur masqué" : "";
  const live = ready && el("span", "pb-live", `niv. ${player.level} · ${player.kills}/${player.deaths}/${player.assists}`);
  card.querySelector(".pb-who").replaceChildren(
    el("span", "pb-champ", upper(player.champion)),
    el("span", "pb-sub", [el("span", "pb-name", name), live]),
  );
  // Rang, champion, saison et préférés (traits entre eux), ou un message (mode streamer, pas de saison…).
  const info = panelInfo(player);
  card.querySelector(".pb-info").replaceChildren(...info);
  card.querySelector(".pb-info").classList.toggle("stats", info.length > 2);
  card.classList.toggle("profile-link", Boolean(!player.me && (player.riotId || player.puuid)));
  card.title = card.classList.contains("profile-link") ? `Voir le profil de ${player.riotId || "ce joueur"}` : "";
  card.onclick = card.classList.contains("profile-link") ? () => searchPlayer(player.riotId, "", player.puuid) : null;
}

// Petits dessins fixes (aucune donnée extérieure) pour lire les stats d'un coup d'œil, sans libellés : épées (KDA),
// coupe (la saison), étoile (ses préférés), pièces (l'or).
const GLYPHS = {
  gold: `<ellipse cx="12" cy="6.5" rx="7" ry="3"/><path d="M5 6.5v5c0 1.7 3.1 3 7 3s7-1.3 7-3v-5"/><path d="M5 11.5v5c0 1.7 3.1 3 7 3s7-1.3 7-3v-5"/>`,
  kills: `<path d="M4 4l10.5 10.5"/><path d="M12.5 17.5l5-5"/><path d="M16 16l4 4"/><path d="M20 4L9.5 14.5"/><path d="M6.5 12.5l5 5"/><path d="M8 16l-4 4"/>`,
  season: `<path d="M8 4h8v5a4 4 0 0 1-8 0z"/><path d="M8 6H5c0 2.5 1.5 4 3.5 4M16 6h3c0 2.5-1.5 4-3.5 4"/><path d="M12 13v4"/><path d="M8.5 21h7l-.8-4H9.3z"/>`,
  star: `<path d="M12 3l2.7 5.6 6.1.8-4.4 4.3 1 6.1L12 17l-5.4 2.8 1-6.1-4.4-4.3 6.1-.8z"/>`,
};

function glyph(name, title = "") {
  const node = el("span", `glyph ${name}`);
  node.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${GLYPHS[name]}</svg>`;
  if (title) node.title = title;
  return node;
}

// Sous l'illustration : son rang, puis ce qui se lit d'un coup d'œil, en gros : son % de victoires et son KDA sur
// le champion qu'il joue (son icône devant), puis sur toute sa saison (la coupe devant), et ses champions préférés
// (l'étoile devant).
function panelInfo(player) {
  if (player.rankHidden || !player.riotId) return [el("p", "pb-wait", "Mode streamer : rang et saison masqués")];
  // Son rang, sans son nom : l'emblème, la division et les LP (« II · 45 LP », les LP seuls à partir de Maître). Le
  // nom au survol de l'emblème, ou à sa place si l'image manque.
  const tier = player.rank?.tier;
  const division = tier && !APEX.includes(tier) ? player.rank.division : "";
  const rank = el(
    "div",
    "pb-rank",
    tier ? [emblem(tier, "small"), `${division ? `${division} · ` : ""}${whole(player.rank.lp)} LP`] : [player.rank ? "Non classé" : "—"],
  );
  const season = player.season;
  if (!season) return [rank, el("p", "pb-wait", player.seasonError || "Saison : lecture d'OP.GG…")];
  if (!season.games) return [rank, el("p", "pb-wait", "Pas de classée cette saison")];
  // Une ligne : un dessin (ou l'icône du champion), son % de victoires et ses parties, son KDA : en ratio à droite
  // (2,6), ou par partie dessous (4,5 / 7,1 / 8) selon le réglage. `played` : les parties dont viennent ses
  // éliminations, morts et assistances.
  const line = (mark, wins, games, kills, deaths, assists, played, title, big) => {
    const value = ratio(kills, deaths, assists);
    const rate = el("span", `pb-rate ${games ? rateClass(wins, games) : "rate-few"}`, games ? `${Math.round((wins / games) * 100)} %` : "—");
    const count = el("span", "pb-games", games ? `${whole(games)} parties` : "0 partie");
    const kdaClassName = games ? kdaClass(value) : "rate-few";
    const per = (n) => number(n / Math.max(played, 1), 1);
    const average = games ? `${per(kills)} / ${per(deaths)} / ${per(assists)}` : "—";
    const row = kdaRatio
      ? el("div", `pb-line${big ? " big" : ""}`, [
          mark,
          el("span", "pb-rate-box", [rate, count]),
          el("span", `pb-kda ${kdaClassName}`, [glyph("kills"), games ? decimal(value) : "—"]),
        ])
      : el("div", `pb-line split${big ? " big" : ""}`, [
          mark,
          el("span", "pb-rate-box", [el("span", "pb-rate-row", [rate, count]), el("span", `pb-kda-avg ${kdaClassName}`, average)]),
        ]);
    row.title = games ? `${title}, KDA ${decimal(value)} (${average} par partie)` : title;
    return row;
  };
  const champ = season.champions.find((c) => c.championId === player.championId);
  const onChamp = champ
    ? line(
        champIcon(player.championId, player.champion),
        champ.wins,
        champ.games,
        champ.kills,
        champ.deaths,
        champ.assists,
        champ.games,
        `Avec ${player.champion} cette saison : ${champ.wins} victoires sur ${whole(champ.games)} parties classées`,
        true,
      )
    : line(champIcon(player.championId, player.champion), 0, 0, 0, 0, 0, 0, `Pas parmi ses champions les plus joués en classée cette saison`, true);
  // Ses éliminations, morts et assistances viennent de ses champions les plus joués : leurs parties.
  const listed = season.champions.reduce((sum, c) => sum + c.games, 0);
  const all = line(
    glyph("season"),
    season.wins,
    season.games,
    season.kills,
    season.deaths,
    season.assists,
    listed,
    `Saison : ${season.wins} victoires sur ${whole(season.games)} parties classées (solo et flexible) ; KDA sur ses champions les plus joués`,
    false,
  );
  // Ses 3 champions les plus joués, leur % de victoires dessous.
  const favs = season.champions.slice(0, 3).map((c) => {
    const node = el("span", "pb-fav", [
      champIcon(c.championId, c.name),
      el("span", rateClass(c.wins, c.games), `${Math.round((c.wins / Math.max(c.games, 1)) * 100)} %`),
    ]);
    node.title = `${c.name} : ${whole(c.games)} parties, ${Math.round((c.wins / Math.max(c.games, 1)) * 100)} % de victoires, KDA ${kda(c.kills, c.deaths, c.assists)}`;
    return node;
  });
  // Centrés dans la carte, l'étoile à gauche.
  return [rank, onChamp, all, el("div", "pb-favs", [glyph("star", "Ses champions les plus joués cette saison"), el("div", "pb-favs-list", favs)])];
}
