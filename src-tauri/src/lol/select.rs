//! Sélection des champions : runes, sorts et objets importés dans le client, ton équipe et les
//! adversaires, l'aperçu d'un champion survolé.

use super::*;

/// Début du nom de la page de runes que l'app remplace à chaque import, suivi de ton champion (« LOLC - Ahri »).
const RUNE_PAGE: &str = "LOLC - ";

/// Début du titre du set d'objets de l'app (« LoL Companion · Ahri ») ; aussi l'ancien nom de sa page de runes
/// (jusqu'à la 0.10.23), encore reconnue pour être remplacée plutôt que gardée en double.
const PAGE_NAME: &str = "LoL Companion";

/// Part minimale des parties à ton poste pour deviner qu'un champion adverse est ton adversaire direct.
const MIN_ROLE_RATE: f64 = 0.15;

/// Saut éclair.
const FLASH: i64 = 4;

/// Résultat de l'import (runes, build, set d'objets). `champion` vide = champion pas encore verrouillé.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RuneImport {
    pub champion: String,
    /// "top", "jungle", "mid", "adc" ou "support".
    pub position: String,
    /// true pendant la recherche sur OP.GG.
    pub pending: bool,
    /// Erreur sur les runes (le build peut quand même être là).
    pub error: Option<String>,
    pub keystone: String,
    pub primary: String,
    pub secondary: String,
    /// Numéros de la rune clé et des deux voies (pour leurs icônes) ; 0 si inconnus.
    pub keystone_id: i64,
    pub primary_id: i64,
    pub secondary_id: i64,
    pub games: u64,
    pub wins: u64,
    pub build: Option<opgg::Build>,
    /// Noms des sorts d'invocateur conseillés, dans la langue du client.
    pub spells: Vec<String>,
    /// true si le set d'objets est dans le client.
    pub item_set_ok: bool,
    pub item_set_error: Option<String>,
    /// Ton champion (pour son icône).
    pub champion_id: i64,
    /// true si le client attribue des postes : il y a un adversaire direct à trouver.
    pub laning: bool,
    /// Ton équipe, dans l'ordre des postes (haut → support).
    pub allies: Vec<Ally>,
    /// Champions adverses déjà verrouillés.
    pub enemies: Vec<Enemy>,
    /// Adversaire direct retenu, et s'il a été choisi d'un clic (sinon deviné).
    pub opponent_id: Option<i64>,
    pub opponent_manual: bool,
    /// Le duel selon OP.GG, une fois l'adversaire connu.
    pub matchup: Option<MatchupInfo>,
    /// true si la page de runes est dans le client (false : import coupé dans les réglages, ou refusé).
    pub page_applied: bool,
    /// Pourquoi la page de runes n'a pas été changée (tu as changé de page ou de runes depuis l'import).
    pub page_note: Option<String>,
    /// Sorts mis dans le client, sur D puis sur F (vide si l'app ne les a pas changés).
    pub spells_applied: Vec<String>,
    /// Leurs numéros (icônes, noms anglais).
    pub applied_spells: Vec<i64>,
    /// Pourquoi les sorts n'ont pas été changés.
    pub spells_note: Option<String>,
    /// Aide au choix, tant que ton champion n'est pas verrouillé.
    pub help: Option<PickHelp>,
    /// Bans conseillés, tant que ton ban n'est pas fait.
    pub bans: Option<BanHelp>,
    /// Ton bilan contre ton adversaire direct, d'après l'historique de l'app.
    pub duel_games: u64,
    pub duel_wins: u64,
    /// Skin choisi pour ton champion (numéro du client, ex. 103015) ; 0 si inconnu.
    pub skin_id: i64,
    /// true : champion seulement cliqué (pas verrouillé) ; ses runes et son build sont montrés, rien n'est importé.
    pub preview: bool,
    /// true : champion à deux formes (Kayn), à choisir.
    pub forms: bool,
    /// Sa forme retenue : "red", "blue" ; vide : pas encore choisie ni conseillée (build général, formes mélangées).
    pub form: String,
    /// true : forme choisie d'un clic (sinon conseillée d'après l'équipe d'en face).
    pub form_manual: bool,
    /// Champions de mêlée et à distance déjà choisis en face (ce qui donne les orbes rouges ou bleues).
    pub enemy_melee: usize,
    pub enemy_ranged: usize,
    /// Dégâts de ton équipe (champions choisis ou survolés) et de celle d'en face.
    pub ally_damage: TeamDamage,
    pub enemy_damage: TeamDamage,
    /// Pages de runes proposées : avec un duel, la plus jouée puis jusqu'à 2 autres qui changent au moins une
    /// rune ; sans duel, une seule (l'analyse générale d'OP.GG n'en donne qu'une). `page` : celle affichée (et
    /// importée), choisie d'un clic ou la première.
    pub pages: Vec<RunePage>,
    pub page: usize,
    /// Avant de verrouiller : tes champions à ton poste, classés pour cette partie (voir best_picks).
    pub best: Vec<BestPick>,
}

/// Une page de runes proposée.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RunePage {
    /// 4 runes principales, 2 secondaires, 3 fragments (numéros du client : icônes et import).
    pub perks: Vec<i64>,
    /// Noms des 4 runes principales et des 2 secondaires.
    pub rune_names: Vec<String>,
    pub keystone: String,
    pub primary: String,
    pub secondary: String,
    pub primary_id: i64,
    pub secondary_id: i64,
    pub games: u64,
    pub wins: u64,
}

impl RunePage {
    pub(crate) fn of(runes: &opgg::Runes) -> Self {
        Self {
            perks: runes.perks.clone(),
            rune_names: runes.rune_names.clone(),
            keystone: runes.keystone.clone(),
            primary: runes.primary_name.clone(),
            secondary: runes.secondary_name.clone(),
            primary_id: runes.primary_style,
            secondary_id: runes.sub_style,
            games: runes.games,
            wins: runes.wins,
        }
    }
}

impl RuneImport {
    /// Montre la page `index` des pages proposées (rune clé, voies, parties).
    fn show_page(&mut self, index: usize) {
        let Some(page) = self.pages.get(index).cloned() else {
            return;
        };
        self.page = index;
        self.keystone = page.keystone;
        self.primary = page.primary;
        self.secondary = page.secondary;
        self.keystone_id = page.perks.first().copied().unwrap_or(0);
        self.primary_id = page.primary_id;
        self.secondary_id = page.secondary_id;
        self.games = page.games;
        self.wins = page.wins;
    }
}

/// Dégâts d'une équipe en sélection, d'après la fiche de chaque champion dans le client : physiques ou magiques (un
/// champion aux dégâts mixtes compte pour moitié de chaque côté), et ses tanks.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TeamDamage {
    pub physical: f64,
    pub magic: f64,
    pub tanks: u32,
    /// Champions comptés.
    pub champions: u32,
}

impl TeamDamage {
    pub(super) fn of<'a>(champs: impl IntoIterator<Item = &'a opgg::Champ>) -> Self {
        let mut team = Self::default();
        for champ in champs {
            match champ.damage.as_str() {
                "kPhysical" => team.physical += 1.0,
                "kMagic" => team.magic += 1.0,
                "kMixed" => {
                    team.physical += 0.5;
                    team.magic += 0.5;
                }
                _ => {}
            }
            team.tanks += u32::from(champ.roles.iter().any(|r| r == "tank"));
            team.champions += 1;
        }
        team
    }
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Ally {
    /// 0 = pas encore choisi.
    pub champion_id: i64,
    pub name: String,
    /// Poste donné par le client : "top", "jungle", "middle", "bottom", "utility" ou "".
    pub position: String,
    /// false = champion seulement survolé, pas encore verrouillé.
    pub locked: bool,
    pub me: bool,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Enemy {
    pub id: i64,
    pub name: String,
    /// Poste deviné (au sens du client : "top", "jungle", "middle", "bottom", "utility") ; vide sans postes.
    pub position: String,
    /// Part de ses parties à ce poste sur OP.GG (0 à 1).
    pub position_rate: f64,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MatchupInfo {
    pub opponent: String,
    /// true si runes et build viennent de ce duel ; false = trop peu de parties, recommandations générales gardées.
    pub applied: bool,
    /// Parties et victoires de ton champion contre cet adversaire.
    pub games: u64,
    pub wins: u64,
    pub advantage: String,
    pub play_style: String,
    pub tip: String,
    pub error: Option<String>,
}

impl Tracker {
    /// En sélection : dès que ton champion est verrouillé, importe runes et build OP.GG,
    /// puis ceux du duel contre ton adversaire direct dès qu'il est connu.
    /// `picked_form` : forme de Kayn choisie d'un clic.
    pub(super) async fn champ_select_runes(&mut self, base: &str, password: &str, manual: Option<i64>, picked_form: Option<Form>) -> RuneImport {
        let session = self.get(&format!("{base}/lol-champ-select/v1/session"), Some(password)).await.unwrap_or(Value::Null);
        // Ce que le client dit de l'équipe d'en face.
        let their_team = session["theirTeam"].as_array().cloned().unwrap_or_default();
        let ids: Vec<&Value> = their_team.iter().map(|p| &p["championId"]).collect();
        let positions: Vec<&Value> = their_team.iter().map(|p| &p["assignedPosition"]).collect();
        self.log("adversaires", format!("[adversaires] champions {}, postes {}", json!(ids), json!(positions)));

        // Tes sorts, tant que l'app n'y a pas touché.
        if self.spells_set.is_none() {
            self.seen_spells = my_cell(&session).and_then(spells_of).or(self.seen_spells);
        }

        // Ton poste (attribué par le client) et le mode de jeu.
        let assigned = my_cell(&session)
            .and_then(|p| p["assignedPosition"].as_str())
            .unwrap_or_default()
            .to_string();
        let flow = self.get(&format!("{base}/lol-gameflow/v1/session"), Some(password)).await.unwrap_or(Value::Null);
        let queue = &flow["gameData"]["queue"];
        let mode = game_mode(queue);
        let position = lane(&assigned, mode);
        // Carte de la partie (11 = Faille de l'invocateur, 12 = Abîme hurlant), pour le set d'objets.
        let map_id = flow["map"]["id"].as_i64().unwrap_or(0);

        // Les deux équipes, affichées dès le début de la sélection.
        let allies = self.allies(base, password, &session).await;
        let mut enemies: Vec<opgg::Champ> = Vec::new();
        for id in their_team.iter().filter_map(|p| p["championId"].as_i64()).filter(|id| *id > 0) {
            enemies.push(self.champ(base, password, id).await);
        }
        // Postes adverses et adversaire direct : seulement quand le client attribue des postes (classée, normale
        // avec postes...).
        let laning = !assigned.is_empty() && !position.is_empty();
        let chosen = manual.and_then(|id| enemies.iter().find(|e| e.id == id)).cloned();
        let (lanes, guessed) = if laning {
            self.enemy_roles(&enemies, position, mode, chosen.as_ref().map(|c| c.id)).await
        } else {
            (Vec::new(), None)
        };
        let (opponent, opponent_manual) = match chosen {
            _ if !laning => (None, false),
            Some(chosen) => (Some(chosen), true),
            None => (guessed, false),
        };

        let current = self.get(&format!("{base}/lol-champ-select/v1/current-champion"), Some(password)).await;
        let champion_id = locked_champion(current.as_ref(), &session);
        // Champion cliqué dans la grille, pas encore verrouillé : on montre ses runes et son build.
        let hovered = allies.iter().find(|a| a.me && !a.locked).map(|a| a.champion_id).filter(|id| *id > 0);
        let shown = if champion_id > 0 { champion_id } else { hovered.unwrap_or(0) };
        // Kayn : sa forme choisie d'un clic, sinon conseillée d'après l'équipe d'en face (les mêlées donnent les
        // orbes rouges, les champions à distance les bleues).
        let ranged = enemies.iter().filter(|e| e.ranged).count();
        let melee = enemies.len() - ranged;
        let suggested = match melee.cmp(&ranged) {
            std::cmp::Ordering::Greater => Some(Form::Red),
            std::cmp::Ordering::Less => Some(Form::Blue),
            std::cmp::Ordering::Equal => None,
        };
        let forms = shown == KAYN;
        let form = if forms { picked_form.or(suggested) } else { None };
        let mut result = if champion_id <= 0 {
            self.log("runes", format!(
                "[runes] en attente du verrouillage (current-champion = {}, session lue = {}, survolé = {})",
                current.map(|v| v.to_string()).unwrap_or_else(|| "erreur/404".into()),
                !session.is_null(),
                hovered.unwrap_or(0)
            ));
            match hovered {
                Some(id) => self.preview(base, password, id, position, mode, opponent.as_ref(), form).await,
                None => RuneImport::default(),
            }
        } else {
            self.log("runes", format!(
                "[runes] champion {champion_id}, poste client \"{assigned}\", file {}/{}, carte {map_id} -> OP.GG poste \"{position}\", mode \"{mode}\"",
                queue["id"], queue["gameMode"]
            ));
            self.locked_import(base, password, champion_id, position, mode, map_id, opponent.as_ref(), form).await
        };
        if let Some(wanted) = self.picked_page.clone() {
            self.pick_page(base, password, &mut result, &wanted).await;
        }

        if laning && champion_id <= 0 {
            // Pas encore verrouillé : qui battrait ton adversaire, qui irait bien avec ton partenaire.
            let partner = partner_position(position).and_then(|(client_position, opgg_position)| {
                let ally = allies.iter().find(|a| !a.me && a.position == client_position && a.champion_id > 0)?;
                Some((ally.champion_id, opgg_position))
            });
            let taken = taken_champions(&session, &enemies);
            result.help = self.pick_help(base, password, position, mode, opponent.as_ref(), partner, &taken).await;
            result.best = self.best_picks(base, password, position, opponent.as_ref(), &taken).await;
        }
        // Phase des bans : qui bannir, tant que ton ban n'est pas fait.
        if laning && my_ban_pending(&session) {
            let mut avoid = taken_champions(&session, &enemies);
            avoid.extend(allies.iter().map(|a| a.champion_id).filter(|id| *id > 0));
            let mine = (shown > 0).then_some(shown);
            result.bans = Some(self.ban_help(base, password, mine, position, mode, &avoid).await);
        }
        // Ton bilan dans ce duel, pour le champion verrouillé ou cliqué.
        if let Some(id) = opponent.as_ref().map(|o| o.id).filter(|_| shown > 0) {
            (result.duel_games, result.duel_wins) = self.history.versus(self.puuid.as_deref(), shown, id);
        }
        if champion_id > 0 {
            self.last_pick = Some((champion_id, position.to_string(), opponent.as_ref().map(|o| o.id), form));
        }
        result.forms = forms;
        result.form = form.map_or("", Form::name).to_string();
        result.form_manual = forms && picked_form.is_some();
        (result.enemy_melee, result.enemy_ranged) = (melee, ranged);
        // Dégâts des deux équipes (les tiens survolés compris : on voit l'effet d'un choix avant de le verrouiller).
        let mut ally_champs = Vec::new();
        for ally in allies.iter().filter(|a| a.champion_id > 0) {
            ally_champs.push(self.champ(base, password, ally.champion_id).await);
        }
        result.ally_damage = TeamDamage::of(&ally_champs);
        result.enemy_damage = TeamDamage::of(&enemies);
        result.laning = laning;
        result.skin_id = my_cell(&session).and_then(|p| p["selectedSkinId"].as_i64()).unwrap_or(0);
        result.allies = allies;
        result.enemies = enemies
            .iter()
            .map(|e| {
                let lane = lanes.iter().find(|(id, _, _)| *id == e.id);
                Enemy {
                    id: e.id,
                    name: e.name.clone(),
                    position: lane.map_or("", |(_, lane, _)| client_lane(lane)).to_string(),
                    position_rate: lane.map_or(0.0, |(_, _, rate)| *rate),
                }
            })
            .collect();
        result.opponent_id = opponent.map(|o| o.id);
        result.opponent_manual = opponent_manual;
        result
    }

    /// Page de runes choisie d'un clic parmi les pages proposées : montrée, et mise dans le client si ton champion
    /// est verrouillé (même si tu avais changé ta page depuis l'import : c'est ton choix). L'import (ou l'aperçu)
    /// gardé en mémoire la retient pour les tours suivants.
    async fn pick_page(&mut self, base: &str, password: &str, result: &mut RuneImport, wanted: &[i64]) {
        let Some(index) = result.pages.iter().position(|p| p.perks == wanted) else {
            return;
        };
        if index == result.page || result.pending || result.error.is_some() {
            return;
        }
        let mut shown = Some(index);
        if !result.preview && self.settings.import_runes {
            if self.page_tried.as_deref() == Some(wanted) {
                return;
            }
            self.page_tried = Some(wanted.to_vec());
            let page = result.pages[index].clone();
            match self.apply_page(base, password, &page, &result.champion, true).await {
                Ok(_) => {
                    eprintln!("[runes] page choisie : {} ({} / {}), {} parties", page.keystone, page.primary, page.secondary, page.games);
                    result.page_applied = true;
                    result.page_note = None;
                }
                Err(e) => {
                    eprintln!("[runes] page choisie refusée : {e}");
                    result.page_note = Some(e);
                    shown = None;
                }
            }
        }
        if let Some(index) = shown {
            result.show_page(index);
        }
        // Gardée pour les tours suivants (l'import n'est pas refait).
        for (_, kept) in self.rune_import.iter_mut().chain(self.rune_preview.iter_mut()) {
            if kept.champion_id == result.champion_id && kept.pages == result.pages {
                if let Some(index) = shown {
                    kept.show_page(index);
                }
                kept.page_applied = result.page_applied;
                kept.page_note.clone_from(&result.page_note);
            }
        }
    }

    /// Ton champion est verrouillé : import des runes et du build (une fois par champion, poste, mode et adversaire).
    #[allow(clippy::too_many_arguments)]
    async fn locked_import(
        &mut self,
        base: &str,
        password: &str,
        champion_id: i64,
        position: &str,
        mode: &str,
        map_id: i64,
        opponent: Option<&opgg::Champ>,
        form: Option<Form>,
    ) -> RuneImport {
        let me = self.champ(base, password, champion_id).await;
        let key: ImportKey = (champion_id, position.to_string(), mode.to_string(), opponent.as_ref().map(|o| o.id), form);
        match self.rune_import.clone() {
            // Déjà fait pour ce champion, ce poste, ce mode et cet adversaire.
            Some((done, result)) if done == key && !result.pending => result,
            // Recherche annoncée au tour précédent, ou déjà faite pour l'aperçu : on importe maintenant.
            Some((done, _)) if done == key => {
                let result = self.import(base, password, &me, position, mode, map_id, opponent, form, true).await;
                self.rune_import = Some((key, result.clone()));
                result
            }
            _ if self.rune_preview.as_ref().is_some_and(|(seen, r)| *seen == key && !r.pending) => {
                let result = self.import(base, password, &me, position, mode, map_id, opponent, form, true).await;
                self.rune_import = Some((key, result.clone()));
                result
            }
            // Nouveau champion ou nouvel adversaire : « Recherche… » d'abord, l'import suit au tour suivant.
            // Pour le même champion, on garde l'affichage précédent en attendant.
            previous => {
                let mut pending = previous.map(|(_, r)| r).filter(|r| r.champion_id == champion_id).unwrap_or_default();
                pending.champion = me.name.clone();
                pending.champion_id = champion_id;
                pending.position = position.to_string();
                pending.pending = true;
                pending.matchup = None;
                self.rune_import = Some((key, pending.clone()));
                pending
            }
        }
    }

    /// Champion cliqué mais pas verrouillé : ses runes, son build et le duel, sans rien importer. Même rythme que
    /// l'import : « Recherche… » d'abord, OP.GG au tour suivant (une fois par champion, poste, mode et adversaire).
    #[allow(clippy::too_many_arguments)]
    async fn preview(
        &mut self,
        base: &str,
        password: &str,
        champion_id: i64,
        position: &str,
        mode: &str,
        opponent: Option<&opgg::Champ>,
        form: Option<Form>,
    ) -> RuneImport {
        let me = self.champ(base, password, champion_id).await;
        let key: ImportKey = (champion_id, position.to_string(), mode.to_string(), opponent.map(|o| o.id), form);
        match self.rune_preview.clone() {
            Some((done, result)) if done == key && !result.pending => result,
            Some((done, _)) if done == key => {
                let result = self.import(base, password, &me, position, mode, 0, opponent, form, false).await;
                self.rune_preview = Some((key, result.clone()));
                result
            }
            _ => {
                let pending = RuneImport {
                    champion: me.name.clone(),
                    champion_id,
                    position: position.to_string(),
                    pending: true,
                    preview: true,
                    ..Default::default()
                };
                self.rune_preview = Some((key, pending.clone()));
                pending
            }
        }
    }

    /// Ton équipe : champion verrouillé ou seulement survolé, dans l'ordre des postes.
    pub(super) async fn allies(&mut self, base: &str, password: &str, session: &Value) -> Vec<Ally> {
        let picks: Vec<&Value> = session["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .filter(|a| a["type"] == "pick")
            .collect();
        let mut allies = Vec::new();
        for p in session["myTeam"].as_array().into_iter().flatten() {
            let picked = p["championId"].as_i64().unwrap_or(0);
            let intent = p["championPickIntent"].as_i64().unwrap_or(0);
            let id = if picked > 0 { picked } else { intent.max(0) };
            // Verrouillé : son action « choix » est terminée (sans actions de choix, comme en ARAM : champion attribué).
            let locked = id > 0
                && if picks.is_empty() {
                    picked > 0
                } else {
                    picks.iter().any(|a| a["actorCellId"] == p["cellId"] && a["completed"] == true)
                };
            let name = if id > 0 { self.champ(base, password, id).await.name } else { String::new() };
            allies.push(Ally {
                champion_id: id,
                name,
                position: p["assignedPosition"].as_str().unwrap_or_default().to_string(),
                locked,
                me: p["cellId"] == session["localPlayerCellId"],
            });
        }
        let lane_order = |ally: &Ally| {
            ["top", "jungle", "middle", "bottom", "utility"].iter().position(|l| *l == ally.position).unwrap_or(5)
        };
        allies.sort_by_key(lane_order);
        allies
    }

    /// Poste de chaque adversaire, et ton adversaire direct deviné. Postes : la répartition la plus probable d'après
    /// la part des parties de chaque champion à chaque poste sur OP.GG, deux jamais au même poste ; l'adversaire
    /// choisi d'un clic (`chosen`) est à ton poste. Adversaire deviné : celui placé à ton poste, s'il y joue au moins
    /// 15 % de ses parties (ou dès que les 5 sont connus). Une seule question à OP.GG par tour, pour que l'interface
    /// reste réactive.
    async fn enemy_roles(
        &mut self,
        enemies: &[opgg::Champ],
        position: &str,
        mode: &str,
        chosen: Option<i64>,
    ) -> (Vec<(i64, &'static str, f64)>, Option<opgg::Champ>) {
        if let Some(enemy) = enemies.iter().find(|e| !self.roles.contains_key(&e.id)).cloned() {
            let shares = match self.opgg.positions(&enemy, position, mode).await {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("[postes] postes de {} introuvables : {e}", enemy.name);
                    Vec::new()
                }
            };
            let text: Vec<String> = shares.iter().map(|(p, rate)| format!("{p} {:.0} %", rate * 100.0)).collect();
            eprintln!("[postes] {} : {}", enemy.name, text.join(", "));
            self.roles.insert(enemy.id, shares);
        }
        // Seulement ceux dont OP.GG a donné les postes (et celui choisi d'un clic) : les autres attendent sans poste,
        // pour que les adversaires ne changent pas de place à chaque réponse.
        let known = |e: &&opgg::Champ| Some(e.id) == chosen || self.roles.get(&e.id).is_some_and(|shares| !shares.is_empty());
        let ids: Vec<i64> = enemies.iter().filter(known).map(|e| e.id).collect();
        let lanes = assign_roles(&ids, &self.roles, chosen.map(|id| (id, position)));
        let name = |id: i64| enemies.iter().find(|e| e.id == id).map_or("?", |e| e.name.as_str());
        let text: Vec<String> = lanes.iter().map(|(id, lane, _)| format!("{} {lane}", name(*id))).collect();
        self.log("postes", format!("[postes] en face : {}", text.join(", ")));
        let complete = enemies.len() == POSITIONS.len() && enemies.iter().all(|e| self.roles.contains_key(&e.id));
        let guessed = lanes
            .iter()
            .find(|(_, lane, rate)| *lane == position && (*rate >= MIN_ROLE_RATE || complete))
            .and_then(|(id, _, _)| enemies.iter().find(|e| e.id == *id).cloned());
        (lanes, guessed)
    }

    /// Runes, build et set d'objets : ceux du duel si l'adversaire est connu (et les parties assez nombreuses),
    /// sinon les recommandations générales du champion. `form` (Kayn) : ceux de sa forme, pris dans le duel, sinon
    /// dans son duel contre Lee Sin (l'analyse générale d'OP.GG mélange les deux formes).
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn import(
        &mut self,
        base: &str,
        password: &str,
        me: &opgg::Champ,
        position: &str,
        mode: &str,
        map_id: i64,
        opponent: Option<&opgg::Champ>,
        form: Option<Form>,
        apply: bool,
    ) -> RuneImport {
        let mut result = RuneImport {
            champion: me.name.clone(),
            champion_id: me.id,
            position: position.to_string(),
            preview: !apply,
            ..Default::default()
        };
        let mut chosen = match self.analysis(me, position, mode).await {
            Ok(a) => a,
            Err(e) => {
                eprintln!("[runes] échec : {e}");
                result.error = Some(e);
                return result;
            }
        };
        let mut versus = String::new();
        let mut pages: Vec<opgg::Runes> = Vec::new();
        if let Some(opponent) = opponent {
            let mut info = MatchupInfo { opponent: opponent.name.clone(), ..Default::default() };
            match self.matchup(me, opponent, position, form).await {
                Ok(m) => {
                    info.applied = m.analysis.runes.games >= MIN_MATCHUP_GAMES;
                    eprintln!(
                        "[duel] {} vs {} : page la plus jouée sur {} parties{}",
                        me.name,
                        opponent.name,
                        m.analysis.runes.games,
                        if info.applied { "" } else { " (trop peu : runes générales gardées)" }
                    );
                    info.games = m.games;
                    info.wins = m.wins;
                    info.advantage = m.advantage;
                    info.play_style = m.play_style;
                    info.tip = m.tip;
                    if info.applied {
                        chosen = m.analysis;
                        pages = m.pages;
                        versus = format!(" vs {}", opponent.name);
                    }
                }
                Err(e) => {
                    eprintln!("[duel] échec : {e}");
                    info.error = Some(e);
                }
            }
            result.matchup = Some(info);
        }
        // Kayn sans duel utilisable : sa forme d'après son duel contre Lee Sin.
        if let Some(form) = form.filter(|_| versus.is_empty()) {
            let reference = self.champ(base, password, LEE_SIN).await;
            match self.matchup(me, &reference, position, Some(form)).await {
                Ok(m) if m.analysis.runes.games > 0 && !m.analysis.build.is_empty() => {
                    eprintln!("[forme] {} {} : page {} ({} parties contre Lee Sin)", me.name, form.name(), m.analysis.runes.keystone, m.analysis.runes.games);
                    chosen = m.analysis;
                    pages = m.pages;
                }
                Ok(_) => eprintln!("[forme] {} {} : rien contre Lee Sin, runes générales gardées", me.name, form.name()),
                Err(e) => eprintln!("[forme] duel de référence introuvable : {e}"),
            }
        }

        // Runes affichées dans tous les cas ; mises dans le client seulement si l'import est activé. La page
        // choisie d'un clic si elle fait partie des pages proposées, sinon la première.
        if pages.is_empty() {
            pages.push(chosen.runes.clone());
        }
        result.pages = pages.iter().map(RunePage::of).collect();
        let wanted = self.picked_page.as_ref().and_then(|perks| result.pages.iter().position(|p| p.perks == *perks));
        result.show_page(wanted.unwrap_or(0));
        let page = result.pages[result.page].clone();
        if apply && self.settings.import_runes {
            match self.apply_page(base, password, &page, &me.name, false).await {
                Ok(true) => {
                    eprintln!("[runes] page appliquée{versus} : {} ({} / {}), {} parties", page.keystone, page.primary, page.secondary, page.games);
                    result.page_applied = true;
                }
                Ok(false) => {
                    eprintln!("[runes] page gardée : tu as changé de page ou de runes");
                    result.page_note = Some("Ta page gardée : tu as changé de page ou de runes".to_string());
                }
                Err(e) => {
                    eprintln!("[runes] échec : {e}");
                    result.error = Some(e);
                }
            }
        }

        // Le build s'affiche et part dans le client même si la page de runes a été refusée.
        let build = with_atlas(chosen.build, position);
        if !build.is_empty() {
            result.spells = self.spell_names(base, password, &build.spells).await;
            if apply && self.settings.import_spells {
                match self.apply_spells(base, password, &build.spells).await {
                    Ok(spells) => {
                        result.spells_applied = self.spell_names(base, password, &spells).await;
                        result.applied_spells = spells.to_vec();
                    }
                    Err(note) => {
                        eprintln!("[sorts] {note}");
                        result.spells_note = Some(note);
                    }
                }
            }
            if apply && self.settings.import_item_set {
                // « LoL Companion · Kayn rouge vs Lee Sin » : la forme de Kayn dans le titre.
                let form = match form {
                    Some(Form::Red) => " rouge",
                    Some(Form::Blue) => " bleu",
                    None => "",
                };
                let title = format!("{PAGE_NAME} · {}{form}{versus}", me.name);
                match self.apply_item_set(base, password, me.id, &title, map_id, &build).await {
                    Ok(()) => {
                        eprintln!("[objets] set « {title} » importé");
                        result.item_set_ok = true;
                    }
                    Err(e) => {
                        eprintln!("[objets] échec : {e}");
                        result.item_set_error = Some(e);
                    }
                }
            }
            result.build = Some(build);
        }
        result
    }

    /// Met les sorts conseillés sur D et F, le Saut éclair sur la touche choisie dans les réglages.
    /// Si tes sorts ont changé depuis le dernier envoi de l'app, c'est toi : on n'y touche plus.
    async fn apply_spells(&mut self, base: &str, password: &str, wanted: &[i64]) -> Result<[i64; 2], String> {
        let &[a, b] = wanted else {
            return Err("Sorts OP.GG incomplets : tes sorts n'ont pas été changés.".to_string());
        };
        let session = self.get(&format!("{base}/lol-champ-select/v1/session"), Some(password)).await.unwrap_or(Value::Null);
        let cell = my_cell(&session).ok_or("Sélection illisible : tes sorts n'ont pas été changés.")?;
        // Sorts du moment ; si le client les donne mal à cet instant, ceux lus juste avant (jamais au hasard).
        let current = spells_of(cell)
            .or(self.seen_spells)
            .ok_or("Sorts illisibles dans la sélection : tes sorts n'ont pas été changés.")?;
        if self.spells_set.is_some_and(|set| set != current) {
            return Err("Sorts gardés : tu les as changés à la main.".to_string());
        }
        let flash_key = self.settings.flash_key.clone();
        let spells = spell_slots([a, b], current, &flash_key);
        eprintln!(
            "[sorts] avant D = {}, F = {} ; après D = {}, F = {} (Saut éclair : {flash_key})",
            current[0], current[1], spells[0], spells[1]
        );
        if spells != current {
            let body = json!({ "spell1Id": spells[0], "spell2Id": spells[1] });
            let url = format!("{base}/lol-champ-select/v1/session/my-selection");
            self.send(Method::PATCH, &url, Some(password), Some(&body))
                .await
                .map_err(|e| format!("Le client a refusé les sorts ({e})."))?;
        }
        self.spells_set = Some(spells);
        Ok(spells)
    }

    /// Écrit le set d'objets « LoL Companion · … » à la place de l'ancien : le seul de l'app,
    /// ou celui de ce champion si les réglages demandent un set par champion.
    /// Le client n'accepte que la liste complète des sets du compte : on la relit juste avant,
    /// on garde tels quels tous les autres sets, et on n'écrit rien si la liste est illisible.
    async fn apply_item_set(
        &self,
        base: &str,
        password: &str,
        champion_id: i64,
        title: &str,
        map_id: i64,
        build: &opgg::Build,
    ) -> Result<(), String> {
        let me = self.get(&format!("{base}/lol-summoner/v1/current-summoner"), Some(password)).await;
        let Some(summoner_id) = me.as_ref().and_then(|m| m["summonerId"].as_u64()) else {
            return Err("Compte introuvable : set d'objets non importé.".to_string());
        };
        let url = format!("{base}/lol-item-sets/v1/item-sets/{summoner_id}/sets");
        let unreadable = |detail: String| format!("Liste de tes sets d'objets illisible ({detail}) : rien n'a été modifié.");
        let mut list = self.send(Method::GET, &url, Some(password), None).await.map_err(unreadable)?;
        let Some(sets) = list["itemSets"].as_array().cloned() else {
            return Err(unreadable("format inattendu".to_string()));
        };

        let per_champion = self.settings.item_set_per_champion;
        let is_ours = |set: &Value| {
            set["title"].as_str().is_some_and(|t| t.starts_with(PAGE_NAME))
                && (!per_champion || set["associatedChampions"] == json!([champion_id]))
        };
        let theirs: Vec<Value> = sets.iter().filter(|s| !is_ours(s)).map(|s| s["uid"].clone()).collect();
        let mut mine = Some(item_set(champion_id, title, map_id, build));
        let mut updated: Vec<Value> = Vec::new();
        for set in sets {
            if !is_ours(&set) {
                updated.push(set);
            } else if let Some(mut new_set) = mine.take() {
                // Ancien set de l'app : remplacé à la même place, avec le même identifiant.
                for key in ["uid", "sortrank"] {
                    if !set[key].is_null() {
                        new_set[key] = set[key].clone();
                    }
                }
                updated.push(new_set);
            } // Sinon c'est un doublon de l'app : retiré.
        }
        updated.extend(mine);
        list["itemSets"] = Value::Array(updated);

        self.send(Method::PUT, &url, Some(password), Some(&list))
            .await
            .map_err(|e| format!("Le client a refusé le set d'objets ({e})."))?;

        // Vérification : tous tes sets doivent toujours être là.
        let after = self.get(&url, Some(password)).await.unwrap_or(Value::Null);
        let Some(after_sets) = after["itemSets"].as_array() else {
            eprintln!("[objets] vérification impossible : liste relue illisible");
            return Ok(());
        };
        let missing = theirs.iter().filter(|uid| !after_sets.iter().any(|s| s["uid"] == **uid)).count();
        if missing > 0 {
            let which = if missing == 1 {
                "un de tes sets d'objets n'apparaît plus".to_string()
            } else {
                format!("{missing} de tes sets d'objets n'apparaissent plus")
            };
            return Err(format!("Set importé, mais {which} : vérifie ta Collection > Objets."));
        }
        Ok(())
    }

    /// Remplace la page « LOLC - <champion> » (ou en crée une) et la rend active.
    /// Met les runes dans ta page de runes sélectionnée, renommée « LOLC - <champion> ». Le client ne laisse pas
    /// modifier une page : elle est supprimée puis recréée à sa place (si la recréation échoue, l'ancienne est
    /// remise). Page sélectionnée par défaut (qui ne se supprime pas) : une page « LOLC - … » à part.
    /// Ok(false) : tu as changé de page ou de runes depuis l'import précédent, l'app n'y touche plus.
    /// `force` : page choisie d'un clic, mise même si tu avais changé ta page depuis l'import.
    async fn apply_page(&mut self, base: &str, password: &str, runes: &RunePage, champion: &str, force: bool) -> Result<bool, String> {
        let pages_url = format!("{base}/lol-perks/v1/pages");
        let current = self.get(&format!("{base}/lol-perks/v1/currentpage"), Some(password)).await;
        let current_id = current.as_ref().and_then(|p| p["id"].as_i64());
        if let Some((id, perks)) = self.page_set.as_ref().filter(|_| !force) {
            let unchanged = current_id == Some(*id) && current.as_ref().is_some_and(|p| sorted_perks(p) == sorted(perks));
            if !unchanged {
                return Ok(false);
            }
        }
        // La page à remplacer : la tienne si elle peut l'être, sinon l'ancienne page de l'app (« LOLC - … », ou
        // « LoL Companion » d'avant). Page choisie d'un clic : celle que l'app a mise, jamais une des tiennes que tu
        // aurais sélectionnée depuis.
        let ours = self.page_set.as_ref().map(|(id, _)| *id).filter(|_| force);
        let mine = current.filter(|p| p["isDeletable"] == true && current_id.is_some() && ours.is_none_or(|id| current_id == Some(id)));
        let target = match &mine {
            Some(page) => Some(page.clone()),
            None => {
                let pages = self.get(&pages_url, Some(password)).await.unwrap_or(Value::Null);
                let list = pages.as_array().cloned().unwrap_or_default();
                let ours_by_name = |name: &str| name.starts_with(RUNE_PAGE) || name == PAGE_NAME;
                let named = |p: &&Value| p["name"].as_str().is_some_and(ours_by_name) && p["isDeletable"] == true;
                let set = list.iter().find(|p| ours.is_some_and(|id| p["id"] == id) && p["isDeletable"] == true);
                set.or_else(|| list.iter().find(named)).cloned()
            }
        };
        if let Some(id) = target.as_ref().and_then(|p| p["id"].as_i64()) {
            let _ = self.send(Method::DELETE, &format!("{pages_url}/{id}"), Some(password), None).await;
        }
        let page = json!({
            "name": format!("{RUNE_PAGE}{champion}"),
            "primaryStyleId": runes.primary_id,
            "subStyleId": runes.secondary_id,
            "selectedPerkIds": runes.perks,
            "current": true,
        });
        match self.send(Method::POST, &pages_url, Some(password), Some(&page)).await {
            Ok(created) => {
                let id = match created["id"].as_i64() {
                    Some(id) => Some(id),
                    None => self.get(&format!("{base}/lol-perks/v1/currentpage"), Some(password)).await.and_then(|p| p["id"].as_i64()),
                };
                self.page_set = id.map(|id| (id, runes.perks.clone()));
                Ok(true)
            }
            Err(e) => {
                // Ta page a été supprimée mais pas remplacée : on la remet telle qu'elle était.
                if let Some(old) = &mine {
                    let restored = json!({
                        "name": old["name"],
                        "primaryStyleId": old["primaryStyleId"],
                        "subStyleId": old["subStyleId"],
                        "selectedPerkIds": old["selectedPerkIds"],
                        "current": true,
                    });
                    if let Err(e) = self.send(Method::POST, &pages_url, Some(password), Some(&restored)).await {
                        eprintln!("[runes] ta page « {} » n'a pas pu être remise ({e})", old["name"].as_str().unwrap_or("?"));
                    }
                }
                Err(if mine.is_some() {
                    format!("Le client a refusé la page ({e}) : ta page sélectionnée est restée telle quelle.")
                } else {
                    format!("Le client a refusé la page ({e}). Si toutes tes pages sont prises, sélectionne une des tiennes : l'app écrira dedans.")
                })
            }
        }
    }
}

/// Ta case dans l'équipe, pendant la sélection.
fn my_cell(session: &Value) -> Option<&Value> {
    session["myTeam"]
        .as_array()?
        .iter()
        .find(|p| p["cellId"] == session["localPlayerCellId"])
}

/// Runes d'une page de runes, triées : pour voir si elle a changé, quel que soit l'ordre donné par le client.
fn sorted_perks(page: &Value) -> Vec<i64> {
    let perks: Vec<i64> = page["selectedPerkIds"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    sorted(&perks)
}

pub(super) fn sorted(ids: &[i64]) -> Vec<i64> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids
}

/// Sorts d'un joueur de la sélection : [D, F] ; None si le client ne donne pas deux sorts valables.
fn spells_of(cell: &Value) -> Option<[i64; 2]> {
    let spell = |key: &str| cell[key].as_i64().filter(|id| *id > 0);
    Some([spell("spell1Id")?, spell("spell2Id")?])
}

/// Champion verrouillé : d'après le client, sinon d'après ton action « choix » terminée,
/// sinon (ARAM, sans choix) le champion qui t'est attribué. 0 = pas encore.
fn locked_champion(current: Option<&Value>, session: &Value) -> i64 {
    if let Some(id) = current.and_then(Value::as_i64).filter(|id| *id > 0) {
        return id;
    }
    let me = &session["localPlayerCellId"];
    let my_picks: Vec<&Value> = session["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|a| a["actorCellId"] == *me && a["type"] == "pick")
        .collect();
    if let Some(id) = my_picks
        .iter()
        .find(|a| a["completed"] == true)
        .and_then(|a| a["championId"].as_i64())
        .filter(|id| *id > 0)
    {
        return id;
    }
    if my_picks.is_empty() {
        return my_cell(session).and_then(|p| p["championId"].as_i64()).unwrap_or(0);
    }
    0
}

/// Ton ban n'est pas encore fait : la phase des bans arrive ou est en cours.
fn my_ban_pending(session: &Value) -> bool {
    let me = &session["localPlayerCellId"];
    let actions = session["actions"].as_array().into_iter().flatten().filter_map(Value::as_array).flatten();
    actions.filter(|a| a["type"] == "ban" && &a["actorCellId"] == me).any(|a| a["completed"] != true)
}

/// Champions déjà pris ou bannis, par une équipe ou l'autre.
fn taken_champions(session: &Value, enemies: &[opgg::Champ]) -> Vec<i64> {
    let actions = session["actions"].as_array().into_iter().flatten().filter_map(Value::as_array).flatten();
    let done = actions.filter(|a| a["completed"] == true).filter_map(|a| a["championId"].as_i64());
    let bans = ["myTeamBans", "theirTeamBans"]
        .iter()
        .flat_map(|team| session["bans"][team].as_array().into_iter().flatten().filter_map(Value::as_i64));
    done.chain(bans).chain(enemies.iter().map(|e| e.id)).filter(|id| *id > 0).collect()
}

/// Ton partenaire le plus proche : (son poste pour le client, son poste pour OP.GG).
/// Le jungler pour le haut et le milieu, le milieu pour le jungler, l'autre joueur du bas pour le duo.
pub(super) fn partner_position(position: &str) -> Option<(&'static str, &'static str)> {
    match position {
        "top" | "mid" => Some(("jungle", "jungle")),
        "jungle" => Some(("middle", "mid")),
        "adc" => Some(("utility", "support")),
        "support" => Some(("bottom", "adc")),
        _ => None,
    }
}

/// Place deux sorts sur D (premier) et F (second). Le Saut éclair va sur la touche choisie
/// (« auto » : là où il est déjà, sinon F) ; sinon, un sort déjà en place ne bouge pas.
fn spell_slots(wanted: [i64; 2], current: [i64; 2], flash_key: &str) -> [i64; 2] {
    let [a, b] = wanted;
    if wanted.contains(&FLASH) {
        let other = if a == FLASH { b } else { a };
        let flash_on_d = match flash_key {
            "D" => true,
            "F" => false,
            _ => current[0] == FLASH,
        };
        return if flash_on_d { [FLASH, other] } else { [other, FLASH] };
    }
    if a == current[1] || b == current[0] {
        [b, a]
    } else {
        wanted
    }
}

/// Set d'objets au format du client : il apparaît dans la boutique, pour ce champion.
fn item_set(champion_id: i64, title: &str, map_id: i64, build: &opgg::Build) -> Value {
    let block = |title: String, items: &[opgg::Item]| {
        json!({
            "type": title,
            "items": items.iter().map(|i| json!({ "id": i.id.to_string(), "count": i.count })).collect::<Vec<_>>(),
            "showIfSummonerSpell": "",
            "hideIfSummonerSpell": "",
        })
    };
    // L'ordre de montée des compétences est rappelé dans le titre du premier bloc.
    let starter = match build.skill_max.join(" > ") {
        skills if skills.is_empty() => "Départ".to_string(),
        skills => format!("Départ · {skills}"),
    };
    let blocks: Vec<Value> = [
        (starter, &build.starter),
        ("Build principal".to_string(), &build.core),
        ("Bottes".to_string(), &build.boots),
        ("Ensuite (au choix)".to_string(), &build.options),
    ]
    .into_iter()
    .filter(|(_, items)| !items.is_empty())
    .map(|(title, items)| block(title, items))
    .collect();
    // Carte inconnue : Faille de l'invocateur et Abîme hurlant.
    let maps = if map_id > 0 { vec![map_id] } else { vec![11, 12] };
    json!({
        "uid": new_uid(),
        "title": title,
        "type": "custom",
        "map": "any",
        "mode": "any",
        "sortrank": 0,
        "startedFrom": "blank",
        "associatedChampions": [champion_id],
        "associatedMaps": maps,
        "blocks": blocks,
        "preferredItemSlots": [],
    })
}

/// Identifiant au format UUID pour un nouveau set (aléatoire, sans dépendance en plus).
fn new_uid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let hex = format!("{:016x}{:016x}", random(), random());
    format!("{}-{}-4{}-8{}-{}", &hex[0..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..32])
}
