// Fin de partie : dès la fin d'une partie, une page à la place de ton salon, avec le résultat et tes LP, tes stats
// face à la moyenne de ton poste, les 10 joueurs et le bilan. D'abord d'après l'écran de fin du client (là dès la
// fin), puis complétée quand l'app a enregistré la partie, quelques minutes plus tard (LP s'ils manquaient, score
// carry, objectifs). Jusqu'à « SALON ✕ » (ou Échap), ou la prochaine sélection.

"use strict";

let endClosed = null; // partie dont la page a été refermée
let endKey = ""; // ce que montre la page (partie, enregistrée ou non, LP) : relue dans le client s'il change

// La partie dont la page s'ouvre : celle qui vient de finir (state.endGame), si tu ne l'as pas refermée.
function endGameOf(state) {
  const end = state.endGame;
  return end && end.gameId !== endClosed ? end : null;
}

function closeEnd() {
  endClosed = lastState?.endGame?.gameId ?? null;
  if (lastState) render(lastState);
}

// `recording` : l'app n'a pas encore enregistré la partie (state.recording).
function renderEnd(end, recording) {
  $("end-page").hidden = !end;
  if (!end) return;
  $("ep-verdict").textContent = end.win ? "VICTOIRE" : "DÉFAITE";
  $("ep-verdict").className = `result ep-verdict${end.win ? "" : " lost"}`;
  const ranked = end.queueId === 420 || end.queueId === 440;
  const lp = lpBadge(end.lpChange, "big") ?? (ranked && recording ? el("span", "ep-wait", "LP : en attente du client…") : null);
  $("ep-lp").replaceChildren(...[lp].filter(Boolean));
  $("ep-title").replaceChildren(
    ...[
      el("span", "ally", upper(end.champion)),
      end.opponent && el("small", "", "VS"),
      end.opponent && el("span", "enemy", upper(end.opponent)),
    ].filter(Boolean),
  );
  $("ep-meta").textContent = [queueName(end), clock(end.duration), ago(ended(end))].join(" · ");
  setArt($("ep-art"), end.skinId || end.championId * 1000);
  const key = `${end.gameId}|${recording}|${end.lpChange}`;
  if (key === endKey) return;
  const first = !endKey.startsWith(`${end.gameId}|`);
  endKey = key;
  if (first) {
    for (const id of ["ep-stats-body", "ep-teams", "ep-review-body"]) $(id).replaceChildren();
    $("ep-stats-aside").textContent = "";
    $("ep-note").hidden = true;
    endStatus("Lecture de la partie dans le client…");
  }
  invoke("match_details", { gameId: end.gameId, championId: end.championId })
    .then((details) => endKey === key && fillEnd(details, end))
    .catch((error) => endKey === key && first && endStatus(String(error)));
}

function endStatus(text) {
  $("ep-status").textContent = text;
  $("ep-status").hidden = !text;
}

function fillEnd(details, end) {
  endStatus("");
  const [us, them] = details.teams;
  const me = us.players.find((p) => p.me);
  const review = details.review;
  // Tes stats : face à la moyenne de ton poste et à ton adversaire direct (bilan), ou seules (modes sans bilan).
  const who = REVIEW_GROUPS[review?.position];
  $("ep-stats-aside").textContent = review?.reference && who ? `face à la moyenne des ${who}` : "";
  $("ep-stats-body").replaceChildren(review ? reviewStats(review, end) : endCells(me, end.duration));
  const most = Math.max(1, ...[...us.players, ...them.players].map((p) => p.damage));
  $("ep-teams").replaceChildren(
    endTeam(us, true, most, end.duration, details.early),
    endTeam(them, false, most, end.duration, details.early),
  );
  // Écran de fin du client : pas d'objectifs, donc pas encore de score carry.
  $("ep-note").hidden = !details.early;
  $("ep-review-body").replaceChildren(
    ...(review
      ? [reviewPoints(review), reviewTeams(review, details.early)]
      : [el("p", "ep-empty", "Pas de bilan pour ce mode : il en faut un avec deux équipes de 5.")]),
  );
}

// Modes sans bilan : tes chiffres seuls.
function endCells(me, duration) {
  if (!me) return el("p", "ep-empty", "Ta ligne n'est pas dans cette partie.");
  const minutes = Math.max(duration / 60, 1);
  const cell = (label, value) => el("div", "cell", [el("div", "k", label), el("div", "v", value)]);
  return el("div", "cells", [
    cell("KDA", `${me.kills}/${me.deaths}/${me.assists}`),
    cell("CS", `${me.cs} · ${decimal(me.cs / minutes)}/min`),
    cell("Dégâts", whole(me.damage)),
    cell("Or", kilo(me.gold)),
  ]);
}

// Une équipe : son résultat et ses totaux, puis ses 5 joueurs (score carry une fois la partie enregistrée).
function endTeam(team, ours, most, duration, early) {
  const sum = (key) => team.players.reduce((total, p) => total + p[key], 0);
  const best = Math.min(...team.players.map((p) => p.place));
  return el("div", `ep-team${ours ? "" : " enemy"}`, [
    el("div", "ep-team-head", [
      el("span", "ep-side", ours ? "TON ÉQUIPE" : "EN FACE"),
      el("span", `ep-outcome${team.win ? "" : " lost"}`, team.win ? "VICTOIRE" : "DÉFAITE"),
      el("span", "ep-sum", `${sum("kills")}/${sum("deaths")}/${sum("assists")} · ${kilo(sum("gold"))} d'or`),
    ]),
    ...team.players.map((p) => {
      const title = !early && p.place === best ? (team.win ? "MVP" : "ACE") : null;
      return endRow(p, most, duration, title, early);
    }),
  ]);
}

// Un joueur : champion et niveau, nom et rang, KDA, dégâts aux champions, CS, or, score carry.
function endRow(p, most, duration, title, early) {
  const rank = el("span", "mrank");
  if (p.rank) setRank(rank, p.rank, "small");
  const riotId = p.tag ? `${p.name}#${p.tag}` : p.name;
  const who = el("div", "mwho", [el("span", "mname", p.me ? [p.name || "?", el("small", "", " · TOI")] : p.name || "?"), rank]);
  who.title = riotId;
  if (!p.me) profileLink(who, riotId, p.puuid, "");
  const fill = el("span");
  fill.style.width = `${(p.damage / most) * 100}%`;
  const minutes = Math.max(duration / 60, 1);
  return el("div", `ep-row${p.me ? " me" : ""}`, [
    el("div", "mchamp", [champIcon(p.championId, ""), el("span", "lvl", p.level)]),
    who,
    el("div", "mpair", [el("span", "v", `${p.kills}/${p.deaths}/${p.assists}`), el("span", "k", `${kda(p.kills, p.deaths, p.assists)} KDA`)]),
    el("div", "mpair", [el("span", "v", whole(p.damage)), el("span", "mbar", [fill])]),
    el("div", "mpair", [el("span", "v", String(p.cs)), el("span", "k", `${decimal(p.cs / minutes)}/min`)]),
    el("span", "mnum", kilo(p.gold)),
    early ? el("div", "mcarry", [el("span", "muted", "—")]) : carryCell(p, title),
  ]);
}
