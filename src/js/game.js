// En partie : les deux équipes, le face-à-face, ton build et le prochain achat.

"use strict";

// ---------- En partie ----------

// Valeur des objets d'une équipe ; null tant qu'un prix manque.
function teamValue(team) {
  if (!team.length || team.some((p) => p.itemsValue == null)) return null;
  return team.reduce((sum, p) => sum + p.itemsValue, 0);
}

function renderGame(game) {
  for (const id of ["score", "game-loading", "me-card", "game-build", "faceoff"]) $(id).hidden = true;
  if (!game) return;
  $("game-loading").hidden = game.ready;
  if (game.ready) {
    renderScore(game);
    renderMe(game);
    renderGameBuild(game);
  }
  renderFaceoff(game);
}

// Ton build en détail, sous ta carte : le prochain achat avec l'or qu'il te manque, l'ordre des achats, la suite
// avec les % de victoires OP.GG, les objets contre l'équipe d'en face et la montée des compétences.
function renderGameBuild(game) {
  $("game-build").hidden = false;
  $("gb-empty").hidden = Boolean(game.build);
  $("gb-body").hidden = !game.build;
  if (game.build) fillBuild($("gb-body"), $("gb-aside"), game);
}

// Le build dans `body` (et son titre dans `aside`), refait seulement quand il change ; l'or en poche, lui, change
// chaque seconde : juste la barre et le texte. Sert à l'écran de partie et à l'app par-dessus le jeu.
function fillBuild(body, aside, game) {
  const build = game.build;
  const key = JSON.stringify([game.panel, build]);
  if (body.dataset.key !== key) {
    body.dataset.key = key;
    const form = build.form ? ` · ${FORMS[build.form]}` : "";
    aside.textContent = `OP.GG${build.versus ? ` · vs ${build.versus}` : ""}${form}`;
    const me = game.allies.find((p) => p.me);
    body.replaceChildren(...buildBlocks(game.panel, build, me?.championId ?? 0));
  }
  const next = build.next;
  const gold = body.querySelector(".gb-gold");
  if (!next || !gold) return;
  const missing = next.left - game.gold;
  gold.querySelector(".fill").style.width = `${next.left ? Math.min(100, (game.gold / next.left) * 100) : 100}%`;
  gold.querySelector(".text").textContent =
    missing > 0 ? `Il te manque ${whole(missing)} or` : "Tu as de quoi l'acheter";
  gold.classList.toggle("ready", missing <= 0);
}

// Icône d'un objet du build : grisée avec une coche si tu l'as ; au survol, son nom et son prix.
function buildIcon(item, size, under) {
  const box = el("span", `gb-icon ${size}${item.owned ? " owned" : ""}`, [smallIcon(iconUrl(`item-${item.id}`), "gb-img")]);
  if (item.count > 1) box.append(el("span", "count", String(item.count)));
  box.title = [item.name, item.price ? `${whole(item.price)} or` : "", item.owned ? "déjà à toi" : ""]
    .filter(Boolean)
    .join(" · ");
  return under == null ? box : el("span", "gb-under", [box, el("span", "gb-note", under)]);
}

function buildBlocks(panel, build, championId) {
  const blocks = [];
  const next = build.next;
  if (next) {
    const names = next.items.map((it) => (it.count > 1 ? `${it.name} ×${it.count}` : it.name)).join(", ");
    const gold = el("div", "gb-gold", [el("span", "bar", [el("span", "fill")]), el("span", "text")]);
    const parts = next.components.length
      ? el("div", "gb-parts", next.components.map((c) => buildIcon(c, "part")))
      : null;
    blocks.push(
      el("div", "gb-next", [
        el("span", "gb-k", "PROCHAIN ACHAT"),
        el("div", "gb-next-main", [
          el("div", "gb-next-icons", next.items.map((it) => buildIcon(it, "big"))),
          el("div", "gb-next-text", [
            el("div", "gb-name", [el("span", "", names), el("span", "gb-price", `${whole(next.price)} or`)]),
            gold,
          ]),
          parts,
        ]),
      ]),
    );
  } else {
    blocks.push(el("p", "muted small", "Build principal acheté : la suite et les objets contre eux sont en dessous."));
  }
  // L'ordre des achats : départ › 1er objet (son autre choix en petit) › bottes › 2e › 3e.
  const path = panel.filter((row) => /^\d/.test(row.label));
  const steps = path.flatMap((row, i) => {
    const icons = row.items.map((it) => buildIcon(it, it.size === "alt" ? "alt" : "step"));
    const step = el("span", `gb-step${row.done ? " done" : ""}${row.next ? " next" : ""}`, icons);
    return i ? [el("span", "gb-arrow", "›"), step] : [step];
  });
  if (steps.length) blocks.push(el("div", "gb-row", [el("span", "gb-k", "ORDRE"), el("div", "gb-path", steps)]));
  // Sets d'objets du duel (les 3 objets principaux) : le classique, puis 2 autres, avec leur % de victoires sur
  // OP.GG ; celui de l'ordre des achats en bleu. Seulement ici, pas sur le panneau posé sur le jeu.
  const sets = build.sets ?? [];
  if (sets.length > 1) {
    const rows = sets.map((set) => {
      const box = el("div", `gb-set${set.current ? " on" : ""}`, [
        el("span", "gb-set-icons", set.items.map((it) => buildIcon(it, "set"))),
        el("span", "gb-set-rate", [
          set.games ? number((set.wins / set.games) * 100, 1) : "–",
          el("small", "", " %"),
          el("span", "gb-set-games", ` · ${whole(set.games)}`),
        ]),
      ]);
      box.title = `${set.items.map((it) => it.name).join(" → ")} : ${whole(set.games)} parties${set.current ? " (celui de l'ordre)" : ""}`;
      return box;
    });
    blocks.push(el("div", "gb-row", [el("span", "gb-k", "SETS D'OBJETS"), el("div", "gb-sets", rows)]));
  }
  // La suite, les objets contre l'équipe d'en face et la montée des compétences, côte à côte.
  const rate = (it) => (it.games ? `${Math.round((it.wins / it.games) * 100)} %` : "");
  const more = panel.find((row) => row.label === "+");
  const versus = panel.find((row) => row.label === "VS");
  const halves = [];
  if (more) halves.push(el("div", "gb-half", [el("span", "gb-k", "ENSUITE"), el("div", "gb-icons", more.items.map((it) => buildIcon(it, "mid", rate(it))))]));
  if (versus) {
    const icons = versus.items.map((it) => buildIcon(it, "mid", it.reason.toUpperCase()));
    halves.push(el("div", "gb-half", [el("span", "gb-k", "CONTRE EUX"), el("div", "gb-icons", icons)]));
  }
  if (build.skills.length) {
    // Les icônes de ses compétences (la touche dans le coin), sinon juste les touches.
    const skill = (key) => (championId > 0 ? keyIcon(iconUrl(`ability-${championId}-${key.toLowerCase()}`), key, key) : el("span", "key", key));
    const keys = build.skills.flatMap((key, i) => (i ? [el("span", "gb-arrow", "›"), skill(key)] : [skill(key)]));
    halves.push(el("div", "gb-half gb-climb", [el("span", "gb-k", "MONTÉE"), el("div", "gb-skills", keys)]));
  }
  if (halves.length) blocks.push(el("div", "gb-halves", halves));
  if (build.enemyNote) blocks.push(el("div", "gb-foot", [el("span", "gb-enemy", `En face : ${build.enemyNote}`)]));
  // Le conseil d'OP.GG contre ton adversaire de couloir (en anglais : OP.GG ne le traduit pas), sur 2 lignes au
  // plus ; en entier au survol.
  const tip = build.tip;
  if (tip?.text) {
    const style = PLAY_STYLES[tip.playStyle] ?? "";
    const title = `ASTUCE CONTRE ${upper(tip.versus)}${style ? ` · ${upper(style)}` : ""}`;
    const block = el("div", "gb-tip", [el("span", "gb-k", title), el("p", "", `« ${tip.text} »`)]);
    block.title = tip.text;
    blocks.push(block);
  }
  return blocks;
}

function renderScore(game) {
  $("score").hidden = false;
  const kills = (team) => team.reduce((sum, p) => sum + p.kills, 0);
  $("kills-us").textContent = kills(game.allies);
  $("kills-them").textContent = kills(game.enemies);
  $("clock").textContent = clock(game.gameTime);
  const ours = teamValue(game.allies);
  const theirs = teamValue(game.enemies);
  const gap = ours == null || theirs == null ? null : ours - theirs;
  $("worth-us").textContent = ours == null ? "—" : whole(ours);
  $("worth-them").textContent = theirs == null ? "—" : whole(theirs);
  $("gap-value").textContent = gap == null ? "—" : signed(gap);
  // La case de l'écart prend la couleur de l'équipe qui a le plus d'or en objets.
  $("gold-gap").className = `gold-gap ${gapClass(gap)}`;
}

function renderMe(game) {
  $("me-card").hidden = false;
  setArt($("me-skin"), game.skinId);
  $("me-line").textContent = ["TOI", LANE_NAMES[game.position], `NIVEAU ${game.level}`].filter(Boolean).join(" · ");
  $("me-champion").textContent = upper(game.champion);

  $("kda").textContent = `${game.kills}/${game.deaths}/${game.assists}`;
  // L'API de la partie ne donne les CS que par paliers de 10 (0, 10, 20…) : on affiche la fourchette,
  // et le rythme par minute estimé au milieu de la fourchette. Le compte exact arrive après la partie.
  const minutes = game.gameTime / 60;
  $("cs").textContent = `${game.cs}–${game.cs + 9}`;
  $("cs-label").textContent = game.cs >= 10 && minutes >= 1 ? `CS · ≈ ${decimal((game.cs + 4.5) / minutes)}/min` : "CS";
  $("gold").textContent = whole(game.gold);
}

// Les 10 champions couloir par couloir, avec l'écart de valeur des objets ;
// sans postes (ARAM...), les deux équipes côte à côte. Pendant le chargement : champions et rangs seulement.
function renderFaceoff(game) {
  const { allies, enemies, ready } = game;
  if (!allies.length && !enemies.length) return;
  $("faceoff").hidden = false;
  // Refait seulement quand un joueur change (niveau, KDA, objets…), pas à chaque seconde de la partie.
  const key = JSON.stringify([allies, enemies, ready]);
  if ($("faceoff-rows").dataset.key === key) return;
  $("faceoff-rows").dataset.key = key;
  const laned = (p) => Boolean(LANE_NAMES[p.position]);
  const lanes = allies.some(laned) && enemies.some(laned);
  const myLane = allies.find((p) => p.me)?.position;
  // Joueurs venus avec chacun (duo, groupe) : leurs champions.
  const everyone = [...allies, ...enemies];
  const mates = (p) => (p?.group ? everyone.filter((q) => q !== p && q.group === p.group).map((q) => q.champion) : []);
  const rows = [];
  if (lanes) {
    for (const [lane, label] of LANES) {
      const ally = allies.find((p) => p.position === lane);
      const enemy = enemies.find((p) => p.position === lane);
      if (!ally && !enemy) continue;
      const gap = ready && ally?.itemsValue != null && enemy?.itemsValue != null ? ally.itemsValue - enemy.itemsValue : null;
      // La case du milieu prend la couleur du joueur qui a le plus d'or en objets dans ce couloir.
      rows.push(
        el("div", "forow", [
          faceCell(ally, ready, false, false, mates(ally)),
          el("div", `lane ${gapClass(gap)}`, [el("span", "k", label), el("span", "v", gap == null ? "" : signed(gap))]),
          faceCell(enemy, ready, true, lane === myLane, mates(enemy)),
        ]),
      );
    }
  }
  // Sans postes, ou joueurs au poste inconnu : côte à côte, sans écart par couloir.
  const rest = (team) => (lanes ? team.filter((p) => !laned(p)) : team);
  const [left, right] = [rest(allies), rest(enemies)];
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    rows.push(
      el("div", "forow nolane", [
        faceCell(left[i], ready, false, false, mates(left[i])),
        faceCell(right[i], ready, true, false, mates(right[i])),
      ]),
    );
  }
  $("faceoff-rows").replaceChildren(...rows);
  $("faceoff-title").textContent = lanes ? "FACE-À-FACE" : "LES ÉQUIPES";
  $("faceoff-aside").textContent = lanes && ready ? "écart d'or par couloir" : "";
  $("faceoff-note").hidden = !(ready && teamValue(allies) != null && teamValue(enemies) != null);
}

// Rang d'un joueur de la partie : emblème et division, « Non classé », « Rang masqué » (mode streamer) ou « — ».
// Fiche rapide d'après ses dernières parties (lues pendant le chargement) : sa série en cours, à partir de 3 d'affilée,
// et ses parties sur son champion (« 13 sur 19 »), avec le % à partir de 3 parties (en dessous, il ne veut rien dire).
function recentLine(player) {
  const recent = player.recent;
  if (!recent?.games) return null;
  const { games, streak, championGames: on, championWins: wins } = recent;
  const parts = [];
  if (Math.abs(streak) >= 3) {
    const won = streak > 0;
    parts.push(el("span", `streak ${won ? "win" : "loss"}`, `${Math.abs(streak)} ${won ? "V" : "D"} d'affilée`));
  }
  const rate = on >= 3 ? ` · ${Math.round((wins / on) * 100)} %` : "";
  // Sans le nom du champion (déjà en tête de la case) : la ligne tient sans passer à la ligne.
  parts.push(el("span", "", on ? `${on} sur ${games}${rate}` : `0 sur ses ${games} dernières`));
  const line = el("span", "recent", parts);
  line.title = on
    ? `${player.champion} : ${on} de ses ${games} dernières parties${on >= 3 ? `, ${Math.round((wins / on) * 100)} % de victoires` : ""}`
    : `${player.champion} : aucune de ses ${games} dernières parties`;
  line.title += " (toutes files, sans les parties annulées)";
  return line;
}

function rankLine(player) {
  const line = el("span", "rank");
  if (player.rankHidden) line.textContent = "Rang masqué";
  else if (!player.rank) line.textContent = "—";
  else if (!player.rank.tier) line.textContent = "Non classé";
  else setRank(line, player.rank, "small", true);
  return line;
}

// Maillon des joueurs venus ensemble (duo, groupe), une couleur par groupe. Dessin fixe (aucune donnée extérieure).
const LINK = `<svg viewBox="0 0 16 16" aria-hidden="true">
  <path d="M6.6 9.4l2.8-2.8M7.3 4.6l1.2-1.2a2.6 2.6 0 0 1 3.7 3.7L11 8.3M8.7 11.4l-1.2 1.2a2.6 2.6 0 0 1-3.7-3.7L5 7.7"/>
</svg>`;

function groupMark(player, mates) {
  if (!player.group || !mates.length) return null;
  const node = el("span", `link g${((player.group - 1) % 4) + 1}`);
  node.innerHTML = LINK;
  const names = mates.length > 1 ? `${mates.slice(0, -1).join(", ")} et ${mates.at(-1)}` : mates[0];
  node.title = `${mates.length > 1 ? "En groupe" : "En duo"} avec ${names} : au moins 2 parties ensemble parmi leurs 20 dernières`;
  return node;
}

// Joueur déjà croisé (allié ou adversaire) dans une de tes 3 dernières parties. Horloge : dessin fixe (aucune donnée
// extérieure).
const HISTORY = `<svg viewBox="0 0 24 24" aria-hidden="true">
  <path d="M4 12a8 8 0 1 0 2.3-5.7L4 8.6"/><path d="M4 4.2v4.4h4.4"/><path d="M12 7.5v4.5l3 1.8"/>
</svg>`;

// Pastille argentée : l'horloge, l'icône du champion qu'il jouait alors (cerclée de bleu s'il était avec toi, d'orange
// s'il était contre toi) et il y a combien de parties (« −1 » : ta dernière partie, « −2 » : l'avant-dernière).
function metMark(player) {
  const met = player.met;
  if (!met) return null;
  const clock = el("span", "met-clock");
  clock.innerHTML = HISTORY;
  const node = el("span", `met ${met.ally ? "was-ally" : "was-enemy"}`, [
    clock,
    champIcon(met.championId, met.champion),
    el("span", "met-ago", `−${met.ago}`),
  ]);
  const when = ["à ta dernière partie", "à ton avant-dernière partie", "il y a 3 parties"][met.ago - 1] ?? "récemment";
  node.title = `Déjà croisé ${when} : il jouait ${met.champion} ${met.ally ? "dans ton équipe" : "contre toi"}`;
  return node;
}

// Smurf probable : hexagone rouge avec un loup (masque). Dessin fixe (aucune donnée extérieure).
const MASK = `<svg viewBox="0 0 24 24" aria-hidden="true">
  <polygon class="hex" points="12,1.5 21.6,7 21.6,17 12,22.5 2.4,17 2.4,7"/>
  <path class="mask" d="M4.6 10.2c2.2-1.7 5-1.9 7.4-.5 2.4-1.4 5.2-1.2 7.4.5.5 2.6-.8 4.9-3 5.2-1.8.3-3-.9-4.4-.9s-2.6 1.2-4.4.9c-2.2-.3-3.5-2.6-3-5.2z"/>
  <ellipse class="eye" cx="8.6" cy="11.6" rx="1.6" ry="1.1"/><ellipse class="eye" cx="15.4" cy="11.6" rx="1.6" ry="1.1"/>
</svg>`;

function smurfMark(player) {
  if (!player.smurf || !player.rank) return null;
  const node = el("span", "smurf");
  node.innerHTML = MASK;
  const level = player.accountLevel ? `, compte niveau ${player.accountLevel}` : "";
  const bilan = (wins, losses) => `${wins} V – ${losses} D (${Math.round((wins / Math.max(wins + losses, 1)) * 100)} %)`;
  const { rank, recent } = player;
  // Défaites de la saison cachées par le client : le bilan de ses dernières classées.
  node.title =
    rank.lossesHidden && recent
      ? `Smurf probable : ${bilan(recent.rankedWins, recent.rankedLosses)} sur ses dernières classées, ` +
        `${rank.wins} victoires cette saison${level}`
      : `Smurf probable : ${bilan(rank.wins, rank.losses)} en classée cette saison${level}`;
  return node;
}

// OTP : il joue surtout ce champion (au moins 60 % de ses dernières parties). Pastille « OTP », vert vif.
// OTP (« one-trick ») : il joue surtout ce champion. Plus de la moitié de ses parties classées de la saison (OP.GG,
// 20 au moins), ou 60 % de ses dernières parties (recent.otp : saison pas encore lue, ou il s'y est mis depuis peu).
function otpMark(player) {
  const recent = player.recent;
  const season = player.season;
  const champ = season?.champions.find((c) => c.championId === player.championId);
  const bySeason = season?.games >= 20 && champ?.games * 2 > season.games;
  if (!bySeason && !recent?.otp) return null;
  const node = el("span", "otp", "OTP");
  const rate = (wins, games) => (games >= 3 ? ` (${Math.round((wins / games) * 100)} % de victoires)` : "");
  node.title = bySeason
    ? `OTP : ${champ.games} de ses ${season.games} parties classées de la saison sur ${player.champion}${rate(champ.wins, champ.games)}`
    : `OTP : ${recent.championGames} de ses ${recent.games} dernières parties sur ${player.champion}${rate(recent.championWins, recent.championGames)}`;
  return node;
}

function faceCell(player, ready, enemy, opponent, mates) {
  const side = enemy ? " enemy" : "";
  if (!player) return el("div", `fcell${side} empty`, [champIcon(0, ""), el("div", "txt", [el("span", "fname", "?")])]);
  const classes = `fcell${side}${player.me ? " me" : ""}${opponent ? " opp" : ""}`;
  const cell = el("div", classes, [
    champIcon(player.championId, player.champion),
    el("div", "txt", [
      el("div", "fhead", [
        el("span", "fname", `${upper(player.champion)}${player.me ? " · TOI" : ""}`),
        groupMark(player, mates),
        metMark(player),
        smurfMark(player),
        otpMark(player),
      ]),
      ready && el("span", "line", `niv. ${player.level} · ${player.kills}/${player.deaths}/${player.assists}`),
      // Sur la ligne du rang, pour que les 5 couloirs tiennent toujours dans le bloc.
      el("div", "rank-row", [rankLine(player), recentLine(player)]),
    ]),
  ]);
  // Un clic : son profil (joueurs de ta région ; pas ceux en mode streamer).
  return player.me ? cell : profileLink(cell, player.riotId, player.puuid, "");
}
