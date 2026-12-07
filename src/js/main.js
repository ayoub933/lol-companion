// Ce qui relie les écrans : l'écran à afficher selon l'état envoyé par l'app (render), la taille de la
// fenêtre et le démarrage. Chargé en dernier : les autres fichiers ne font que déclarer.

"use strict";

// ---------- Écran affiché ----------

function render(state) {
  lastState = state;
  const found = state.clientFound;
  $("status-text").textContent = !found ? "CLIENT NON DÉTECTÉ" : (PHASES[state.phase] ?? upper(state.phase ?? "CLIENT CONNECTÉ"));
  $("status").className = `status ${!found ? "off" : state.game ? "game" : "on"}`;
  // Joueur ou champion cherché : à la place de l'écran du moment, quel qu'il soit. Un nouvel écran (sélection qui
  // commence, partie qui démarre ou se termine) le referme.
  const screen = screenOf(state);
  const searched = viewing ?? champView ?? roleView;
  if (searched && searched.from !== screen) leaveSearch(false);
  const fromRole = champView?.role?.meta.position;
  const [back, title] = fromRole ? [ROLE_TITLES[fromRole], "Revenir à la page du poste"] : BACK[screen];
  $("search-back").hidden = !viewing && !champView && !roleView;
  $("search-back-text").textContent = back;
  $("search-back").title = title;
  $("hint").hidden = found || Boolean(viewing || champView || roleView);

  $("update").hidden = !state.update;
  if (state.update && !$("update-button").disabled) {
    $("update-text").textContent = `Nouvelle version ${state.update} : installée toute seule hors sélection et hors partie`;
  }

  // Salon : seulement hors sélection et hors partie (la place y sert à autre chose). Celui d'un joueur cherché
  // s'affiche sur tous les écrans, même client fermé (OP.GG), sans tes LP ni tes stats.
  const lobby = !champView && !roleView && (Boolean(viewing) || (found && screen === "lobby"));
  // Partie qui vient de finir : sa page à la place de ton salon (js/end.js).
  const end = lobby && !viewing ? endGameOf(state) : null;
  if ((!lobby || end) && openGame) closeMatch();
  const shown = viewing
    ? { riotId: viewing.riotId, summonerLevel: viewing.level, profile: viewing.profile, searched: viewing, live: liveGameOf(viewing, state) }
    : state;
  renderPlayer(shown, lobby && !end);
  renderHistory(shown, lobby && !end);
  // Colonne de droite : tes LP et tes stats, ou la forme et les stats d'un joueur cherché.
  renderStats(viewing ? viewing.champions : (state.history?.champions ?? []), lobby && !end, !viewing);
  if (viewing) renderRankedForm(viewing, lobby);
  else renderLp(state.profile, lobby && !end && Boolean(state.profile));
  renderEnd(end, state.recording);
  renderSelection(viewing || champView || roleView ? null : state.runes);
  // App par-dessus le jeu (Ctrl+X) : les 10 joueurs en cartes à la place de l'écran de partie.
  const panel = panelOpen && !viewing && !champView && !roleView ? state.game : null;
  renderGame(viewing || champView || roleView || panel ? null : state.game);
  renderPanel(panel);
  renderChampion(champView?.page ?? null);
  renderRole(roleView, state);
  layout();
}

// ---------- Taille de la fenêtre ----------

// Taille standard de la fenêtre, comme le client LoL (celle de tauri.conf.json) : le tableau de bord est fait
// pour elle. Les tailles des fichiers css/ sont en pixels de cette fenêtre (avant mise à l'échelle).
const STANDARD = { width: 1280, height: 720 };
// En dessous, le texte deviendrait trop petit : les blocs passent en une seule colonne, qui défile.
const MIN_ZOOM = 0.8;
const ONE_COLUMN = 460;
const EDGE = 12;
// Échelle et hauteur déjà posées (voir layout).
let shownScale = "";

// Autre taille que la standard : le même tableau de bord, à l'échelle ; la place en plus (fenêtre plus large
// ou plus haute que 16:9) élargit ou allonge les blocs.
function layout() {
  const width = document.documentElement.clientWidth;
  const height = window.innerHeight;
  const view = !$("end-page").hidden
    ? "end"
    : !$("role-page").hidden
    ? "role"
    : !$("panel-board").hidden
    ? "panel"
    : !$("champ-hero").hidden
      ? "champion"
      : !$("player").hidden
        ? "lobby"
        : !$("duel-hero").hidden
          ? "selection"
          : !$("faceoff").hidden || !$("game-loading").hidden
            ? "game"
            : "";
  let zoom = Math.min(width / STANDARD.width, height / STANDARD.height, 2);
  const board = Boolean(view) && zoom >= MIN_ZOOM;
  if (!board) zoom = Math.min(1, Math.max(0.8, width / (ONE_COLUMN + 2 * EDGE)));
  // Appelée à chaque rendu (chaque seconde en partie) : on n'écrit que ce qui change, sans quoi la page serait
  // recalculée pour rien.
  const scale = `${zoom.toFixed(3)}|${(height / zoom).toFixed(1)}px`;
  if (shownScale !== scale) {
    shownScale = scale;
    document.body.style.zoom = zoom.toFixed(3);
    document.body.style.setProperty("--vh", `${(height / zoom).toFixed(1)}px`);
  }
  document.body.classList.toggle("board", board);
  document.documentElement.classList.toggle("board", board);
  if (document.body.dataset.view !== view) document.body.dataset.view = view;
  // Dans chaque colonne, le dernier bloc affiché va jusqu'en bas ; une colonne vide ne prend pas de place.
  for (const col of ["col-a", "col-b", "col-c"].map($)) {
    const shown = [...col.children].filter((child) => !child.hidden);
    col.classList.toggle("unused", !shown.length);
    for (const child of col.children) child.classList.toggle("grow", child === shown.at(-1));
  }
  fitBest();
}

// ---------- Démarrage ----------

window.addEventListener("DOMContentLoaded", async () => {
  setupSearch();
  setupRoles();
  layout();
  window.addEventListener("resize", layout);
  for (const button of $("forms").querySelectorAll("button")) {
    button.addEventListener("click", () => {
      const same = $("forms").dataset.manual === button.dataset.form;
      invoke("set_form", { form: same ? null : button.dataset.form });
    });
  }
  $("settings-button").addEventListener("click", toggleSettings);
  $("settings-close").addEventListener("click", toggleSettings);
  // Version de l'app (celle de tauri.conf.json), à côté du titre des réglages.
  window.__TAURI__.app
    .getVersion()
    .then((version) => ($("settings-title").textContent = `RÉGLAGES · v${version}`))
    .catch(() => {});
  $("match-close").addEventListener("click", closeMatch);
  $("ep-close").addEventListener("click", closeEnd);
  // Réglages ou détail d'une partie ouverts : un clic ailleurs dans l'app les referme, sans rien déclencher
  // d'autre (un clic sur le bouton des réglages les referme aussi).
  document.addEventListener(
    "click",
    (event) => {
      const settingsOpen = !$("settings").hidden && !$("settings").contains(event.target);
      const matchOpen = openGame && $("match").contains(event.target) === false;
      if (!settingsOpen && !matchOpen) return;
      event.stopPropagation();
      event.preventDefault();
      if (settingsOpen) $("settings").hidden = true;
      else closeMatch();
    },
    true,
  );
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    if (!$("settings").hidden) $("settings").hidden = true;
    else if (openGame) closeMatch();
    else if (!$("end-page").hidden) closeEnd();
    else if (roleView || champView?.role) goBack();
  });
  for (const input of settingInputs()) input.addEventListener("change", saveSettings);
  // Avant de verrouiller : tes meilleurs choix ou le duel du champion survolé.
  $("best-toggle").addEventListener("click", () => {
    duelChosen = !duelChosen;
    if (lastState?.runes) renderDuel(lastState.runes);
  });
  $("update-button").addEventListener("click", async () => {
    $("update-button").disabled = true;
    $("update-text").textContent = "Téléchargement de la mise à jour… l'app va redémarrer.";
    try {
      await invoke("install_update");
    } catch (error) {
      $("update-text").textContent = String(error);
      $("update-button").disabled = false;
    }
  });
  // D'abord écouter les mises à jour, puis récupérer l'état actuel.
  await listen("lol-state", (event) => render(event.payload));
  showSettings(await invoke("get_settings"));
  // Ctrl+X : l'app vient par-dessus le jeu (true) ou revient à sa place (false).
  await listen("panel", (event) => {
    panelOpen = Boolean(event.payload);
    if (lastState) render(lastState);
  });
  render(await invoke("get_state"));
});
