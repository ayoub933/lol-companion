// Sélection des champions : le duel, tes meilleurs choix, l'aide au choix, les runes, le build, les équipes
// et les bans.

"use strict";

// ---------- Sélection des champions ----------

function renderSelection(runes) {
  for (const id of ["duel-hero", "duel", "bans", "picks", "help", "runes", "build"]) $(id).hidden = true;
  if (!runes) return;
  renderDuelHero(runes);
  renderDuel(runes);
  renderBans(runes);
  renderPicks(runes);
  renderHelp(runes);
  renderRunes(runes);
  renderBuild(runes);
}

// Tes meilleurs choix : tes champions à ton poste (parties suivies par l'app et ta liste du client), du plus joué
// au moins joué puis par ton % de victoires (voir best_picks dans lol.rs). Le champion survolé est en doré.
function renderBest(runes) {
  const list = runes.best ?? [];
  const opponent = runes.enemies.find((e) => e.id === runes.opponentId);
  $("matchup-games").textContent = list.length ? "tes parties à ce poste" : "";
  if (!list.length) {
    $("best").replaceChildren(
      el("p", "empty-msg", "Pas de champion à proposer : pas encore de parties à ce poste (suivies par l'app ou dans ta liste du client), ou tes champions sont déjà pris ou bannis."),
    );
    return;
  }
  const percent = (rate) => `${decimal(rate * 100)}\u00a0%`;
  // Dernière colonne : contre ton adversaire direct s'il est connu, sinon à ce poste (le classement suit la même).
  const versus = Boolean(opponent);
  const head = el("div", "best-row best-head", [
    el("span", "", ""),
    el("span", "", ""),
    el("span", "", ""),
    el("span", "", "TOI"),
    el("span", "", "TIER"),
    el("span", "", versus ? `VS ${upper(opponent.name)}` : "AU POSTE"),
  ]);
  const rows = list.map((p, i) => {
    const rate = versus ? p.versusRate : p.positionRate || null;
    const row = el("div", `best-row${p.championId === runes.championId ? " current" : ""}`, [
      el("span", "rank", i + 1),
      champIcon(p.championId, p.name),
      el("span", "best-name", upper(p.name)),
      el("span", "best-mine", [el("strong", rateClass(p.wins, p.games), `${Math.round((p.wins / p.games) * 100)} %`), ` · ${plural(p.games, "partie")}`]),
      el("span", "", p.tier ? [el("span", `opgg-tier t${p.tier}`, `T${p.tier}`)] : "–"),
      el("span", `best-rate ${rate == null ? "" : rateClassOf(rate)}`, rate == null ? "–" : percent(rate)),
    ]);
    row.title = [
      `${p.name} : ${plural(p.wins, "victoire")} en ${plural(p.games, "partie")} à ce poste (parties suivies par l'app et ta liste du client)`,
      p.tier ? `Tier ${p.tier} à ce poste sur OP.GG, ${percent(p.positionRate)} de victoires` : "Pas classé à ce poste sur OP.GG",
      opponent &&
        (p.versusRate == null
          ? `Pas de données OP.GG contre ${opponent.name} : classé d'après ses victoires à ce poste`
          : `${percent(p.versusRate)} de victoires contre ${opponent.name} sur OP.GG (${plural(p.versusGames, "partie")})`),
      opponent && p.duelGames > 0 && `Ton bilan contre ${opponent.name} avec lui : ${p.duelWins} V – ${p.duelGames - p.duelWins} D`,
    ]
      .filter(Boolean)
      .join("\n");
    return row;
  });
  $("best").replaceChildren(head, ...rows);
}

// Pas assez de place pour tous tes meilleurs choix (pendant les bans, leur bloc prend de la hauteur) : les derniers
// sont cachés plutôt que coupés. Appelée par layout(), une fois la hauteur des blocs fixée.
function fitBest() {
  const card = $("duel");
  if (card.hidden || $("best").hidden) return;
  const rows = [...$("best").querySelectorAll(".best-row:not(.best-head)")];
  for (const row of rows) row.hidden = false;
  for (let i = rows.length - 1; i > 0 && card.scrollHeight > card.clientHeight; i--) rows[i].hidden = true;
}

// Toi (avec ton skin) contre ton adversaire direct (son illustration de base).
function renderDuelHero(runes) {
  $("duel-hero").hidden = false;
  const me = runes.allies.find((a) => a.me);
  const myId = runes.championId || me?.championId || 0;
  const myName = runes.champion || me?.name || "";
  const locked = Boolean(runes.champion) && !runes.preview;
  const skin = runes.skinId && Math.floor(runes.skinId / 1000) === myId ? runes.skinId : myId * 1000;
  setArt($("me-art"), myId > 0 ? skin : 0);
  const position = runes.laning ? POSITIONS[runes.position] : "";
  $("me-label").textContent = ["TOI", position, !locked && myId > 0 && "SURVOL"].filter(Boolean).join(" · ");
  setName($("me-name"), myName ? upper(myName) : "EN ATTENTE", !myName);

  $("duel-hero").classList.toggle("solo", !runes.laning);
  if (!runes.laning) return;
  const opponent = runes.enemies.find((e) => e.id === runes.opponentId);
  setArt($("them-art"), opponent ? opponent.id * 1000 : 0);
  $("them-label").textContent = !opponent
    ? "ADVERSAIRE"
    : runes.opponentManual
      ? "ADVERSAIRE CHOISI"
      : "ADVERSAIRE DEVINÉ";
  setName($("them-name"), opponent ? upper(opponent.name) : "?", !opponent);
}

// Le duel selon OP.GG, et ton bilan dans ce duel d'après l'historique de l'app. Avant de verrouiller, tes meilleurs
// choix sont à sa place ; le duel du champion survolé reste à un clic (« LE DUEL »).
let duelChosen = false; // « LE DUEL » cliqué avant de verrouiller
function renderDuel(runes) {
  $("duel").hidden = false;
  const matchup = runes.matchup;
  const ready = runes.laning && runes.championId > 0 && runes.enemies.length > 0 && Boolean(matchup || runes.duelGames);
  const choosing = runes.laning && !(runes.championId > 0 && !runes.preview);
  if (!choosing) duelChosen = false;
  const best = choosing && !(duelChosen && ready);
  $("duel-title").textContent = best ? "TES MEILLEURS CHOIX" : "LE DUEL";
  $("best-toggle").hidden = !(choosing && ready);
  $("best-toggle").textContent = best ? "LE DUEL ›" : "‹ TES CHOIX";
  $("best").hidden = !best;
  if (best) {
    for (const id of ["duel-rates", "duel-bar", "duel-meta", "duel-record", "matchup-tip", "duel-empty"]) $(id).hidden = true;
    return renderBest(runes);
  }
  $("duel-empty").hidden = ready;
  $("duel-empty").textContent = !runes.laning
    ? "Pas de duel dans ce mode : il n'y a pas de postes."
    : runes.championId > 0
      ? "Le duel s'affiche dès que ton adversaire direct est connu."
      : "Le duel s'affiche dès que tu choisis ton champion.";
  for (const id of ["duel-rates", "duel-bar", "duel-meta", "duel-record", "matchup-tip"]) $(id).hidden = !ready;
  $("matchup-games").textContent = "";
  if (!ready) return;
  const stats = matchup && !matchup.error && matchup.games > 0;
  // Duel absent des données d'OP.GG (trop peu de parties sur ce patch, ou duel rare) ou OP.GG sans réponse : le bloc
  // reste, avec « — » et la raison, plutôt que de disparaître.
  $("duel-rates").hidden = !matchup;
  $("duel-bar").hidden = !matchup;
  $("duel-rates").classList.toggle("none", !stats);
  $("duel-bar").classList.toggle("none", !stats);
  $("matchup-games").textContent = stats ? `${whole(matchup.games)} parties analysées` : matchup ? "pas de données OP.GG" : "";
  $("rate-me").replaceChildren("—");
  $("rate-them").replaceChildren("—");
  $("bar-me").style.width = "50%";
  const edge = $("matchup-edge");
  edge.textContent = "";
  edge.className = "edge";
  if (stats) {
    const rate = (matchup.wins / matchup.games) * 100;
    $("rate-me").replaceChildren(number(rate, 0), el("small", "", " %"));
    $("rate-them").replaceChildren(number(100 - rate, 0), el("small", "", " %"));
    $("bar-me").style.width = `${rate}%`;
    const advantage = matchup.advantage ?? "";
    if (advantage.toUpperCase() === "EVEN") {
      edge.textContent = "duel équilibré";
    } else if (advantage) {
      edge.textContent = `avantage ${advantage}`;
      const same = (name) => name && name.toLowerCase() === advantage.toLowerCase();
      edge.classList.add(same(matchup.opponent) ? "them" : same(runes.champion) ? "me" : "neutral");
    }
  }
  const note = [];
  if (matchup?.error) note.push(`Duel contre ${matchup.opponent} : ${matchup.error}`);
  else if (matchup) {
    if (!stats) note.push(`OP.GG n'a pas encore de parties de ce duel (début de patch, ou duel rare)`);
    const style = PLAY_STYLES[matchup.playStyle] ?? matchup.playStyle;
    if (style) note.push(style.charAt(0).toUpperCase() + style.slice(1));
    if (!matchup.applied) note.push("trop peu de parties : runes générales gardées");
  }
  $("matchup-note").textContent = note.join(" · ");
  $("matchup-note").classList.toggle("error-text", Boolean(matchup?.error));

  const opponent = runes.enemies.find((e) => e.id === runes.opponentId);
  $("duel-record").hidden = !runes.duelGames;
  if (runes.duelGames) {
    $("duel-score").replaceChildren(...record(runes.duelWins, runes.duelGames - runes.duelWins));
    $("duel-who").textContent = `avec ${runes.champion}${opponent ? ` contre ${opponent.name}` : ""}`;
  }
  $("matchup-tip").hidden = !matchup?.tip;
  $("tip-text").textContent = matchup?.tip ? `« ${matchup.tip} »` : "";
}

// Tant que ton ban n'est pas fait : qui bannir. D'abord ceux qui battent ton champion (survolé ou choisi),
// puis les mieux classés de ton poste sur OP.GG.
function renderBans(runes) {
  const help = runes.bans;
  $("bans").hidden = !help;
  if (!help) return;
  const position = SHORT_POSITIONS[help.position] ?? "";
  $("ban-list").replaceChildren(
    ...help.bans.map((b) => {
      const why = b.counter
        ? `BAT ${upper(help.champion)}`
        : [el("span", `opgg-tier t${b.tier}`, `T${b.tier}`), el("span", "", position)];
      const card = el("div", `ban${b.counter ? " counter" : ""}`, [
        champIcon(b.championId, b.name),
        el("span", "bname", upper(b.name)),
        el("span", "bwhy", why),
        el("span", "bpct", [number(b.winRate * 100, 0), el("small", "", " %")]),
      ]);
      const games = b.games ? ` (${whole(b.games)} parties)` : "";
      card.title = b.counter
        ? `${b.name} : ${number(b.winRate * 100, 1)} % de victoires contre ${help.champion}${games}`
        : `${b.name} : tier ${b.tier} à ton poste sur OP.GG, ${number(b.winRate * 100, 1)} % de victoires${games}`;
      return card;
    }),
  );
  $("bans-pending").textContent = help.pending
    ? "Recherche sur OP.GG…"
    : !help.bans.length
      ? "Pas de suggestion d'OP.GG ici."
      : !help.champion
        ? "Survole ton champion : ceux qui le battent passent en premier."
        : "";
}

// Les deux équipes ; un clic sur un adversaire le choisit comme adversaire direct.
function renderPicks(runes) {
  $("picks").hidden = false;
  const { allies, enemies, laning, opponentId, opponentManual: manual } = runes;
  $("picks-aside").textContent = !laning
    ? ""
    : !enemies.length
      ? "en attente des choix adverses"
      : manual
        ? "reclique dessus pour revenir à la devinette"
        : opponentId
          ? "clique ton adversaire si besoin"
          : "clique ton adversaire direct";

  $("pick-allies").replaceChildren(
    ...allies.map((ally) => {
      const hovered = ally.championId > 0 && !ally.locked && !ally.me;
      const tag = ally.me ? "TOI" : hovered ? "SURVOL" : (CLIENT_POSITIONS[ally.position] ?? "");
      const classes = ["pick", ally.me && "me", hovered && "faded", !ally.championId && "empty"];
      return el("div", classes.filter(Boolean).join(" "), [
        champIcon(ally.championId, ally.name),
        el("span", "pname", ally.name ? upper(ally.name) : "…"),
        el("span", "tag", tag),
      ]);
    }),
  );

  const enemyRow = (enemy) => {
    const isOpponent = enemy.id === opponentId;
    const row = el(laning ? "button" : "div", `pick enemy${isOpponent ? " opponent" : ""}`, [
      champIcon(enemy.id, enemy.name),
      el("span", "pname", upper(enemy.name)),
      el("span", "tag", isOpponent ? (manual ? "CHOISI" : "DEVINÉ") : ""),
    ]);
    if (laning) {
      row.type = "button";
      if (enemy.position) {
        row.title = `Poste deviné d'après OP.GG : ${Math.round(enemy.positionRate * 100)} % de ses parties à ce poste`;
      }
      // Clic : cet adversaire ; reclic sur celui choisi : retour à la devinette.
      row.addEventListener("click", () =>
        invoke("set_opponent", { championId: manual && isOpponent ? null : enemy.id }),
      );
    }
    return row;
  };
  const emptySlot = () => el("div", "pick enemy empty", [champIcon(0, ""), el("span", "pname", "…")]);
  let rows = enemies.map(enemyRow);
  if (laning) {
    // Face à face : chaque adversaire en face de l'allié du même poste (poste deviné d'après OP.GG) ; une case
    // vide en face d'un poste encore sans adversaire, puis ceux sans poste dans les cases restantes.
    const placed = new Set();
    rows = allies.map((ally) => {
      const enemy = enemies.find((e) => e.position && e.position === ally.position && !placed.has(e.id));
      if (!enemy) return null;
      placed.add(enemy.id);
      return enemyRow(enemy);
    });
    const rest = enemies.filter((e) => !placed.has(e.id)).map(enemyRow);
    rows = rows.map((row) => row ?? rest.shift() ?? emptySlot()).concat(rest);
  }
  if (!rows.length) rows.push(el("div", "note", "Choix cachés dans ce mode"));
  $("pick-enemies").replaceChildren(...rows);
  renderDamage(runes);
}

// Dégâts des deux équipes : barre physique (ambre) / magique (violet), tanks, et un conseil quand une équipe n'a
// presque qu'un type de dégâts. Les tiens survolés comptent : on voit l'effet d'un choix avant de le verrouiller.
function renderDamage(runes) {
  const { allyDamage: ours, enemyDamage: theirs } = runes;
  const box = $("picks-damage");
  box.hidden = !ours?.champions && !theirs?.champions;
  if (box.hidden) return;
  const side = (team, title, advice) => {
    if (!team.champions) return el("div", "dmg empty", [el("span", "kicker", title), el("span", "muted small", "…")]);
    const total = team.physical + team.magic || 1;
    const ad = el("span", "ad");
    ad.style.width = `${(team.physical / total) * 100}%`;
    const tanks = team.tanks ? ` · ${team.tanks} tank${team.tanks > 1 ? "s" : ""}` : "";
    return el("div", "dmg", [
      el("span", "kicker", title),
      el("span", "dbar", [ad]),
      el("span", "dtext", `${number(team.physical)} AD · ${number(team.magic)} AP${tanks}`),
      advice && el("span", "dtip", advice),
    ]);
  };
  // Ton équipe : il manque un type de dégâts (dès 3 champions). En face : presque que de l'AD ou de l'AP.
  const ourAdvice =
    ours.champions >= 3 && ours.magic <= 1
      ? "peu de dégâts magiques : un champion AP aiderait"
      : ours.champions >= 3 && ours.physical <= 1
        ? "peu de dégâts physiques : un champion AD aiderait"
        : "";
  const theirAdvice =
    theirs.physical >= 3.5 ? "presque que de l'AD : l'armure sera rentable" : theirs.magic >= 3.5 ? "presque que de l'AP : la résistance magique sera rentable" : "";
  box.replaceChildren(side(ours, "TON ÉQUIPE", ourAdvice), side(theirs, "EN FACE", theirAdvice));
}

// Avant de verrouiller : les 10 champions qui battent le mieux ton adversaire (podium or, argent, bronze
// pour les 3 premiers), puis ceux qui vont le mieux avec ton partenaire.
const MEDALS = ["gold", "silver", "bronze"];
function renderHelp(runes) {
  const help = runes.help;
  $("help").hidden = !help;
  if (!help) return;
  const percent = (p) => `${decimal(p.winRate * 100)}\u00a0%`;
  const games = (n) => (n > 1 ? `${whole(n)} parties` : `${n} partie`);
  const tip = (p, place) =>
    `${place}. ${p.name} : ${percent(p)} de victoires contre ${help.opponent}${p.games ? ` (${games(p.games)})` : ""}`;
  const head = (title, aside) => el("div", "sub-head", [el("span", "kicker", title), el("span", "aside", aside)]);
  const counters = help.opponent && help.counters.length > 0;
  const blocks = [];
  if (counters) {
    const podium = help.counters.slice(0, 3).map((p, i) => {
      const card = el("div", `pod ${MEDALS[i]}`, [
        el("span", "place", i + 1),
        champIcon(p.championId, p.name),
        el("span", "pchamp", upper(p.name)),
        el("span", "pct", [decimal(p.winRate * 100), el("small", "", " %")]),
        p.games ? el("span", "pgames", games(p.games)) : null,
      ]);
      card.title = tip(p, i + 1);
      return card;
    });
    // Comme un vrai podium : le 2e à gauche, le 1er au milieu, le 3e à droite.
    if (podium.length > 1) podium.splice(0, 2, podium[1], podium[0]);
    const ranks = help.counters.slice(3).map((p, i) => {
      const row = el("div", "rrow", [
        el("span", "rank", i + 4),
        champIcon(p.championId, p.name),
        el("span", "rname", upper(p.name)),
        el("span", "rpct", percent(p)),
      ]);
      row.title = tip(p, i + 4);
      return row;
    });
    blocks.push(
      el("div", "counters", [
        head(`CONTRE ${upper(help.opponent)}`, "victoires contre lui"),
        el("div", "podium", podium),
        ranks.length ? el("div", "ranks", ranks) : null,
      ]),
    );
  }
  if (help.partner) {
    blocks.push(
      el("div", "duo", [
        head(`AVEC ${upper(help.partner)}`, "victoires en duo"),
        el(
          "div",
          "duo-list",
          help.synergies.map((p) =>
            el("div", "pick", [
              champIcon(p.championId, p.name),
              el("span", "pname", upper(p.name)),
              el("span", "tag", percent(p)),
            ]),
          ),
        ),
      ]),
    );
  }
  $("help-list").replaceChildren(...blocks);
  // Avec les contres au-dessus, les partenaires tiennent sur une ligne.
  $("help-list").classList.toggle("with-counters", counters);
  const empty = !help.counters.length && !help.synergies.length;
  $("help-pending").textContent = help.pending ? "Recherche sur OP.GG…" : empty ? "Pas de suggestion d'OP.GG ici." : "";
}

const CHECK =
  '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" aria-hidden="true"><path d="M5 12l5 5 9-10"></path></svg>';

function renderRunes(runes) {
  $("runes").hidden = false;
  let title;
  let trees = "";
  let rate = null;
  let games = "";
  let applied = "";
  let appliedClass = "applied span";
  if (!runes.champion) {
    title = "EN ATTENTE";
    trees = "Clique un champion pour voir ses runes ; verrouille-le pour les importer.";
  } else if (runes.pending) {
    const opponent = runes.enemies.find((e) => e.id === runes.opponentId);
    title = "RECHERCHE…";
    trees = `${runes.champion}${opponent ? ` contre ${opponent.name}` : ""} · OP.GG`;
  } else if (runes.error) {
    title = runes.champion;
    applied = runes.error;
    appliedClass += " error";
  } else {
    title = runes.keystone;
    trees = `${runes.primary} · ${runes.secondary}`;
    if (runes.games > 0) {
      rate = number((runes.wins / runes.games) * 100, 0);
      games = `${whole(runes.games)} parties`;
    }
    if (runes.preview) {
      applied = "Aperçu : verrouille ce champion pour les mettre dans ta page";
      appliedClass += " off";
    } else if (runes.pageApplied) {
      // Avec la liste des pages du duel, le duel se voit déjà : une ligne suffit.
      const duel = runes.matchup?.applied && (runes.pages ?? []).length < 2;
      applied = `Mises dans ta page sélectionnée${duel ? ` · duel contre ${runes.matchup.opponent}` : ""}`;
    } else {
      applied = runes.pageNote ?? "Import des runes coupé dans les réglages";
      appliedClass += " off";
    }
  }
  const normal = runes.champion && !runes.pending && !runes.error;
  setKeystone(normal ? runes.keystoneId : 0, title);
  $("runes-rate").replaceChildren(...(rate ? [rate, el("small", "", " %")] : []));
  // Les deux voies : leur icône devant leur nom (l'icône disparaît si le client ne la donne pas).
  const tree = (id, name) => {
    if (!id) return [name];
    const img = el("img", "tree-icon");
    img.alt = "";
    img.onerror = () => img.remove();
    img.src = iconUrl(`perk-${id}`);
    return [img, name];
  };
  $("runes-trees").replaceChildren(
    ...(normal ? [...tree(runes.primaryId, runes.primary), " · ", ...tree(runes.secondaryId, runes.secondary)] : [trees]),
  );
  $("runes-games").textContent = games;
  // Plusieurs pages proposées : leur liste remplace la rune clé, son % et ses voies (la page mise y est en bleu).
  const listed = renderPages(runes, normal);
  for (const id of ["rune-main", "runes-rate", "runes-trees", "runes-games"]) $(id).hidden = listed;
  renderForms(runes);
  const line = $("runes-applied");
  line.className = appliedClass;
  line.hidden = !applied;
  line.innerHTML = appliedClass === "applied span" ? CHECK : "";
  line.append(applied);
}

// Pages de runes proposées pour le duel : la plus jouée puis jusqu'à 2 autres qui changent au moins une rune,
// chacune avec son % de victoires à droite. Un clic en change : elle est mise dans ta page si ton champion est
// verrouillé. Une seule page sans duel (OP.GG n'en donne qu'une hors duel) : pas de liste, une note.
// Renvoie true si la liste est affichée.
function renderPages(runes, normal) {
  const box = $("rune-pages");
  const pages = normal ? (runes.pages ?? []) : [];
  box.hidden = pages.length < 2;
  const note = $("rune-pages-note");
  note.textContent = !normal || pages.length > 1 || !runes.laning
    ? ""
    : runes.matchup?.applied
      ? `Une seule page assez jouée contre ${runes.matchup.opponent}`
      : runes.matchup
        ? ""
        : "Autres pages : avec ton adversaire direct";
  note.hidden = !note.textContent;
  // Rien à refaire si les pages et celle choisie n'ont pas changé (les icônes ne sont pas rechargées).
  // (La note du client compte : page refusée, la liste revient sur celle qui est mise.)
  const key = `${pages.map((p) => `${p.perks.join(".")}:${p.games}:${p.wins}`).join("|")}#${runes.page}#${runes.pageNote ?? ""}`;
  if (box.dataset.key !== key) {
    box.dataset.key = key;
    box.replaceChildren(...(pages.length > 1 ? pages.map((page, i) => pageRow(page, i === runes.page)) : []));
  }
  return !box.hidden;
}

function pageRow(page, on) {
  const row = el("button", `rpage${on ? " on" : ""}`);
  row.type = "button";
  row.title = `${page.keystone} · ${page.primary} / ${page.secondary}`;
  // Les 4 runes principales, puis les 2 secondaires ; le nom de chacune au survol.
  const icons = el("span", "ricons");
  page.perks.slice(0, 6).forEach((id, i) => {
    if (i === 4) icons.append(el("span", "rsep"));
    const img = el("img", i === 0 ? "ricon keystone-rune" : "ricon");
    img.alt = "";
    img.title = page.runeNames[i] ?? "";
    setImage(img, iconUrl(`perk-${id}`));
    icons.append(img);
  });
  const rate = page.games > 0 ? number((page.wins / page.games) * 100, 1) : "–";
  row.append(
    icons,
    el("span", "rstat", [el("span", "rpct", [rate, el("small", "", " %")]), el("span", "rgames", `${whole(page.games)} parties`)]),
  );
  row.addEventListener("click", () => {
    if (row.classList.contains("on")) return;
    for (const other of row.parentNode.children) other.classList.toggle("on", other === row);
    invoke("set_rune_page", { perks: page.perks });
  });
  return row;
}

// Rune clé : son icône, avec son nom au survol ; le nom en texte tant que l'icône n'est pas là
// (et pendant l'attente ou la recherche).
function setKeystone(id, title) {
  const icon = $("keystone-icon");
  const text = $("keystone");
  text.textContent = title;
  icon.alt = icon.title = title;
  const url = id ? iconUrl(`perk-${id}`) : "";
  if (!url) {
    icon.hidden = true;
    text.hidden = false;
    delete icon.dataset.url;
    icon.removeAttribute("src");
  } else if (icon.dataset.url !== url && icon.dataset.url !== `${url}?retry`) {
    icon.hidden = true;
    text.hidden = false;
    icon.onload = () => {
      icon.hidden = false;
      text.hidden = true;
    };
    setImage(icon, url);
  }
}

// Kayn : sa forme, rouge ou bleue, décide de ses runes et de son build. Conseillée d'après l'équipe d'en face (les
// mêlées donnent les orbes rouges, les champions à distance les bleues) ; un clic la choisit, un reclic revient à
// la forme conseillée.
// « Kayn rouge » (titre du set d'objets), « forme bleue » (bloc TON BUILD).
const KAYN_FORMS = { red: "rouge", blue: "bleu" };
const FORMS = { red: "forme rouge", blue: "forme bleue" };
function renderForms(runes) {
  const box = $("forms");
  box.hidden = !runes.forms;
  if (!runes.forms) return;
  box.dataset.manual = runes.formManual ? runes.form : "";
  for (const button of box.querySelectorAll("button")) button.classList.toggle("on", button.dataset.form === runes.form);
  const { enemyMelee: melee, enemyRanged: ranged } = runes;
  const comp = `${melee} mêlée${melee > 1 ? "s" : ""} et ${ranged} à distance en face`;
  $("forms-note").textContent = runes.formManual
    ? "choisie · reclique pour la forme conseillée"
    : runes.form
      ? `conseillée : ${comp}`
      : melee + ranged
        ? `à choisir : ${comp}`
        : "à choisir, ou conseillée selon l'équipe d'en face";
}

// « Anneau de Doran, Potion de soin ×2 »
// Icônes du build de la sélection : objets (nombre dans le coin), entre eux une flèche (ordre d'achat) ou une
// barre (au choix) ; le nom au survol.
const itemIcons = (items, separator = "") =>
  el(
    "span",
    "bicons",
    items.flatMap((item, i) => [i && separator ? el("span", "bsep", separator) : null, buildIcon(item, "mid")].filter(Boolean)),
  );

// Sort d'invocateur ou compétence du champion : son icône, sa touche dans le coin (D, F, Q…), son nom au survol.
function keyIcon(url, key, name) {
  const box = el("span", "gb-icon mid", [smallIcon(url, "gb-img")]);
  if (key) box.append(el("span", "count tag", key));
  box.title = name;
  return box;
}

function renderBuild(runes) {
  const build = runes.build;
  $("build").hidden = false;
  $("build-empty").hidden = Boolean(build);
  $("build-empty").textContent = !runes.champion
    ? "Clique un champion pour voir son build."
    : runes.pending
      ? "Recherche sur OP.GG…"
      : "Pas de build trouvé pour ce champion.";
  if (!build) {
    $("build-list").replaceChildren();
    return;
  }
  // Sorts mis dans le client (sur D puis F), sinon ceux conseillés.
  const applied = runes.appliedSpells?.length > 0;
  const spellIds = applied ? runes.appliedSpells : build.spells;
  const spellNames = applied ? runes.spellsApplied : runes.spells;
  const spells = el(
    "span",
    "bicons",
    spellIds.map((id, i) => keyIcon(iconUrl(`spell-${id}`), applied ? ["D", "F"][i] : "", spellNames[i] ?? "")),
  );
  // Ordre de montée des compétences, avec leurs icônes.
  const abilities = (list) =>
    el(
      "span",
      "bicons",
      list.flatMap((key, i) => [
        i ? el("span", "bsep", ">") : null,
        keyIcon(iconUrl(`ability-${runes.championId}-${key.toLowerCase()}`), key, key),
      ].filter(Boolean)),
    );
  const form = runes.form ? ` ${KAYN_FORMS[runes.form]}` : "";
  // Le set d'objets importé, sur une ligne : son nom sans « LoL Companion · » (en entier au survol).
  const setName = `${runes.champion}${form}${versus(runes)}`;
  const setLine = el("span", "set-line", [`« ${setName} » `, el("span", "badge", "importé")]);
  setLine.title = `Set « LoL Companion · ${setName} » importé dans le client`;
  // La compétence prise à chaque niveau, sur une ligne (l'ultime en bleu).
  const levels = el(
    "span",
    "levels",
    build.skillOrder.map((key, i) => {
      const level = el("span", key === "R" ? "lv ult" : "lv", key);
      level.title = `Niveau ${i + 1} : ${key}`;
      return level;
    }),
  );
  const rows = [
    ["SORTS", spellIds.length ? [spells, applied ? el("span", "badge", "appliqués") : null].filter(Boolean) : "", runes.spellsNote],
    ["DÉPART", build.starter.length ? itemIcons(build.starter) : ""],
    ["CŒUR", build.core.length ? itemIcons(build.core, "→") : ""],
    ["BOTTES", build.boots.length ? itemIcons(build.boots) : ""],
    ["ENSUITE", build.options.length ? itemIcons(build.options, "/") : ""],
    ["MONTÉE", build.skillMax.length ? abilities(build.skillMax) : ""],
    ["NIVEAUX", build.skillOrder.length ? levels : ""],
    ["SET", runes.itemSetOk ? setLine : runes.itemSetError && el("span", "error-text", runes.itemSetError)],
  ].filter(([, value]) => (Array.isArray(value) ? value.length : value));
  $("build-list").replaceChildren(
    ...rows.map(([label, value, note]) =>
      el("div", "lrow", [
        el("span", "k", label),
        el("div", "", [...(Array.isArray(value) ? value : [value]), note && el("span", "note", note)]),
      ]),
    ),
  );
}
