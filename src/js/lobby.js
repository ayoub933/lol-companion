// Salon : ton profil, ta forme, tes champions du moment, la dernière partie (et son bilan en une ligne),
// ton historique, la courbe de tes LP, les médailles du score carry.

"use strict";

// ---------- Salon ----------

// Illustration du salon : le skin de ta dernière partie suivie par l'app,
// sinon l'illustration de base du dernier champion que tu as joué.
function heroSkin(state) {
  const last = state.history?.last;
  const recent = state.profile?.lastChampionId || 0;
  if (last?.skinId && (!recent || recent === last.championId)) return last.skinId;
  const champion = recent || last?.championId || 0;
  return champion > 0 ? champion * 1000 : 0;
}

function renderPlayer(state, show) {
  for (const id of ["player", "form", "moment"]) $(id).hidden = !show;
  if (!show) return;
  const riotId = state.riotId ?? "";
  const cut = riotId.lastIndexOf("#");
  const name = cut >= 0 ? riotId.slice(0, cut) : riotId;
  const tag = cut >= 0 ? riotId.slice(cut + 1) : "";
  const title = name ? upper(name) : "CONNEXION…";
  $("riot-name").textContent = title;
  $("riot-name").className = `name-box ${title.length > 12 ? "long" : title.length > 9 ? "mid" : ""}`;
  const line = [tag && `#${upper(tag)}`, state.searched?.region, state.summonerLevel != null && `NIVEAU ${state.summonerLevel}`];
  $("riot-tag").textContent = line.filter(Boolean).join(" · ");
  $("riot-tag").hidden = !$("riot-tag").textContent;
  setArt($("player-art"), heroSkin(state));

  const profile = state.profile;
  $("solo-rank").hidden = !profile;
  if (profile) {
    setRank($("solo-tier"), profile.solo, "big");
    $("solo-lp").textContent = profile.solo?.tier ? `${profile.solo.lp} LP` : "";
  }
  renderFigures(profile);
  renderForm(profile);
  renderMoment(profile);
}

// Profil pas encore lu : des tirets.
function renderFigures(profile) {
  if (!profile) {
    for (const id of ["solo-rate", "recent-record", "flex-tier"]) $(id).replaceChildren(el("span", "faint", "—"));
    delete $("flex-tier").dataset.rank;
    $("solo-rate-sub").textContent = "lecture du profil…";
    for (const id of ["recent-sub", "flex-sub"]) $(id).textContent = "";
    return;
  }
  const solo = profile.solo;
  const soloGames = solo ? solo.wins + solo.losses : 0;
  $("solo-rate-sub").title = solo?.recordFromOpgg
    ? "Le client ne donne pas les défaites des autres joueurs : victoires et défaites d'OP.GG (parfois en retard de quelques parties)."
    : "";
  if (solo?.lossesHidden) {
    // Défaites cachées par le client, et OP.GG n'a pas répondu : ses victoires seulement.
    $("solo-rate").replaceChildren(whole(solo.wins), el("small", "", " V"));
    $("solo-rate-sub").textContent = "victoires en solo/duo · défaites inconnues";
  } else if (soloGames) {
    $("solo-rate").replaceChildren(number((solo.wins / soloGames) * 100, 0), el("small", "", " %"));
    const source = solo.recordFromOpgg ? " (OP.GG)" : "";
    $("solo-rate-sub").textContent = `victoires en solo/duo · ${plural(soloGames, "partie")}${source}`;
  } else {
    $("solo-rate").replaceChildren(el("span", "faint", "—"));
    $("solo-rate-sub").textContent = "solo/duo : aucune partie classée";
  }

  const games = profile.recentGames;
  if (games) {
    $("recent-record").replaceChildren(...record(profile.recentWins, games - profile.recentWins));
    $("recent-sub").textContent = games > 1 ? `sur les ${games} dernières parties` : "sur ta dernière partie";
  } else {
    $("recent-record").replaceChildren(el("span", "faint", "—"));
    $("recent-sub").textContent = "aucune partie récente";
  }

  const flex = profile.flex;
  if (flex?.tier) {
    setRank($("flex-tier"), flex, "mid");
    $("flex-sub").textContent = `flexible · ${flex.lp} LP`;
  } else {
    $("flex-tier").replaceChildren(el("span", "faint", "—"));
    delete $("flex-tier").dataset.rank;
    $("flex-sub").textContent = "flexible : non classé";
  }
}

// Une barre par partie, de la plus ancienne (à gauche) à la plus récente (à droite) : pleine = victoire, creuse = défaite.
function renderForm(profile) {
  const results = profile?.recentResults ?? [];
  for (const id of ["form-strip", "form-legend"]) $(id).hidden = !results.length;
  $("form-aside").textContent = "";
  if (!results.length) return;
  const wins = results.filter(Boolean).length;
  const count = results.length;
  $("form-aside").textContent = `${count} dernière${count > 1 ? "s" : ""} · ${number((wins / count) * 100, 0)} %`;
  $("form-strip").setAttribute(
    "aria-label",
    `Tes ${count} dernières parties, de la plus ancienne à la plus récente : ${plural(wins, "victoire")} et ${plural(count - wins, "défaite")}`,
  );
  // Le profil les donne de la plus récente à la plus ancienne.
  $("form-strip").replaceChildren(...[...results].reverse().map((win) => el("span", win ? "w" : "l")));
}

function renderMoment(profile) {
  const list = profile?.recentChampions ?? [];
  $("moment-empty").hidden = list.length > 0;
  $("moment-empty").textContent = profile ? "Aucune partie récente." : "Lecture de tes dernières parties…";
  $("moment-aside").textContent = list.some((c) => c.meta) ? "tier OP.GG" : "";
  $("moment-cards").replaceChildren(
    ...list.map((c) =>
      el("div", "mcard", [
        champIcon(c.championId, c.name),
        el("span", "mname", upper(c.name)),
        el("span", "games", plural(c.games, "partie")),
        metaLine(c.meta),
        el("span", "rec", record(c.wins, c.games - c.wins, " – ")),
      ]),
    ),
  );
}

const place = (n) => (n === 1 ? "1er" : `${n}e`);
// Sa place dans le classement d'OP.GG : tier (1 = le meilleur, chacun sa couleur), poste, victoires, et places
// gagnées (▲) ou perdues (▼) depuis le patch précédent.
function metaLine(meta) {
  if (!meta) return null;
  const moved = meta.rankPrevPatch > 0 ? meta.rankPrevPatch - meta.rank : null;
  const trend =
    moved == null
      ? null
      : el("span", `trend ${moved > 0 ? "up" : moved < 0 ? "down" : "same"}`, moved > 0 ? `▲${moved}` : moved < 0 ? `▼${-moved}` : "=");
  const line = el("div", "mmeta", [
    el("span", `opgg-tier t${meta.tier}`, `T${meta.tier}`),
    el("span", "mpos", SHORT_POSITIONS[meta.position] ?? ""),
    el("span", "mwr", `${number(meta.winRate * 100, 0)}\u202f%`),
    trend,
  ]);
  const before = meta.rankPrevPatch > 0 ? ` (${place(meta.rankPrevPatch)} au patch précédent)` : "";
  line.title =
    `OP.GG, ${POSITIONS[meta.position] ?? meta.position} : tier ${meta.tier}, ${place(meta.rank)} sur ${meta.ranked}${before}, ` +
    `${number(meta.winRate * 100, 1)} % de victoires`;
  return line;
}

// « il y a 25 min », « il y a 3 h », « hier », « il y a 4 j », puis la date.
const relative = new Intl.RelativeTimeFormat("fr", { numeric: "auto", style: "short" });
function ago(ms) {
  const minutes = Math.round((Date.now() - ms) / 60000);
  if (minutes < 1) return "à l'instant";
  if (minutes < 60) return relative.format(-minutes, "minute");
  const hours = Math.round(minutes / 60);
  if (hours < 24) return relative.format(-hours, "hour");
  const days = Math.round(hours / 24);
  if (days < 7) return relative.format(-days, "day");
  return new Date(ms).toLocaleDateString("fr-FR", { day: "numeric", month: "short" });
}
// Fin de la partie (le client donne son début et sa durée).
const ended = (game) => game.date + game.duration * 1000;
const queueName = (game) => QUEUES[game.queueId] ?? (game.mapId === 12 ? "ARAM" : "AUTRE MODE");

// Tes 10 dernières parties (liste du client) : la plus récente en grand, avec toutes ses stats,
// les autres en lignes. Victoire en vert-bleu, défaite en rouge-rose.
function renderHistory(state, show) {
  $("history").hidden = !show;
  if (!show) return;
  const games = state.profile?.matches ?? [];
  const local = state.history?.last;
  // Une partie que l'app vient d'enregistrer peut manquer encore dans la liste du client. Celle qui vient de finir
  // n'a d'abord que les stats de l'écran de fin du client (endGame), le temps que l'app l'enregistre.
  const known = local && !(games[0]?.date >= local.date) ? local : games[0];
  const end = state.endGame;
  const featured = end && !(known && (known.gameId === end.gameId || known.date >= end.date)) ? end : known;
  // Profil d'un joueur en partie : sa partie en cours au-dessus, une ligne de moins en dessous.
  const live = state.live ?? null;
  renderLive(live);
  const rows = games.filter((g) => g.gameId !== featured?.gameId).slice(0, (featured ? 9 : 10) - (live ? 1 : 0));
  $("history-empty").hidden = Boolean(featured || rows.length || state.recording);
  $("history-empty").textContent = state.profile ? "Aucune partie récente." : "Lecture de ton historique…";
  renderFeatured(featured, state.recording, local?.gameId === featured?.gameId ? local : null);
  $("history-rows").replaceChildren(...rows.map(historyRow));
  markOpenGame();
  const shown = [featured, ...rows].filter(Boolean);
  const wins = shown.filter((g) => g.win).length;
  $("history-aside").replaceChildren(
    ...(shown.length ? [`${shown.length > 1 ? `${shown.length} dernières` : "dernière"} · `, ...record(wins, shown.length - wins)] : []),
    ...(state.searched?.source === "opgg" ? [" · OP.GG"] : []),
  );
}

// Après la partie : tes stats exactes (CS compris), d'après l'historique du client.
function renderFeatured(last, recording, recorded) {
  const reviewed = renderLastReview(recording ? null : recorded);
  $("last-game").hidden = !last && !recording;
  // Cliquable seulement avec une partie à ouvrir.
  delete $("last-game").dataset.game;
  $("last-game").removeAttribute("role");
  $("last-game").removeAttribute("tabindex");
  $("last-game").onclick = $("last-game").onkeydown = null;
  if (last) clickable($("last-game"), last);
  if (!last) {
    if (!recording) return;
    $("last-game").className = "panel last neutral";
    $("last-result").textContent = "TERMINÉE";
    $("last-result").className = "result neutral";
    $("last-meta").textContent = "DERNIER MATCH";
    $("last-lp").replaceChildren();
    $("last-versus").replaceChildren(el("span", "muted", "Récupération de tes stats dans l'historique du client…"));
    $("last-grid").replaceChildren();
    $("last-when").textContent = "";
    return;
  }
  $("last-game").className = `panel last${last.win ? "" : " lost"}`;
  $("last-result").textContent = last.win ? "VICTOIRE" : "DÉFAITE";
  $("last-result").className = `result${last.win ? "" : " lost"}`;
  $("last-lp").replaceChildren(...[lpBadge(last.lpChange, "big")].filter(Boolean));
  $("last-meta").textContent = ["DERNIER MATCH", queueName(last), clock(last.duration)].join(" · ");
  $("last-versus").replaceChildren(
    ...[
      el("span", "champ ally", upper(last.champion)),
      last.opponent && el("span", "vs", "VS"),
      last.opponent && el("span", "champ enemy", upper(last.opponent)),
      POSITIONS[last.position] && el("span", "lane-name", POSITIONS[last.position]),
    ].filter(Boolean),
  );
  const minutes = last.duration / 60;
  $("last-grid").replaceChildren(
    ...[
      ["KDA", `${last.kills}/${last.deaths}/${last.assists}`],
      ["Ratio KDA", kda(last.kills, last.deaths, last.assists), last.win ? "win" : "loss"],
      [`CS · ${decimal(last.cs / Math.max(minutes, 1))}/min`, String(last.cs)],
      ["Or", whole(last.gold)],
      ["Dégâts", whole(last.damage)],
      ["Vision", viewing?.source === "opgg" ? "—" : String(last.vision)],
    ].map(cell),
  );
  // Pendant la récupération de la partie qui vient de finir, la précédente reste affichée. Avec le bilan sur la
  // même ligne, la date exacte passe dans l'infobulle.
  const date = new Date(last.date).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" });
  $("last-when").textContent = recording ? "Mise à jour…" : reviewed ? ago(ended(last)) : `${ago(ended(last))} · ${date}`;
  $("last-when").title = reviewed ? date : "";
}

// Le bilan du dernier match en une ligne : son point fort et ce qui est à travailler (les deux premiers d'un
// côté s'il n'y a rien de l'autre) ; tout le bilan dans l'infobulle, le détail d'un clic sur la carte.
// Renvoie true s'il y a un bilan.
function renderLastReview(game) {
  const strengths = game?.strengths ?? [];
  const weaknesses = game?.weaknesses ?? [];
  const shown = strengths.length && weaknesses.length ? 1 : 2;
  const words = (keys, good) => keys.map((key) => reviewShort(key, good));
  const part = (label, keys, good) =>
    keys.length > 0 && el("span", `lr-part ${good ? "good" : "bad"}`, [
      el("span", "lr-label", label),
      words(keys.slice(0, shown), good).join(" · "),
    ]);
  $("last-review").replaceChildren(
    ...[part("FORT", strengths, true), part("À TRAVAILLER", weaknesses, false)].filter(Boolean),
  );
  $("last-review").title = [
    strengths.length > 0 && `Points forts : ${words(strengths, true).join(", ")}.`,
    weaknesses.length > 0 && `À travailler : ${words(weaknesses, false).join(", ")}.`,
  ].filter(Boolean).join("\n");
  return strengths.length + weaknesses.length > 0;
}

// Un chiffre d'une ligne de l'historique, avec sa légende en dessous.
const hnum = (v, k) => el("div", "hnum", [el("span", "v", v), el("span", "k", k)]);

// Une partie de l'historique : champion, résultat et file, KDA, CS, durée et quand.
function historyRow(game) {
  const minutes = game.duration / 60;
  const lane = SHORT_POSITIONS[game.position];
  const row = el("div", `hrow${game.win ? "" : " lost"}`, [
    champIcon(game.championId, game.champion),
    el("div", "hmain", [
      el("span", "hname", [upper(game.champion), game.opponent && el("small", "", ` VS ${upper(game.opponent)}`)]),
      el("span", "hmeta", [el("b", "", game.win ? "VICTOIRE" : "DÉFAITE"), ` · ${queueName(game)}${lane ? ` · ${lane}` : ""}`]),
    ]),
    el("div", "hlp", [lpBadge(game.lpChange)]),
    hnum(`${game.kills}/${game.deaths}/${game.assists}`, `${kda(game.kills, game.deaths, game.assists)} KDA`),
    hnum(String(game.cs), `${decimal(game.cs / Math.max(minutes, 1))}/min`),
    hnum(clock(game.duration), ago(ended(game))),
  ]);
  clickable(row, game);
  return row;
}

// Partie en cours du joueur affiché (search.js, liveGameOf) : une ligne comme celles de l'historique, en orange
// comme « EN PARTIE » en haut à droite. Refaite seulement quand elle change (une fois par minute au plus souvent).
function renderLive(live) {
  const row = $("live-game");
  row.hidden = !live;
  const key = live ? JSON.stringify(live) : "";
  if (row.dataset.key === key) return;
  row.dataset.key = key;
  if (!live) return row.replaceChildren();
  row.title = live.source;
  // Son vis-à-vis (joueur de ta partie) : son nom après le sien, comme dans l'historique, et son icône à droite.
  const opp = live.opponent;
  const versus = el("div", "hlp", [opp && skinIcon(opp.skinId, opp.championId, opp.champion)]);
  if (opp) versus.title = `Son vis-à-vis : ${opp.me ? `toi (${opp.champion})` : opp.champion}`;
  row.replaceChildren(
    skinIcon(live.skinId, live.championId, live.champion),
    el("div", "hmain", [
      el("span", "hname", [
        live.champion ? upper(live.champion) : "PARTIE EN COURS",
        opp && el("small", "", ` VS ${upper(opp.champion)}${opp.me ? " · TOI" : ""}`),
      ]),
      el("span", "hmeta", [el("b", "", "EN PARTIE"), live.meta.filter(Boolean).map((part) => ` · ${part}`).join("")]),
    ]),
    versus,
    live.score ? hnum(live.score, `niveau ${live.level}`) : el("div"),
    el("div"),
    hnum(live.time, live.when),
  );
}

// ---------- Courbe de la colonne de droite : tes LP, ou la forme en classée d'un joueur cherché ----------

// Repères de division sur la courbe : initiale du rang et division (« É II ») ; le survol donne le nom entier.
const TIER_KEYS = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND"];
const SVG_NS = "http://www.w3.org/2000/svg";
// Dessin en pixels de la carte (sa largeur mesurée, redessiné si elle change) : marge à gauche pour les repères.
const LP_VIEW = { height: 110, left: 34, right: 8, top: 8, bottom: 8 };
let lpDrawn = "";
// La courbe affichée, redessinée si la largeur de la carte change.
let lpRedraw = null;
new ResizeObserver(() => {
  if (lpRedraw && !$("lp").hidden) lpRedraw();
}).observe($("lp-chart"));

function svgEl(tag, attrs) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  return node;
}

// Repère d'une limite de division (une place de l'échelle classée, 100 par division, Maître dès 2 800).
function lpTick(value) {
  if (value >= 2800) return value === 2800 ? "M" : `M ${value - 2800}`;
  const tier = TIERS[TIER_KEYS[Math.floor(value / 400)]] ?? "";
  return `${tier.charAt(0)} ${["IV", "III", "II", "I"][Math.floor((value % 400) / 100)]}`;
}

// « Émeraude II · 67 LP » ; à partir de Maître, sans division.
const lpRank = (p) =>
  `${TIERS[p.tier] ?? p.tier}${p.division && p.division !== "NA" && !APEX.includes(p.tier) ? ` ${p.division}` : ""} · ${p.lp} LP`;
// Écart de victoires : « +3 », « −2 », « 0 ».
const netText = (n) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : "0");

// Titre, précision et message sans courbe de la carte : tes LP (« lp ») ou la forme d'un joueur cherché (« form »).
const CURVE_TEXTS = {
  lp: ["TES LP", "solo/duo · parties suivies par l'app", "Ta courbe de LP arrive avec tes parties classées solo/duo jouées avec l'app ouverte."],
  // Celle d'un joueur cherché : son rang d'aujourd'hui en précision (renderRankedForm).
  form: ["SA FORME", "", "Aucune classée solo/duo dans ses 20 dernières parties."],
};
function curveCard(mode, show) {
  $("lp").hidden = !show;
  if (!show || $("lp").dataset.mode === mode) return;
  $("lp").dataset.mode = mode;
  const [title, aside, empty] = CURVE_TEXTS[mode];
  $("lp-title").textContent = title;
  $("lp-aside").textContent = aside;
  $("lp-empty").textContent = empty;
}

// Tes LP en solo/duo, partie après partie, retrouvés par l'app (lol/profile.rs, lp_curve) : la courbe des
// dernières classées qu'elle a suivies, avec le total gagné ou perdu. Au survol, la partie et ton rang après elle.
function renderLp(profile, show) {
  curveCard("lp", show);
  if (!show) return;
  lpRedraw = () => renderLp(profile, true);
  const points = profile?.lpCurve ?? [];
  const games = points.filter((p) => p.gameId);
  $("lp-empty").hidden = games.length > 0;
  $("lp-body").hidden = games.length === 0;
  const width = $("lp-chart").clientWidth;
  // Rien de neuf (ni la courbe ni la largeur) : elle reste telle quelle, survol en cours compris.
  const key = `lp|${width}|${JSON.stringify(points)}`;
  if (key === lpDrawn || !width) return;
  lpDrawn = key;
  if (!games.length) return $("lp-chart").replaceChildren();
  const net = games.reduce((sum, p) => sum + p.change, 0);
  $("lp-net").replaceChildren(net > 0 ? `+${net}` : net < 0 ? `−${-net}` : "±0", el("small", "", " LP"));
  $("lp-sub").textContent = games.length > 1 ? `sur tes ${games.length} dernières classées` : "sur ta dernière classée";
  const values = points.map((p) => p.value);
  // Une limite de division tous les 100 ; repères un sur deux si la courbe en traverse beaucoup.
  const low = Math.floor((Math.min(...values) - 15) / 100) * 100;
  const high = Math.ceil((Math.max(...values) + 15) / 100) * 100;
  const scale = { low, high, step: 100, every: (high - low) / 100 + 1 > 5 ? 2 : 1, label: lpTick };
  const tip = (p) =>
    p.gameId
      ? [
          el("strong", "", `${p.change > 0 ? "+" : p.change < 0 ? "−" : "±"}${Math.abs(p.change)} LP`),
          el("span", "", `${p.win ? "Victoire" : "Défaite"} · ${p.champion}`),
          el("span", "", lpRank(p)),
          el("span", "muted", ago(p.date)),
        ]
      : [el("strong", "", "Départ"), el("span", "", lpRank(p))];
  const aria = `Tes LP en solo/duo sur tes ${games.length} dernières classées : ${net > 0 ? "+" : ""}${net} LP`;
  drawCurve(width, points.map((p) => ({ value: p.value, kind: p.gameId ? (p.win ? "win" : "loss") : "start", tip: () => tip(p) })), scale, aria);
}

// Joueur cherché : ses classées solo/duo parmi ses 20 dernières parties (search.rs, ranked), une victoire fait monter
// la courbe, une défaite la fait descendre ; son rang d'aujourd'hui en haut à droite et dans la bulle du dernier
// point. Pas ses LP : le client et OP.GG ne les donnent pas partie par partie.
function renderRankedForm(found, show) {
  curveCard("form", show);
  if (!show) return;
  lpRedraw = () => renderRankedForm(found, true);
  const games = found.ranked ?? [];
  $("lp-empty").hidden = games.length > 0;
  $("lp-body").hidden = games.length === 0;
  const solo = found.profile.solo?.tier ? found.profile.solo : null;
  const aside = solo ? lpRank(solo) : "non classé en solo/duo";
  if ($("lp-aside").textContent !== aside) $("lp-aside").textContent = aside;
  const width = $("lp-chart").clientWidth;
  const key = `form|${width}|${found.riotId}|${JSON.stringify(games.map((g) => g.gameId))}`;
  if (key === lpDrawn || !width) return;
  lpDrawn = key;
  if (!games.length) return $("lp-chart").replaceChildren();
  const wins = games.filter((g) => g.win).length;
  $("lp-net").replaceChildren(...record(wins, games.length - wins));
  $("lp-sub").textContent = games.length > 1 ? `sur ses ${games.length} dernières en solo/duo` : "sur sa dernière en solo/duo";
  // Victoires moins défaites après chaque partie, en partant de 0 avant la plus ancienne.
  let net = 0;
  const points = [{ value: 0, kind: "start", tip: () => [el("strong", "", "Départ"), el("span", "muted", ago(games[0].date))] }];
  games.forEach((g, i) => {
    net += g.win ? 1 : -1;
    const after = net;
    const last = i === games.length - 1;
    points.push({
      value: after,
      kind: g.win ? "win" : "loss",
      tip: () => [
        el("strong", "", `Bilan ${netText(after)}`),
        el("span", "", `${g.win ? "Victoire" : "Défaite"} · ${g.champion}`),
        last && solo && el("span", "", `Aujourd'hui : ${lpRank(solo)}`),
        el("span", "muted", ago(ended(g))),
      ].filter(Boolean),
    });
  });
  // Repères tous les 1, 2, 5 ou 10 d'écart (6 lignes au plus), 0 toujours parmi eux.
  const values = points.map((p) => p.value);
  const [lowest, highest] = [Math.min(...values) - 0.5, Math.max(...values) + 0.5];
  const step = [1, 2, 5, 10].find((s) => Math.ceil(highest / s) - Math.floor(lowest / s) <= 5) ?? 20;
  const scale = { low: Math.floor(lowest / step) * step, high: Math.ceil(highest / step) * step, step, every: 1, label: netText, zero: 0 };
  drawCurve(width, points, scale, `Sa forme en solo/duo : ${wins} victoires et ${games.length - wins} défaites sur ses ${games.length} dernières classées`);
}

// Dessine une courbe dans la carte : `points` ({ value, kind : « win », « loss » ou « start », tip : les lignes de sa
// bulle }) ; `scale` : { low, high, step (écart entre deux lignes de la grille), every (un repère toutes les
// `every` lignes), label (texte d'un repère), zero (ligne marquée, facultative) }. Au survol, la ligne verticale va
// au point le plus proche et sa bulle s'affiche au-dessus.
function drawCurve(width, points, scale, aria) {
  const { height, left, right, top, bottom } = LP_VIEW;
  const { low, high, step, every, label } = scale;
  const x = (i) => left + (i * (width - left - right)) / (points.length - 1);
  const y = (v) => top + ((high - v) * (height - top - bottom)) / (high - low);
  const svg = svgEl("svg", { viewBox: `0 0 ${width} ${height}`, height, role: "img" });
  svg.setAttribute("aria-label", aria);
  for (let v = low, i = 0; v <= high; v += step, i++) {
    svg.append(svgEl("line", { class: `lp-grid${v === scale.zero ? " zero" : ""}`, x1: left, x2: width - right, y1: y(v), y2: y(v) }));
    if (i % every === 0) {
      const tick = svgEl("text", { class: "lp-tick", x: left - 6, y: y(v) + 3.5, "text-anchor": "end" });
      tick.textContent = label(v);
      svg.append(tick);
    }
  }
  const path = points.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(p.value).toFixed(1)}`).join(" ");
  const floor = (height - bottom).toFixed(1);
  svg.append(svgEl("path", { class: "lp-area", d: `${path} L${x(points.length - 1).toFixed(1)},${floor} L${x(0).toFixed(1)},${floor} Z` }));
  svg.append(svgEl("path", { class: "lp-line", d: path }));
  const cross = svgEl("line", { class: "lp-cross", y1: top, y2: height - bottom, visibility: "hidden" });
  svg.append(cross);
  points.forEach((p, i) => {
    svg.append(svgEl("circle", { class: `lp-dot ${p.kind}`, cx: x(i), cy: y(p.value), r: p.kind === "start" ? 3 : 4 }));
  });
  const hit = svgEl("rect", { class: "lp-hit", x: left, y: 0, width: width - left - right, height });
  svg.append(hit);
  const tip = el("div", "lp-tip");
  tip.hidden = true;
  const hover = (event) => {
    const matrix = svg.getScreenCTM();
    if (!matrix) return;
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    const stepX = (width - left - right) / (points.length - 1);
    const i = Math.max(0, Math.min(points.length - 1, Math.round((at.x - left) / stepX)));
    cross.setAttribute("x1", x(i));
    cross.setAttribute("x2", x(i));
    cross.setAttribute("visibility", "visible");
    tip.replaceChildren(...points[i].tip());
    tip.hidden = false;
    // Bulle au-dessus du point, sans sortir de la carte.
    const share = x(i) / width;
    tip.style.left = `${share * 100}%`;
    tip.style.transform = `translateX(${share > 0.6 ? "-100%" : share < 0.3 ? "0" : "-50%"})`;
  };
  hit.addEventListener("pointermove", hover);
  hit.addEventListener("pointerleave", () => {
    cross.setAttribute("visibility", "hidden");
    tip.hidden = true;
  });
  $("lp-chart").replaceChildren(svg, tip);
}

// Stats par champion : les tiennes (`mine`, parties suivies par l'app) ou celles d'un joueur cherché (search.rs,
// champions : ses 20 dernières parties). Refaites seulement si elles changent.
function renderStats(champions, show, mine) {
  $("stats").hidden = !show;
  if (!show) return;
  const key = `${mine}|${JSON.stringify(champions)}`;
  if ($("stats").dataset.key === key) return;
  $("stats").dataset.key = key;
  $("stats-title").textContent = mine ? "TES STATS" : "SES STATS";
  $("stats-aside").textContent = mine ? "parties suivies par l'app" : "ses 20 dernières parties";
  $("stats-empty").textContent = mine
    ? "Tes stats par champion arrivent avec ta première partie jouée avec l'app ouverte."
    : "Aucune partie sur la Faille ou en ARAM dans ses 20 dernières parties.";
  $("stats-empty").hidden = champions.length > 0;
  $("stats-champions").replaceChildren(
    ...champions.map((t) => {
      const rate = (t.wins / t.games) * 100;
      const csPerMinute = !t.aram && t.duration ? decimal(t.cs / (t.duration / 60)) : "—";
      return el("div", "srow", [
        champIcon(t.championId, t.champion),
        el("div", "smid", [
          el("span", "sname", upper(t.aram ? `${t.champion} (ARAM)` : t.champion)),
          bar(rate),
          el("span", "meta", [`${plural(t.games, "partie")} · `, el("b", "", `${number(rate, 0)} %`)]),
        ]),
        numCell("KDA", kda(t.kills, t.deaths, t.assists)),
        numCell("CS/MIN", csPerMinute),
      ]);
    }),
  );
}

// ---------- LP et score carry ----------

// LP gagnés (flèche vers le haut, vert-bleu) ou perdus (vers le bas, rouge-rose) en classée ;
// rien si l'app ne les connaît pas.
function lpBadge(change, size = "") {
  if (change == null) return null;
  const kind = change > 0 ? "up" : change < 0 ? "down" : "even";
  const badge = el("span", `lp-change ${kind} ${size}`.trim(), [String(Math.abs(change)), el("small", "", "LP")]);
  badge.title = change > 0 ? `${change} LP gagnés` : change < 0 ? `${-change} LP perdus` : "LP inchangés";
  return badge;
}

// Médaille du podium du score carry : disque métallique gravé de la place dans une couronne de lauriers,
// et une étoile au-dessus pour le MVP. Or, argent et bronze du podium de la sélection.
// [reflet, couleur, ombre, chiffre]
const MEDAL_COLORS = {
  1: ["#fff6cc", "#f5c451", "#9c7410", "#4a3300"],
  2: ["#ffffff", "#c8d0da", "#6f7a87", "#262b33"],
  3: ["#ffe2c4", "#d68c56", "#7a4219", "#3b1f08"],
};

// Couronne de lauriers (dessin fixe, calculé une fois) : des paires de feuilles le long d'un arc à gauche,
// écartées de la branche, puis la même branche en miroir à droite.
const LAUREL = (() => {
  const leaf = "M0 0C1.6-1.5 1.9-4.2 0-6.6C-1.9-4.2-1.6-1.5 0 0Z";
  const leaves = [];
  for (const deg of [112, 135, 158, 181, 204, 226]) {
    const a = (deg * Math.PI) / 180;
    // Sens de la branche (vers son bout) : la tangente à l'arc.
    const along = (Math.atan2(-Math.sin(a), -Math.cos(a)) * 180) / Math.PI;
    for (const side of [1, -1]) {
      const r = 14 + side * 1.3;
      const x = (20 + r * Math.cos(a)).toFixed(2);
      const y = (21 + r * Math.sin(a)).toFixed(2);
      leaves.push(`<path d="${leaf}" transform="translate(${x} ${y}) rotate(${(along - side * 32).toFixed(1)})"/>`);
    }
  }
  const branch = leaves.join("");
  return `${branch}<g transform="translate(40 0) scale(-1 1)">${branch}</g>`;
})();

// Étoile du MVP, au-dessus du disque.
const STAR = Array.from({ length: 10 }, (_, k) => {
  const r = k % 2 ? 1.7 : 4;
  const a = ((-90 + k * 36) * Math.PI) / 180;
  return `${(20 + r * Math.cos(a)).toFixed(2)},${(4.6 + r * Math.sin(a)).toFixed(2)}`;
}).join(" ");

let medals = 0; // numéros des dégradés des médailles (voir medal)
function medal(place) {
  const [light, main, dark, ink] = MEDAL_COLORS[place];
  // Un dégradé par médaille : WebView2 ne dessine pas celui d'une autre médaille cachée (salon caché par la page
  // de fin de partie…), et le chiffre restait alors sans fond, invisible.
  const id = `carry-medal-${++medals}`;
  const node = el("span", `medal m${place}`);
  // Dessin fixe (aucune donnée extérieure).
  node.innerHTML = `<svg viewBox="0 0 40 40" aria-hidden="true">
    <defs><linearGradient id="${id}" x1="0" y1="0" x2=".35" y2="1">
      <stop offset="0" stop-color="${light}"/><stop offset=".5" stop-color="${main}"/><stop offset="1" stop-color="${dark}"/>
    </linearGradient></defs>
    <g fill="url(#${id})" stroke="${dark}" stroke-width=".5">${LAUREL}</g>
    ${place === 1 ? `<polygon points="${STAR}" fill="url(#${id})" stroke="${dark}" stroke-width=".6"/>` : ""}
    <circle cx="20" cy="21" r="11.4" fill="url(#${id})" stroke="${dark}" stroke-width="1.2"/>
    <circle cx="20" cy="21" r="9.4" fill="none" stroke="${light}" stroke-opacity=".8" stroke-width=".8"/>
    <text x="20" y="26.9" text-anchor="middle" fill="${ink}">${place}</text>
  </svg>`;
  node.title = place === 1 ? "Meilleur score carry de la partie" : `${place}e meilleur score carry de la partie`;
  return node;
}

// Score carry d'un joueur (0 à 100) et sa place dans la partie : médaille pour le podium, sinon la place
// dans un rond. Comme dpm.lol : « MVP » sous le score du meilleur de l'équipe gagnante, « ACE » sous
// celui du meilleur de l'équipe perdante.
function carryCell(p, title) {
  const badge = p.place <= 3 ? medal(p.place) : el("span", "medal rank", [el("b", "", String(p.place))]);
  if (p.place > 3) badge.title = `${p.place}e score carry de la partie`;
  const tag = title && el("span", `k ${title.toLowerCase()}`, title);
  if (tag) tag.title = title === "MVP" ? "Meilleur score de l'équipe gagnante" : "Meilleur score de l'équipe perdante";
  return el("div", "mcarry", [badge, el("div", "mpair", [el("span", "v", String(Math.round(p.score))), tag])]);
}
