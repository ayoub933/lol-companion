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
  showMatch(game);
}

// En-tête de la partie, puis ses joueurs et son bilan lus dans le client. `again` : la même partie, mieux connue
// (enregistrée par l'app après l'écran de fin) ; ce qui est affiché reste jusqu'à la réponse.
function showMatch(game, again = false) {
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
  const opgg = viewing?.source === "opgg";
  if (!again) {
    $("match-teams").replaceChildren();
    renderReview(null);
    matchStatus(opgg ? "Lecture de la partie sur OP.GG…" : "Lecture de la partie dans le client…");
  }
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

// Partie qui vient de finir : son détail s'ouvre de lui-même, une fois, sur ton salon, si rien d'autre n'y est
// ouvert (joueur cherché, autre partie). D'abord avec les stats de l'écran de fin du client (endOfGame), là dès la
// fin ; puis, s'il est encore ouvert, il se complète (LP, score carry, bilan) quand l'app enregistre la partie,
// quelques minutes plus tard (« Mise à jour… »). Sans écran de fin lu, il s'ouvre à l'enregistrement. Une
// sélection qui commence entre-temps l'emporte : la carte du dernier match garde le bilan.
let recordingFrom; // dernière partie connue quand l'enregistrement a commencé ; undefined hors enregistrement
let endShown = null; // partie dont le détail s'est déjà ouvert de lui-même
function openRecordedGame(state, lobby) {
  const last = state.history?.last;
  const free = lobby && !viewing && !openGame;
  const end = state.endOfGame;
  if (end && end.gameId !== endShown) {
    endShown = end.gameId;
    if (free) openMatch(end);
  }
  if (state.recording) {
    if (recordingFrom === undefined) recordingFrom = last?.gameId ?? null;
    return;
  }
  if (recordingFrom === undefined) return;
  const before = recordingFrom;
  recordingFrom = undefined;
  if (!last || last.gameId === before) return;
  if (openGame?.gameId === last.gameId) showMatch(last, true);
  else if (free && last.gameId !== endShown) openMatch(last);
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
  renderReview(details.review, game);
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
function renderReview(review, game) {
  $("match-review").hidden = !review;
  if (!review) return $("match-review").replaceChildren();
  $("match-review").replaceChildren(reviewPoints(review), reviewStats(review, game), reviewTeams(review));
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

// Les deux équipes, chiffre par chiffre : la sienne à gauche (bleu), celle d'en face à droite (orange) ; pas de
// vision hors de la Faille.
function reviewTeams(review) {
  const [us, them] = review.teams;
  const rows = [
    ["Kills", "kills", String],
    ["Or", "gold", kilo],
    ["Dégâts", "damage", kilo],
    onRift(review) && ["Vision", "vision", String],
    ["Tours", "towers", String],
    ["Dragons", "dragons", String],
    ["Nashor", "barons", String],
    ["Hérauts", "heralds", String],
    ["Larves", "grubs", String],
  ].filter((row) => row && (us[row[1]] || them[row[1]]));
  const split = (a, b) => {
    const left = el("span", "us");
    const right = el("span", "them");
    left.style.flexGrow = String(a);
    right.style.flexGrow = String(b);
    return el("span", "rv-split", [left, right]);
  };
  return el("div", "rv-box", [
    el("div", "rv-head", [
      el("span", "", "LES ÉQUIPES"),
      el("span", "rv-sides", [el("span", "us", viewing ? "SON ÉQUIPE" : "TON ÉQUIPE"), el("span", "them", "EN FACE")]),
    ]),
    el("div", "rv-teams", rows.map(([label, key, format]) =>
      el("div", "rv-team-row", [
        el("span", "rv-key", label),
        el("span", "rv-us", format(us[key])),
        split(us[key], them[key]),
        el("span", "rv-them", format(them[key])),
      ]))),
  ]);
}
