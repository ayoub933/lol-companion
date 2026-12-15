// Détail d'une partie (un clic sur une partie de l'historique) et son bilan.

"use strict";

// ---------- Détail d'une partie (salon) ----------

// Partie ouverte en détail ; null = panneau fermé. Une réponse arrivée après un autre clic est ignorée.
let openGame = null;

// « 16,0k » ; sous 1 000, le nombre.
const kilo = (n) => (n >= 1000 ? `${decimal(n / 1000)}k` : String(n));

// Petite icône du client (sort, rune, objet). Introuvable, même 2 secondes plus tard (ex. objet retiré du jeu
// depuis la partie) : une case vide à sa place.
function smallIcon(url, className) {
  const img = el("img", className);
  img.alt = "";
  img.onerror = () => {
    if (img.dataset.retried) return img.replaceWith(el("span", `${className} empty`));
    img.dataset.retried = "1";
    setTimeout(() => (img.src = `${url}?retry`), 2000);
  };
  img.src = url;
  return img;
}

// Clic sur une partie de l'historique : le détail se déroule par-dessus le salon ;
// un nouveau clic sur la même partie le referme.
function openMatch(game) {
  if (openGame?.gameId === game.gameId) return closeMatch();
  const panel = $("match");
  panel.hidden = false;
  panel.classList.remove("unroll");
  void panel.offsetWidth; // relance l'animation
  panel.classList.add("unroll");
  openGame = game;
  $("match-result").textContent = game.win ? "VICTOIRE" : "DÉFAITE";
  $("match-result").className = `result${game.win ? "" : " lost"}`;
  $("match-lp").replaceChildren(...[lpBadge(game.lpChange, "big")].filter(Boolean));
  $("match-title").replaceChildren(
    ...[
      el("span", "ally", upper(game.champion)),
      game.opponent && el("small", "", "VS"),
      game.opponent && el("span", "enemy", upper(game.opponent)),
    ].filter(Boolean),
  );
  const date = new Date(game.date).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" });
  $("match-meta").textContent = [queueName(game), clock(game.duration), ago(ended(game)), date].join(" · ");
  $("match-teams").replaceChildren();
  renderReview(null);
  const opgg = viewing?.source === "opgg";
  matchStatus(opgg ? "Lecture de la partie sur OP.GG…" : "Lecture de la partie dans le client…");
  markOpenGame();
  const request = opgg
    ? invoke("searched_match_details", { gameId: game.gameId })
    : invoke("match_details", { gameId: game.gameId, championId: game.championId });
  request
    .then((details) => openGame === game && renderMatch(details, game))
    .catch((error) => openGame === game && matchStatus(String(error)));
}

function closeMatch() {
  openGame = null;
  $("match").hidden = true;
  markOpenGame();
}

function matchStatus(text) {
  $("match-status").hidden = !text;
  $("match-status").textContent = text;
}

// La partie ouverte reste marquée dans l'historique (qui est refait à chaque mise à jour).
function markOpenGame() {
  for (const node of document.querySelectorAll("[data-game]")) {
    node.classList.toggle("open", openGame != null && node.dataset.game === String(openGame.gameId));
  }
}

// Rend une partie de l'historique cliquable (souris ou clavier).
function clickable(node, game) {
  node.dataset.game = game.gameId;
  node.tabIndex = 0;
  node.setAttribute("role", "button");
  node.onclick = () => openMatch(game);
  node.onkeydown = (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      openMatch(game);
    }
  };
}

// Les deux équipes côte à côte ; les barres de dégâts se comparent sur toute la partie.
function renderMatch(details, game) {
  // Partie qui vient de finir, pas encore dans l'historique du client : les stats de son écran de fin.
  matchStatus(details.early ? "Stats de l'écran de fin du client : score carry et bilan dès que l'historique a la partie." : "");
  const players = details.teams.flatMap((team) => team.players);
  const most = Math.max(1, ...players.map((p) => p.damage));
  renderReview(details.review, game, details.early);
  $("match-teams").replaceChildren(
    ...details.teams.map((team, i) => matchTeam(team, i === 0, most, game.duration, details.early)),
  );
}

// `early` : sans score carry (voir renderMatch).
function matchTeam(team, ours, most, duration, early) {
  const sum = (key) => team.players.reduce((total, p) => total + p[key], 0);
  const best = early ? 0 : Math.min(...team.players.map((p) => p.place));
  const score = viewing?.source === "opgg" ? "OP.GG" : "CARRY";
  const labels = ["JOUEUR", score, "KDA", "DÉGÂTS", "OR", "CS", "BALISES", "OBJETS"].map((text) => el("span", "", text));
  return el("div", `mteam ${ours ? "us" : "them"}`, [
    el("div", "mteam-head", [
      el("span", "side", ours ? (viewing ? "SON ÉQUIPE" : "TON ÉQUIPE") : "EN FACE"),
      el("span", `res ${team.win ? "win" : "loss"}`, team.win ? "VICTOIRE" : "DÉFAITE"),
      el("span", "tot", `${sum("kills")} / ${sum("deaths")} / ${sum("assists")} · ${kilo(sum("gold"))} d'or`),
    ]),
    el("div", "mrow labels", labels),
    ...team.players.map((p) => matchRow(p, most, duration, p.place === best ? (team.win ? "MVP" : "ACE") : null, early)),
  ]);
}

// Un joueur : champion et niveau, sorts, runes, nom et rang, KDA, dégâts, or, CS, balises, objets.
function matchRow(p, most, duration, title, early) {
  const champion = el("div", "mchamp", [champIcon(p.championId, ""), el("span", "lvl", p.level)]);
  const spells = el("div", "mstack", p.spells.map((id) => smallIcon(iconUrl(`spell-${id}`), "micon")));
  const runes = el("div", "mstack", [
    smallIcon(iconUrl(`perk-${p.keystone}`), "micon"),
    smallIcon(iconUrl(`perk-${p.subStyle}`), "micon sub"),
  ]);
  const rank = el("span", "mrank");
  if (p.rank) setRank(rank, p.rank, "small");
  const you = p.me && !viewing;
  const who = el("div", "mwho", [el("span", "mname", you ? [p.name || "?", el("small", "", " · TOI")] : p.name || "?"), rank]);
  who.title = p.tag ? `${p.name}#${p.tag}` : p.name;
  // Ses parties sont dans la région de ton client, ou dans celle du joueur cherché.
  if (!p.me) profileLink(who, p.tag ? `${p.name}#${p.tag}` : p.name, p.puuid, viewing?.region ?? "");
  const fill = el("span");
  fill.style.width = `${(p.damage / most) * 100}%`;
  const minutes = Math.max(duration / 60, 1);
  return el("div", `mrow${p.me ? " me" : ""}${!early && p.place <= 3 ? ` p${p.place}` : ""}`, [
    el("div", "mcell-group", [champion, spells, runes, who]),
    early ? el("div", "mcarry", [el("span", "muted", "—")]) : carryCell(p, title),
    el("div", "mpair", [el("span", "v", `${p.kills}/${p.deaths}/${p.assists}`), el("span", "k", `${kda(p.kills, p.deaths, p.assists)} KDA`)]),
    el("div", "mpair", [el("span", "v", whole(p.damage)), el("span", "mbar", [fill])]),
    el("span", "mnum", kilo(p.gold)),
    el("div", "mpair", [el("span", "v", String(p.cs)), el("span", "k", `${decimal(p.cs / minutes)}/min`)]),
    el("span", "mnum", String(p.wards)),
    el("div", "mitems", p.items.map((id) => (id ? smallIcon(iconUrl(`item-${id}`), "mitem") : el("span", "mitem empty")))),
  ]);
}

// ---------- Bilan d'une partie ----------

// Les joueurs d'un poste, pour « moyenne des mids ».
const REVIEW_GROUPS = {
  top: "tops",
  jungle: "junglers",
  mid: "mids",
  adc: "ADC",
  support: "supports",
  aram: "joueurs d'ARAM",
};
// Sur la Faille (vision, balises et CS n'ont pas de sens en ARAM).
const onRift = (review) => Boolean(review.position) && review.position !== "aram";

// Une phrase par point du bilan (voir review_of dans history.rs) : le constat, puis la moyenne des joueurs de ce
// poste dans tes parties. « ton » devient « son » pour le joueur cherché.
function reviewText({ key, value, other, note }, good, review) {
  const your = viewing ? "son" : "ton";
  const average = (text) => `moyenne des ${REVIEW_GROUPS[review.position] ?? "joueurs"} : ${text}`;
  const percent = (n) => `${Math.round(n)} %`;
  switch (key) {
    case "cs":
      return [`Farm : ${decimal(value)} CS/min`, average(decimal(other))];
    case "vision":
      return [`Vision : ${decimal(value)}/min`, average(decimal(other))];
    case "lane":
      return [`${good ? "Devant" : "Derrière"} ${your} adversaire direct`, `${signed(value)} d'or · ${signed(other)} CS`];
    case "kp":
      return [`Participation aux kills : ${percent(value)}`, average(percent(other))];
    case "deaths": {
      const most = note === (good ? "fewest" : "most");
      const text = most ? `Le ${good ? "moins" : "plus"} de morts de la partie` : good ? "Peu de morts" : "Beaucoup de morts";
      return [text, `${plural(value, "mort")} · ${average(decimal(other))}`];
    }
    case "damage":
      return [
        note === "team_most" && good ? `Le plus de dégâts de ${your} équipe` : `Part des dégâts : ${percent(value)}`,
        note === "team_most" && good ? `${percent(value)} · ${average(percent(other))}` : average(percent(other)),
      ];
    case "control_wards":
      return [`${good ? "Balises" : "Peu de balises"} de contrôle : ${value}`, average(decimal(other))];
    case "first_blood":
      return ["Premier sang", ""];
    case "turrets":
      return [value > 1 ? `${value} tours détruites` : `${value} tour détruite`, average(decimal(other))];
    default:
      return [key, ""];
  }
}

// Le même point en deux ou trois mots, pour la carte du dernier match.
const REVIEW_SHORT = {
  cs: "Farm",
  vision: "Vision",
  kp: "Participation",
  damage: "Dégâts",
  control_wards: "Balises de contrôle",
  first_blood: "Premier sang",
  turrets: "Tours",
};
const reviewShort = (key, good) =>
  key === "lane" ? (good ? "Devant ton adversaire" : "Derrière ton adversaire")
  : key === "deaths" ? (good ? "Peu de morts" : "Trop de morts")
  : REVIEW_SHORT[key] ?? key;

// Bilan d'une partie du client, pour toi ou le joueur cherché : points forts et à travailler, ses stats face aux
// joueurs du même poste dans tes parties et à son adversaire direct, puis les deux équipes. Rien pour une partie
// d'OP.GG.
function renderReview(review, game, early) {
  $("match-review").hidden = !review;
  if (!review) return $("match-review").replaceChildren();
  $("match-review").replaceChildren(reviewPoints(review), reviewStats(review, game), reviewTeams(review, early));
}

function reviewPoints(review) {
  const list = (points, good) =>
    el("ul", "rv-points", points.map((point) => {
      const [text, sub] = reviewText(point, good, review);
      return el("li", good ? "good" : "bad", [el("span", "rv-text", text), sub && el("span", "rv-sub", sub)]);
    }));
  const empty = !review.good.length && !review.bad.length;
  // Sans repères : pas assez de joueurs de ce poste dans tes parties (ou un mode qui n'en a pas).
  const missing = review.reference
    ? "Une partie dans la moyenne : rien ne sort du lot."
    : "Pas encore de repères pour ce poste : il faut au moins 10 joueurs de ce poste dans tes parties (lues au salon).";
  return el("div", "rv-box rv-summary", [
    el("div", "rv-head", "BILAN"),
    empty && el("p", "rv-even", missing),
    review.good.length > 0 && el("div", "rv-label good", "POINTS FORTS"),
    review.good.length > 0 && list(review.good, true),
    review.bad.length > 0 && el("div", "rv-label bad", "À TRAVAILLER"),
    review.bad.length > 0 && list(review.bad, false),
  ]);
}

// Tes stats de la partie, la moyenne des joueurs du même poste dans tes parties et les stats de ton adversaire
// direct. Ta colonne est en couleur à un écart-type ou plus de la moyenne, comme les points du bilan.
function reviewStats(review, game) {
  const mine = review.mine;
  const them = review.opponent;
  const reference = review.reference;
  const percent = (value) => `${Math.round(value)} %`;
  const rift = onRift(review);
  const rows = [
    ["CS/min", "csPerMin", decimal],
    ["Or/min", "goldPerMin", whole],
    ["Dégâts/min", "damagePerMin", whole],
    rift && ["Vision/min", "visionPerMin", decimal],
    ["Morts", "deaths", String, decimal],
    ["Participation", "killPart", percent],
    ["Part des dégâts", "damageShare", percent],
    rift && ["Balises de contrôle", "controlWards", String, decimal],
  ].filter(Boolean);
  const compare = (key, value) => {
    const sd = reference?.sd[key];
    if (!sd) return "";
    const gap = (value - reference.mean[key]) / sd;
    if (Math.abs(gap) < 1) return "";
    return (key === "deaths" ? gap < 0 : gap > 0) ? " better" : " worse";
  };
  const head = el("div", "rv-row rv-cols", [
    el("span", "", ""),
    el("span", "", viewing ? [champIcon(game.championId, "")] : "TOI"),
    reference && el("span", "", "MOYENNE"),
    them && el("span", "", [champIcon(review.opponentId, "")]),
  ]);
  const table = el("div", `rv-table cols-${2 + Boolean(reference) + Boolean(them)}`, [
    head,
    ...rows.map(([label, key, format, averageFormat]) =>
      el("div", "rv-row", [
        el("span", "rv-key", label),
        el("span", `rv-me${compare(key, mine[key])}`, format(mine[key])),
        reference && el("span", "rv-avg", (averageFormat ?? format)(reference.mean[key])),
        them && el("span", "rv-them", format(them[key])),
      ])),
  ]);
  if (reference) {
    const who = REVIEW_GROUPS[review.position] ?? "joueurs";
    table.title = `Moyenne : les ${reference.players} derniers ${who} de tes parties (sans celle-ci). En couleur, un écart-type ou plus au-dessus (vert-bleu) ou en dessous (orange) de leur moyenne.`;
  }
  return el("div", "rv-box", [el("div", "rv-head", viewing ? "SES STATS" : "TES STATS"), table]);
}

// « +4,6k », « −19,6k ».
const signedKilo = (n) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${kilo(Math.abs(n))}`;

// Chiffres des équipes, sous l'or : libellé, clé dans TeamTotals, nom au survol.
const TEAM_FIGURES = [
  ["KILLS", "kills", "Kills"],
  ["DÉGÂTS", "damage", "Dégâts aux champions"],
  ["VISION", "vision", "Score de vision"],
  ["TOURS", "towers", "Tours détruites"],
  ["DRAGONS", "dragons", "Dragons"],
  ["NASHOR", "barons", "Barons Nashor"],
  ["HÉRAUTS", "heralds", "Hérauts de la Faille"],
  ["LARVES", "grubs", "Larves du Néant"],
];

// Les deux équipes (la sienne en bleu, celle d'en face en orange) : l'écart d'or en fin de partie, une barre par
// minute avec la chronologie du client (pas à l'écran de fin, ni pour une partie dont le client ne la donne pas),
// puis kills, dégâts, vision et objectifs. `early` : stats de l'écran de fin, sans objectifs.
function reviewTeams(review, early) {
  const [us, them] = review.teams;
  const gold = review.goldByMinute;
  return el("div", "rv-box rv-teams", [
    el("div", "rv-head", [
      el("span", "", "LES ÉQUIPES"),
      el("span", "rv-sides", [el("span", "us", viewing ? "SON ÉQUIPE" : "TON ÉQUIPE"), el("span", "them", "EN FACE")]),
    ]),
    goldGap(us, them, gold),
    gold && goldBars(gold),
    early && el("p", "rv-even", "L'or minute par minute et les objectifs arrivent quand l'app a enregistré la partie."),
    teamFigures(review),
  ]);
}

// Écart d'or en fin de partie, en grand (celui de la dernière barre quand il y en a) : en bleu si son équipe mène,
// en orange sinon ; l'or de chacune au survol.
function goldGap(us, them, gold) {
  const [end, gap] = gold?.at(-1) ?? [0, us.gold - them.gold];
  const row = el("div", "rv-gold", [
    el("span", "rv-key", "ÉCART D'OR"),
    el("span", `rv-gap ${gap > 0 ? "us" : gap < 0 ? "them" : ""}`, signedKilo(gap)),
    el("span", "rv-when", end ? `à ${clock(end)}` : "en fin de partie"),
  ]);
  row.title = `Or gagné : ${kilo(us.gold)} contre ${kilo(them.gold)}`;
  return row;
}

// Une barre par minute (la dernière jusqu'à la fin de la partie), large de sa durée : vers le haut en bleu quand son
// équipe mène, vers le bas en orange sinon, d'autant plus grande que l'écart est grand (même échelle des deux côtés).
// Au survol : la minute et l'écart.
function goldBars(gold) {
  const end = gold.at(-1)[0];
  const top = Math.max(0, ...gold.map(([, gap]) => gap));
  const bottom = Math.max(0, ...gold.map(([, gap]) => -gap));
  const span = top + bottom || 1;
  // Échelle légère : le zéro, puis un trait pâle tous les 1k, 2k, 5k, 10k… (3 au plus), avec sa valeur à gauche.
  const unit = [1000, 2000, 5000, 10000, 20000].find((u) => Math.floor(top / u) + Math.floor(bottom / u) <= 3) ?? 50000;
  const values = [0];
  for (let value = unit; value <= top; value += unit) values.push(value);
  for (let value = -unit; value >= -bottom; value -= unit) values.push(value);
  const scale = values.map((value) => {
    const line = el("span", value ? "rv-grid" : "rv-grid zero", [el("b", "", value ? `${value > 0 ? "+" : "−"}${Math.abs(value) / 1000}k` : "0")]);
    line.style.top = `${((top - value) / span) * 100}%`;
    return line;
  });
  const bars = gold.map(([time, gap], i) => {
    const bar = el("span", "rv-bar", gap ? [el("i", gap > 0 ? "us" : "them")] : null);
    bar.style.flexGrow = String(time - (i ? gold[i - 1][0] : 0));
    if (gap) bar.firstChild.style.height = `${(Math.abs(gap) / span) * 100}%`;
    bar.title = `${i === gold.length - 1 ? `Fin (${clock(time)})` : `${Math.round(time / 60)} min`} : ${signedKilo(gap)}`;
    return bar;
  });
  // Les traits d'abord : les barres passent devant.
  const chart = el("div", "rv-bars", [...scale, ...bars]);
  chart.style.setProperty("--zero", `${(top / span) * 100}%`);
  // Repères de temps : toutes les 5 minutes (10 au-delà de 25 minutes), pas trop près de la fin.
  const step = end > 25 * 60 ? 10 : 5;
  const ticks = [];
  for (let minute = step; minute * 60 < end - 120; minute += step) {
    const tick = el("span", "", `${minute} min`);
    tick.style.left = `${((minute * 60) / end) * 100}%`;
    ticks.push(tick);
  }
  return el("div", "rv-chart", [chart, el("div", "rv-ticks", ticks)]);
}

// Kills, dégâts, vision (sur la Faille) et objectifs pris : les deux chiffres en grand (« 99k » au-delà de 10 000,
// le compte exact au survol), au-dessus d'une barre partagée ; pas ceux à 0 des deux côtés.
function teamFigures(review) {
  const [us, them] = review.teams;
  const short = (n) => (n >= 10000 ? `${Math.round(n / 1000)}k` : String(n));
  const figures = TEAM_FIGURES.filter(([, key]) => (key !== "vision" || onRift(review)) && (us[key] || them[key]));
  return el("div", "rv-figures", figures.map(([label, key, name]) => {
    const left = el("span", "us");
    const right = el("span", "them");
    left.style.flexGrow = String(us[key]);
    right.style.flexGrow = String(them[key]);
    const figure = el("div", "rv-figure", [
      el("span", "rv-key", label),
      el("span", "rv-pair", [el("span", "us", short(us[key])), el("span", "them", short(them[key]))]),
      el("span", "rv-split", [left, right]),
    ]);
    figure.title = `${name} : ${whole(us[key])} contre ${whole(them[key])}`;
    return figure;
  }));
}
