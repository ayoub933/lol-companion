//! Partie en cours (API Live Client) : les 10 joueurs, leur saison OP.GG, les groupes et les
//! joueurs déjà croisés.

use super::*;

/// API officielle de Riot pour la partie en cours (disponible seulement en jeu).
const LIVE_CLIENT: &str = "https://127.0.0.1:2999/liveclientdata";

/// Essais pour la saison d'un joueur sur OP.GG, et la pause avant de redemander celles qui ont raté.
const SEASON_TRIES: u32 = 3;

const SEASON_PAUSE: Duration = Duration::from_secs(15);

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// false tant que la partie charge (écran de chargement) : seuls les champions et les rangs sont connus.
    pub ready: bool,
    /// Temps de jeu en secondes.
    pub game_time: f64,
    /// File de la partie (420 : solo/duo, 440 : flexible…), pour le profil d'un joueur de ta partie ; 0 si inconnue.
    pub queue_id: i64,
    pub champion: String,
    pub level: u64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    pub cs: u64,
    pub gold: u64,
    /// Ton poste : "TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY" ; vide ou "NONE" dans les modes sans postes.
    pub position: String,
    /// Ton skin (numéro du client, ex. 267002) ; 0 si inconnu.
    pub skin_id: i64,
    /// Les 10 champions : ton équipe et l'équipe adverse, chacune triée par poste.
    pub allies: Vec<Player>,
    pub enemies: Vec<Player>,
    /// Panneau posé sur le jeu : les objets à acheter (ceux du duel contre ton adversaire de couloir), une rangée
    /// par étape (voir `panel`), ceux déjà achetés grisés. Vide : rien à montrer.
    pub panel: Vec<PanelRow>,
    /// Le même build en détail, pour l'écran de l'app ; None sans build.
    pub build: Option<GameBuild>,
}

/// Un champion de la partie, tel que le tableau des scores (Tab) le montre.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub champion: String,
    /// Pour son icône ; 0 si inconnu.
    pub champion_id: i64,
    pub level: u64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    /// true = toi.
    pub me: bool,
    /// Rang dans la file de la partie (aucun pour un joueur en mode streamer).
    pub rank: Option<Rank>,
    /// true si le client cache ce joueur (mode streamer) : pas de rang à montrer.
    pub rank_hidden: bool,
    /// Poste : "TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY" ; vide ou "NONE" dans les modes sans postes.
    pub position: String,
    /// Valeur de ses objets au prix de la boutique ; None tant que les prix ne sont pas lus.
    pub items_value: Option<u64>,
    /// Joueur venu avec d'autres (duo, groupe) : numéro de son groupe dans la partie (1, 2…).
    pub group: Option<u8>,
    /// Joueur déjà croisé dans une de tes 3 dernières parties.
    pub met: Option<Met>,
    /// Riot ID (« Nom#TAG ») et compte, pour ouvrir son profil d'un clic ; vides si le client le cache (mode
    /// streamer) ou ne les donne pas.
    pub riot_id: String,
    pub puuid: String,
    /// Sa série en cours et son expérience sur son champion, d'après ses dernières parties ; None tant qu'elles
    /// ne sont pas lues (ou s'il est en mode streamer).
    pub recent: Option<RecentForm>,
    /// Smurf probable, d'après son rang dans la file de la partie et le niveau de son compte (voir `smurf_like`).
    pub smurf: bool,
    /// Niveau de son compte ; None tant qu'il n'est pas lu.
    pub account_level: Option<u64>,
    /// Son skin (numéro du client, ex. 122005) ; 0 si inconnu (son skin de base).
    pub skin_id: i64,
    /// Sa saison en classée d'après OP.GG ; None tant qu'elle n'est pas lue (ou s'il est en mode streamer).
    pub season: Option<opgg::Season>,
    /// Pourquoi sa saison manque, quand OP.GG ne l'a pas donnée après tous les essais (« introuvable sur OP.GG »…).
    pub season_error: Option<String>,
}

/// Ce que ses dernières parties disent d'un joueur (lues pendant le chargement, comme pour les duos).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RecentForm {
    /// Parties lues (20 au plus, sans celles annulées).
    pub games: u32,
    /// Série en cours : 3 = 3 victoires d'affilée, −4 = 4 défaites d'affilée.
    pub streak: i32,
    /// Ses parties et victoires avec le champion qu'il joue.
    pub champion_games: u32,
    pub champion_wins: u32,
    /// OTP (« one-trick ») : il joue surtout ce champion, au moins 60 % de ses dernières parties (10 lues au moins).
    pub otp: bool,
    /// Victoires et défaites de ses dernières parties dans la file classée de la partie (pour le smurf quand le
    /// client cache ses défaites de la saison).
    pub ranked_wins: u32,
    pub ranked_losses: u32,
}

/// Joueur déjà croisé dans une de tes 3 dernières parties, sans être venu avec toi.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Met {
    /// 1 = ta dernière partie, 2 = l'avant-dernière, 3.
    pub ago: u8,
    /// true : il était dans ton équipe ; false : contre toi.
    pub ally: bool,
    /// Le champion qu'il jouait.
    pub champion: String,
}

/// Une partie passée d'un joueur : son équipe, son champion et quand elle a commencé.
#[derive(Clone, Copy, Default)]
struct Past {
    pub(super) team: i64,
    pub(super) champion: i64,
    pub(super) start: i64,
    /// Victoire ; None si le client ne le dit pas.
    pub(super) win: Option<bool>,
    /// Durée en secondes (une partie annulée dure moins de 5 minutes).
    seconds: u64,
    /// File (420 : solo/duo, 440 : flexible…).
    pub(super) queue: i64,
}

/// Un joueur de la partie et ses dernières parties : pour les groupes et les joueurs déjà croisés.
#[derive(Clone, Default)]
struct Recent {
    pub(super) ally: bool,
    pub(super) champion_id: i64,
    pub(super) puuid: String,
    /// Ses 20 dernières parties (sans celle en cours), par numéro de partie.
    pub(super) games: HashMap<i64, Past>,
    /// Niveau de son compte (pour repérer un smurf).
    level: Option<u64>,
}

/// La partie en cours : ses joueurs et leurs rangs (connus dès l'écran de chargement),
/// et de quoi l'enregistrer dans l'historique à la fin.
#[derive(Clone, Default)]
pub(super) struct CurrentGame {
    pub(super) game_id: i64,
    /// Ton champion, ton poste (au sens d'OP.GG) et ton adversaire direct.
    pub(super) champion_id: i64,
    pub(super) position: String,
    pub(super) opponent_id: Option<i64>,
    /// Mode de jeu au sens d'OP.GG ("ranked", "aram"...).
    pub(super) mode: String,
    /// File de la partie (420 : solo/duo, 440 : flexible…).
    pub(super) queue_id: i64,
    pub(super) allies: Vec<Player>,
    pub(super) enemies: Vec<Player>,
    /// Rang de chaque joueur, par champion.
    ranks: HashMap<i64, Rank>,
    /// Champions des joueurs que le client donne (les autres sont en mode streamer).
    listed: HashSet<i64>,
    /// Ton skin, pour l'historique.
    pub(super) skin_id: i64,
    /// Ton rang dans la file de la partie (solo/duo ou flexible) au début de la partie : LP d'avant.
    pub(super) lp_before: Option<Rank>,
    /// Objets du panneau, et pour quels (champion, poste, adversaire) ils ont été cherchés.
    pub(super) build: Option<opgg::Build>,
    pub(super) build_for: Option<(i64, String, Option<i64>, Option<Form>)>,
    /// Adversaire du duel dont vient ce build ; vide : build de ton champion à ton poste.
    pub(super) build_versus: String,
    /// Conseil d'OP.GG contre ton adversaire de couloir.
    pub(super) tip: DuelTip,
    /// Forme de Kayn retenue en sélection (son build en partie suit).
    pub(super) form: Option<Form>,
    /// Depuis quand chaque objet de ton inventaire y est.
    pub(super) held_since: HashMap<i64, Instant>,
    /// Objets gardés au moins 30 s : achetés pour de bon, ils ne reviennent plus dans le panneau.
    pub(super) bought: HashSet<i64>,
    /// Or, valeur des objets et valeur des consommables de ton inventaire visible au tour précédent.
    pub(super) purse: Option<(f64, u64, u64)>,
    /// Bottes dans l'emplacement de quête du poste bas : l'API de la partie ne le donne pas (seulement tes 6
    /// emplacements et la balise). Déduites de l'or dépensé sans objet de plus dans ton inventaire visible.
    pub(super) quest_boots: Option<QuestBoots>,
    /// Joueurs dont il reste à lire les dernières parties, et ceux déjà lus.
    to_check: Vec<Recent>,
    checked: Vec<Recent>,
    /// Groupe de chaque joueur venu avec d'autres, par champion.
    groups: HashMap<i64, u8>,
    /// Joueurs déjà croisés dans tes 3 dernières parties, par champion.
    pub(super) met: HashMap<i64, Met>,
    /// Fiche rapide de chaque joueur dont les parties sont lues, par champion.
    pub(super) forms: HashMap<i64, RecentForm>,
    /// Niveau du compte de chaque joueur lu, par champion.
    levels: HashMap<i64, u64>,
    /// Compte de chaque joueur que le client donne, par champion.
    puuids: HashMap<i64, String>,
    /// Skin de chaque joueur d'après le client, par champion (la partie en cours le précise).
    pub(super) skins: HashMap<i64, i64>,
    /// Saison de chaque joueur d'après OP.GG, par champion : lue à part (voir `ask_seasons`), une fois par partie.
    seasons: Arc<Mutex<HashMap<i64, opgg::Season>>>,
    /// Saisons qu'OP.GG n'a pas données après tous les essais, par champion : ce que sa carte montre à la place.
    season_errors: Arc<Mutex<HashMap<i64, String>>>,
    /// Champions dont la saison est demandée.
    seasons_asked: HashSet<i64>,
}

impl Tracker {
    /// La partie en cours (voir `read_game`), avec la saison de chaque joueur dès qu'OP.GG l'a donnée.
    pub(super) async fn live_game(&mut self, base: &str, password: &str) -> Game {
        let mut game = self.read_game(base, password).await;
        self.ask_seasons(&game).await;
        if let Some(current) = &self.game {
            let seasons = current.seasons.lock().unwrap();
            let errors = current.season_errors.lock().unwrap();
            for player in game.allies.iter_mut().chain(game.enemies.iter_mut()) {
                if player.skin_id == 0 {
                    player.skin_id = current.skins.get(&player.champion_id).copied().unwrap_or(0);
                }
                player.season = seasons.get(&player.champion_id).cloned();
                player.season_error = errors.get(&player.champion_id).cloned();
            }
        }
        game
    }

    /// Saison des joueurs (OP.GG), demandée une fois par partie pour chacun dès que son Riot ID est connu : à part,
    /// l'un après l'autre (adversaires d'abord), sans ralentir la lecture de la partie.
    async fn ask_seasons(&mut self, game: &Game) {
        let Some(current) = &mut self.game else {
            return;
        };
        let mut wanted: Vec<(i64, String)> = Vec::new();
        for player in game.enemies.iter().chain(&game.allies) {
            if player.champion_id > 0 && player.riot_id.contains('#') && current.seasons_asked.insert(player.champion_id) {
                wanted.push((player.champion_id, player.riot_id.clone()));
            }
        }
        if wanted.is_empty() {
            return;
        }
        let Some(region) = self.assets.client_region().await else {
            return;
        };
        let seasons = current.seasons.clone();
        let errors = current.season_errors.clone();
        tauri::async_runtime::spawn(async move {
            let mut opgg = opgg::Client::new();
            // Un tour pour tous, puis les ratés (OP.GG lent, saturé…) encore, après une pause.
            let mut pending = wanted;
            for attempt in 1..=SEASON_TRIES {
                let mut failed = Vec::new();
                for (champion_id, riot_id) in pending {
                    let Some((name, tag)) = riot_id.rsplit_once('#') else {
                        continue;
                    };
                    match opgg.season(name, tag, &region).await {
                        Ok(season) => {
                            eprintln!("[saison] {riot_id} : {} parties classées, {} champions", season.games, season.champions.len());
                            seasons.lock().unwrap().insert(champion_id, season);
                        }
                        Err(e) => {
                            eprintln!("[saison] {riot_id} : {e} (essai {attempt}/{SEASON_TRIES})");
                            if attempt == SEASON_TRIES {
                                errors.lock().unwrap().insert(champion_id, season_failure(&e));
                            } else {
                                failed.push((champion_id, riot_id));
                            }
                        }
                    }
                }
                if failed.is_empty() {
                    break;
                }
                pending = failed;
                tokio::time::sleep(SEASON_PAUSE).await;
            }
        });
    }

    /// Tes stats dans la partie en cours, via la Live Client Data API.
    /// Pendant l'écran de chargement : les champions et les rangs, d'après le client.
    async fn read_game(&mut self, base: &str, password: &str) -> Game {
        self.load_champion_list(base, password).await;
        if self.game.is_none() {
            self.game = self.start_game(base, password).await;
        }
        self.check_groups(base, password).await;
        // Prix des objets, pour la valeur des inventaires (lus une fois).
        self.assets.load_items().await;
        let loading = match &self.game {
            Some(g) => Game { queue_id: g.queue_id, allies: g.allies.clone(), enemies: g.enemies.clone(), ..Default::default() },
            None => Game::default(),
        };
        let Some(me) = self.get(&format!("{LIVE_CLIENT}/activeplayer"), None).await else {
            return loading;
        };
        let Some(Value::Array(players)) = self.get(&format!("{LIVE_CLIENT}/playerlist"), None).await else {
            return loading;
        };
        let stats = self
            .get(&format!("{LIVE_CLIENT}/gamestats"), None)
            .await
            .unwrap_or(Value::Null);

        // Retrouver « moi » dans la liste des joueurs.
        let same = |p: &Value, key: &str| !me[key].is_null() && p[key] == me[key];
        let Some(p) = players
            .iter()
            .find(|p| same(p, "riotId"))
            .or_else(|| players.iter().find(|p| same(p, "summonerName")))
        else {
            return loading;
        };

        // Les 10 champions, chaque équipe dans l'ordre haut, jungle, milieu, bas, support.
        let lane_order = |player: &Value| {
            let lane = player["position"].as_str().unwrap_or_default();
            ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().position(|l| *l == lane).unwrap_or(5)
        };
        let mut sorted: Vec<&Value> = players.iter().collect();
        sorted.sort_by_key(|player| lane_order(player));
        // Nom interne du champion, ex. « game_character_displayname_MonkeyKing ».
        let champion_id = |player: &Value| {
            let raw = player["rawChampionName"].as_str().unwrap_or_default();
            let alias = raw.trim_start_matches("game_character_displayname_").to_lowercase();
            self.champion_ids.get(&alias).copied().unwrap_or(0)
        };
        let ranks = self.game.as_ref().map(|g| &g.ranks);
        let groups = self.game.as_ref().map(|g| &g.groups);
        let met = self.game.as_ref().map(|g| &g.met);
        let forms = self.game.as_ref().map(|g| &g.forms);
        let levels = self.game.as_ref().map(|g| &g.levels);
        let puuids = self.game.as_ref().map(|g| &g.puuids);
        // Joueur absent de ceux que le client donne : il est en mode streamer, son rang est caché.
        let hidden = |id: i64| self.game.as_ref().is_some_and(|g| !g.listed.is_empty() && !g.listed.contains(&id));
        // Inventaire : (objet, nombre).
        let inventory = |player: &Value| -> Vec<(i64, u64)> {
            let list = player["items"].as_array().into_iter().flatten();
            list.filter_map(|it| Some((it["itemID"].as_i64()?, it["count"].as_u64().unwrap_or(1)))).collect()
        };
        let (mut allies, mut enemies) = (Vec::new(), Vec::new());
        for player in sorted {
            let score = |key: &str| player["scores"][key].as_u64().unwrap_or(0);
            let id = champion_id(player);
            let rank = ranks.and_then(|r| r.get(&id)).cloned();
            let entry = Player {
                champion: player["championName"].as_str().unwrap_or("?").to_string(),
                champion_id: id,
                level: player["level"].as_u64().unwrap_or(0),
                kills: score("kills"),
                deaths: score("deaths"),
                assists: score("assists"),
                me: std::ptr::eq(player, p),
                rank_hidden: rank.is_none() && hidden(id),
                smurf: rank.as_ref().is_some_and(|rank| {
                    smurf_like(rank, levels.and_then(|l| l.get(&id)).copied(), forms.and_then(|f| f.get(&id)))
                }),
                account_level: levels.and_then(|l| l.get(&id)).copied(),
                rank,
                position: player["position"].as_str().unwrap_or_default().to_string(),
                items_value: self.assets.items_value(&inventory(player)),
                group: groups.and_then(|g| g.get(&id)).copied(),
                met: met.and_then(|m| m.get(&id)).cloned(),
                riot_id: if hidden(id) { String::new() } else { player["riotId"].as_str().unwrap_or_default().to_string() },
                puuid: puuids.and_then(|m| m.get(&id)).cloned().unwrap_or_default(),
                recent: forms.and_then(|f| f.get(&id)).cloned(),
                // Numéro du skin chez ce champion → numéro du client.
                skin_id: player["skinID"].as_i64().filter(|n| id > 0 && *n > 0).map_or(0, |n| id * 1000 + n),
                season: None,
                season_error: None,
            };
            if player["team"] == p["team"] {
                allies.push(entry);
            } else {
                enemies.push(entry);
            }
        }

        // Pour l'historique : ton champion, ton poste et l'adversaire au même poste (s'il y a des postes).
        let my_lane = p["position"].as_str().unwrap_or_default();
        let opponent = players
            .iter()
            .find(|q| !my_lane.is_empty() && q["team"] != p["team"] && q["position"] == my_lane)
            .map(champion_id)
            .filter(|id| *id > 0);
        let my_id = champion_id(p);
        // Numéro du skin dans le client : champion × 1000 + numéro du skin chez ce champion.
        let skin_id = match p["skinID"].as_i64() {
            Some(n) if my_id > 0 && n >= 0 => my_id * 1000 + n,
            _ => 0,
        };
        if let Some(game) = &mut self.game {
            if my_id > 0 {
                game.champion_id = my_id;
            }
            if skin_id > 0 {
                game.skin_id = skin_id;
            }
            let position = lane(&my_lane.to_lowercase(), "");
            if !position.is_empty() {
                game.position = position.to_string();
            }
            if opponent.is_some() {
                game.opponent_id = opponent;
            }
        }
        // Objets du panneau : ceux du build, ceux que tu as (ou as achetés pendant la partie) grisés.
        let mut inventory: Vec<i64> =
            p["items"].as_array().into_iter().flatten().filter_map(|it| it["itemID"].as_i64()).collect();
        self.track_purchases(&inventory);
        self.spot_quest_boots(p, me["currentGold"].as_f64().unwrap_or(0.0));
        let quest_boots = self.game.as_ref().and_then(|g| g.quest_boots);
        // Bottes de base dans l'emplacement de quête : comme dans ton inventaire (ce qu'il reste à payer pour les
        // améliorer en tient compte).
        if quest_boots == Some(QuestBoots::Basic) {
            inventory.push(BOOTS);
        }
        let build = self.game_build(base, password).await;
        let enemy_ids: Vec<i64> = enemies.iter().map(|e| e.champion_id).filter(|id| *id > 0).collect();
        let needs = match &self.game {
            Some(game) if build.is_some() => self.needs(base, password, game.champion_id, &enemy_ids).await,
            _ => Needs::default(),
        };
        let english = self.settings.english_names;
        let (panel, details) = match (&build, &self.game) {
            (Some(build), Some(game)) => {
                let owned: HashSet<i64> = inventory.iter().chain(&game.bought).copied().collect();
                // Départ fait dès ton premier achat (même un autre départ), bottes dès des bottes améliorées.
                let started = owned.iter().any(|id| self.assets.price(*id) > 0);
                let boots_done = quest_boots == Some(QuestBoots::Upgraded) || owned.iter().any(|id| self.assets.upgraded_boots(*id));
                let rows = panel(build, &owned, started, boots_done, &needs, &self.assets, english);
                let core_ids: Vec<i64> = build.core.iter().map(|i| i.id).collect();
                let set_item = |i: &opgg::Item| PanelItem {
                    id: i.id,
                    count: i.count,
                    size: "option",
                    owned: owned.contains(&i.id),
                    reason: "",
                    name: self.assets.item_name(i.id, english),
                    price: self.assets.price(i.id),
                    games: 0,
                    wins: 0,
                };
                let sets = build
                    .sets
                    .iter()
                    .map(|set| GameSet {
                        items: set.items.iter().map(set_item).collect(),
                        games: set.games,
                        wins: set.wins,
                        current: set.items.iter().map(|i| i.id).eq(core_ids.iter().copied()),
                    })
                    .collect();
                let details = GameBuild {
                    versus: game.build_versus.clone(),
                    form: game.form.filter(|_| game.champion_id == KAYN).map_or("", Form::name).to_string(),
                    next: next_buy(&rows, &inventory, &self.assets, english),
                    skills: build.skill_max.clone(),
                    enemy_note: needs.note.clone(),
                    tip: game.tip.clone(),
                    sets,
                };
                (rows, Some(details))
            }
            _ => (Vec::new(), None),
        };

        let score = |key: &str| p["scores"][key].as_u64().unwrap_or(0);
        Game {
            ready: true,
            game_time: stats["gameTime"].as_f64().unwrap_or(0.0),
            queue_id: self.game.as_ref().map_or(0, |g| g.queue_id),
            champion: p["championName"].as_str().unwrap_or("?").to_string(),
            level: p["level"].as_u64().unwrap_or(0),
            kills: score("kills"),
            deaths: score("deaths"),
            assists: score("assists"),
            cs: score("creepScore"),
            gold: me["currentGold"].as_f64().unwrap_or(0.0) as u64,
            position: my_lane.to_string(),
            skin_id,
            allies,
            enemies,
            panel,
            build: details,
        }
    }

    /// La partie d'après le client : les joueurs (sauf ceux en mode streamer, que le client ne donne pas)
    /// avec leur rang dans la file de la partie. Lue une fois, dès l'écran de chargement.
    async fn start_game(&mut self, base: &str, password: &str) -> Option<CurrentGame> {
        let flow = self.get(&format!("{base}/lol-gameflow/v1/session"), Some(password)).await?;
        let data = &flow["gameData"];
        let game_id = data["gameId"].as_i64().filter(|id| *id > 0)?;
        let queue = if data["queue"]["id"] == 440 { "RANKED_FLEX_SR" } else { "RANKED_SOLO_5x5" };
        let me = self.puuid.clone().unwrap_or_default();
        let team = |key: &str| data[key].as_array().cloned().unwrap_or_default();
        let (mut mine, mut theirs) = (team("teamOne"), team("teamTwo"));
        if !me.is_empty() && theirs.iter().any(|p| p["puuid"] == me.as_str()) {
            std::mem::swap(&mut mine, &mut theirs);
        }
        let queue_id = data["queue"]["id"].as_i64().unwrap_or(0);
        let mut game = CurrentGame { game_id, mode: game_mode(&data["queue"]).to_string(), queue_id, ..Default::default() };
        // Skins choisis (numéro du skin chez chaque champion), pour l'écran de chargement de l'app.
        for pick in data["playerChampionSelections"].as_array().into_iter().flatten() {
            let (champion, index) = (pick["championId"].as_i64().unwrap_or(0), pick["selectedSkinIndex"].as_i64().unwrap_or(-1));
            if champion > 0 && index >= 0 {
                game.skins.insert(champion, champion * 1000 + index);
            }
        }
        // Ce que la sélection a donné ; la partie en cours le précisera.
        if let Some((champion_id, position, opponent_id, form)) = self.last_pick.clone() {
            game.champion_id = champion_id;
            game.position = position;
            game.opponent_id = opponent_id;
            game.form = form;
        }
        for (team, allies) in [(mine, true), (theirs, false)] {
            let mut players: Vec<(usize, Player)> = Vec::new();
            for p in &team {
                let champion_id = p["championId"].as_i64().unwrap_or(0);
                let champion = if champion_id > 0 { self.champ(base, password, champion_id).await.name } else { String::new() };
                let puuid = p["puuid"].as_str().filter(|puuid| !puuid.is_empty());
                let rank = match puuid {
                    Some(puuid) => {
                        let url = format!("{base}/lol-ranked/v1/ranked-stats/{puuid}");
                        self.get(&url, Some(password)).await.map(|stats| rank_in(&stats, queue))
                    }
                    None => None,
                };
                if let Some(puuid) = puuid.filter(|_| champion_id > 0) {
                    game.listed.insert(champion_id);
                    game.puuids.insert(champion_id, puuid.to_string());
                    let puuid = puuid.to_string();
                    game.to_check.push(Recent { ally: allies, champion_id, puuid, ..Default::default() });
                }
                if let Some(rank) = rank.as_ref().filter(|_| champion_id > 0) {
                    game.ranks.insert(champion_id, rank.clone());
                }
                let is_me = !me.is_empty() && p["puuid"] == me.as_str();
                if is_me && champion_id > 0 {
                    game.champion_id = champion_id;
                }
                if is_me {
                    game.lp_before.clone_from(&rank);
                }
                let lane = p["selectedPosition"].as_str().unwrap_or_default();
                let order = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().position(|l| *l == lane).unwrap_or(5);
                let text = |key: &str| p[key].as_str().unwrap_or_default();
                let riot_id = if text("gameName").is_empty() { String::new() } else { format!("{}#{}", text("gameName"), text("tagLine")) };
                let player = Player {
                    champion,
                    champion_id,
                    me: is_me,
                    rank_hidden: puuid.is_none(),
                    smurf: rank.as_ref().is_some_and(|rank| smurf_like(rank, None, None)),
                    rank,
                    position: lane.to_string(),
                    riot_id,
                    puuid: puuid.unwrap_or_default().to_string(),
                    skin_id: game.skins.get(&champion_id).copied().unwrap_or(0),
                    ..Default::default()
                };
                players.push((order, player));
            }
            players.sort_by_key(|(order, _)| *order);
            let players = players.into_iter().map(|(_, p)| p).collect();
            if allies {
                game.allies = players;
            } else {
                game.enemies = players;
            }
        }
        eprintln!("[partie] {game_id} : {} joueurs, {} rangs lus", game.allies.len() + game.enemies.len(), game.ranks.len());
        Some(game)
    }

    /// Joueurs venus ensemble (duo, groupe, voir `find_groups`) et joueurs déjà croisés dans tes 3 dernières parties
    /// (voir `find_met`). Le client va chercher les 20 dernières parties de chaque joueur chez Riot : 2 joueurs par
    /// passage (une par seconde), pour ne pas ralentir la partie.
    async fn check_groups(&mut self, base: &str, password: &str) {
        let Some(game) = &self.game else {
            return;
        };
        let (game_id, queue) = (game.game_id, game.queue_id);
        let batch: Vec<Recent> = game.to_check.iter().take(2).cloned().collect();
        if batch.is_empty() {
            return;
        }
        let mut read = Vec::new();
        for mut player in batch {
            let url = format!("{base}/lol-match-history/v1/products/lol/{}/matches?begIndex=0&endIndex=19", player.puuid);
            if let Some(list) = self.get_from_riot(&url, password).await {
                player.games = past_games(&list, &player.puuid, game_id);
            }
            let url = format!("{base}/lol-summoner/v2/summoners/puuid/{}", player.puuid);
            player.level = self.get_from_riot(&url, password).await.and_then(|s| s["summonerLevel"].as_u64());
            read.push(player);
        }
        let Some(game) = &mut self.game else {
            return;
        };
        // Fiche rapide de chacun, dès que ses parties sont lues ; smurf revu avec le niveau de son compte.
        for player in &read {
            let shown = game.allies.iter_mut().chain(game.enemies.iter_mut()).filter(|p| p.champion_id == player.champion_id);
            let form = (!player.games.is_empty()).then(|| recent_form(&player.games, player.champion_id, queue));
            for shown in shown {
                shown.recent.clone_from(&form);
                shown.account_level = player.level;
                shown.smurf = shown.rank.as_ref().is_some_and(|rank| smurf_like(rank, player.level, form.as_ref()));
            }
            if let Some(form) = form {
                game.forms.insert(player.champion_id, form);
            }
            if let Some(level) = player.level {
                game.levels.insert(player.champion_id, level);
            }
        }
        game.to_check.drain(..read.len());
        game.checked.extend(read);
        if !game.to_check.is_empty() {
            return;
        }
        game.groups = find_groups(&game.checked);
        let found = find_met(&game.checked, self.puuid.as_deref().unwrap_or_default(), &game.groups);
        // Le champion que chacun jouait alors : son nom.
        let mut met = HashMap::new();
        for (champion_id, (ago, ally, then)) in found {
            met.insert(champion_id, Met { ago, ally, champion: self.champ(base, password, then).await.name });
        }
        let Some(game) = &mut self.game else {
            return;
        };
        game.met = met;
        for player in game.allies.iter_mut().chain(game.enemies.iter_mut()) {
            player.group = game.groups.get(&player.champion_id).copied();
            player.met = game.met.get(&player.champion_id).cloned();
        }
        // Pour vérifier sur une vraie partie : parties lues par joueur, parties jouées ensemble, joueurs croisés.
        let name = |id: i64| game.allies.iter().chain(&game.enemies).find(|p| p.champion_id == id).map_or("?", |p| p.champion.as_str());
        let read: Vec<String> = game.checked.iter().map(|p| format!("{} {}", name(p.champion_id), p.games.len())).collect();
        let mut pairs = Vec::new();
        for (i, a) in game.checked.iter().enumerate() {
            for b in &game.checked[i + 1..] {
                let n = together(&a.games, &b.games);
                if a.ally == b.ally && n > 0 {
                    pairs.push(format!("{} + {} {n}", name(a.champion_id), name(b.champion_id)));
                }
            }
        }
        let met: Vec<String> = game
            .met
            .iter()
            .map(|(id, m)| {
                let relation = if m.ally { "avec toi" } else { "contre toi" };
                format!("{} ({} partie(s) avant, {relation}, en {})", name(*id), m.ago, m.champion)
            })
            .collect();
        let list = |items: Vec<String>| if items.is_empty() { "aucun".to_string() } else { items.join(", ") };
        eprintln!(
            "[groupes] partie {game_id} : parties lues {} ; ensemble dans la même équipe : {} ; déjà croisés : {}",
            read.join(", "),
            list(pairs),
            list(met)
        );
    }
}

/// Équipe (100 ou 200), champion et début de chacune des dernières parties d'un joueur, sans la partie en cours,
/// d'après la liste du client (qui ne met en général que lui dans chaque partie).
fn past_games(list: &Value, puuid: &str, current: i64) -> HashMap<i64, Past> {
    let games = list["games"]["games"].as_array().into_iter().flatten();
    games
        .filter_map(|g| {
            let game_id = g["gameId"].as_i64().filter(|id| *id != current)?;
            let participants = g["participants"].as_array()?;
            let mut identities = g["participantIdentities"].as_array().into_iter().flatten();
            let number = identities.find(|i| i["player"]["puuid"] == puuid).map(|i| &i["participantId"]);
            let p = match number {
                Some(number) => participants.iter().find(|p| &p["participantId"] == number)?,
                None if participants.len() == 1 => &participants[0],
                None => return None,
            };
            // Sans numéro d'équipe, le résultat les sépare aussi : gagnants d'un côté, perdants de l'autre.
            let team = p["teamId"].as_i64().or_else(|| p["stats"]["win"].as_bool().map(|win| if win { 100 } else { 200 }))?;
            let champion = p["championId"].as_i64().unwrap_or(0);
            let (win, seconds) = (p["stats"]["win"].as_bool(), g["gameDuration"].as_u64().unwrap_or(0));
            let (start, queue) = (g["gameCreation"].as_i64().unwrap_or(0), g["queueId"].as_i64().unwrap_or(0));
            Some((game_id, Past { team, champion, start, win, seconds, queue }))
        })
        .collect()
}

/// Fiche rapide d'un joueur d'après ses dernières parties (sans les parties annulées) : sa série en cours, la plus
/// récente d'abord, ses parties avec ce champion, et son bilan dans la file `queue` (celle de la partie).
fn recent_form(games: &HashMap<i64, Past>, champion_id: i64, queue: i64) -> RecentForm {
    let mut played: Vec<&Past> = games.values().filter(|p| p.win.is_some() && p.seconds >= REMAKE_SECONDS).collect();
    played.sort_by_key(|p| std::cmp::Reverse(p.start));
    let wins: Vec<bool> = played.iter().map(|p| p.win == Some(true)).collect();
    let run = wins.iter().take_while(|w| Some(*w) == wins.first()).count() as i32;
    let on: Vec<&&Past> = played.iter().filter(|p| p.champion == champion_id).collect();
    let ranked: Vec<&&Past> = played.iter().filter(|p| p.queue == queue).collect();
    let ranked_wins = ranked.iter().filter(|p| p.win == Some(true)).count() as u32;
    RecentForm {
        games: played.len() as u32,
        streak: if wins.first() == Some(&true) { run } else { -run },
        champion_games: on.len() as u32,
        champion_wins: on.iter().filter(|p| p.win == Some(true)).count() as u32,
        otp: played.len() >= 10 && on.len() * 100 >= 60 * played.len(),
        ranked_wins,
        ranked_losses: ranked.len() as u32 - ranked_wins,
    }
}

/// Parties jouées ensemble dans la même équipe, d'après les dernières parties de chacun.
fn together(a: &HashMap<i64, Past>, b: &HashMap<i64, Past>) -> usize {
    a.iter().filter(|(game, past)| b.get(game).is_some_and(|other| other.team == past.team)).count()
}

/// Joueurs venus ensemble : deux joueurs de la même équipe qui ont joué au moins 2 de leurs 20 dernières parties
/// ensemble, du même côté (une seule peut être un hasard du matchmaking), et ceux liés à eux (groupe de 3 et plus).
/// Numéro de groupe de chacun, par champion : 1, 2… en commençant par ton équipe.
fn find_groups(players: &[Recent]) -> HashMap<i64, u8> {
    // Chacun part dans son propre groupe ; deux joueurs liés mettent leurs groupes en commun.
    let mut label: Vec<usize> = (0..players.len()).collect();
    for (i, a) in players.iter().enumerate() {
        for (j, b) in players.iter().enumerate().skip(i + 1) {
            if a.ally == b.ally && together(&a.games, &b.games) >= 2 {
                let (from, to) = (label[j], label[i]);
                label.iter_mut().filter(|l| **l == from).for_each(|l| *l = to);
            }
        }
    }
    let mut numbers: Vec<usize> = Vec::new();
    let mut groups = HashMap::new();
    let order = (0..players.len()).filter(|i| players[*i].ally).chain((0..players.len()).filter(|i| !players[*i].ally));
    for i in order {
        if label.iter().filter(|l| **l == label[i]).count() < 2 {
            continue;
        }
        let number = match numbers.iter().position(|l| *l == label[i]) {
            Some(k) => k + 1,
            None => {
                numbers.push(label[i]);
                numbers.len()
            }
        };
        groups.insert(players[i].champion_id, number as u8);
    }
    groups
}

/// Joueurs déjà croisés dans tes 3 dernières parties, alliés ou adversaires, sauf ceux venus avec toi. Pour chacun
/// (par champion) : la plus récente de ces parties (1 = ta dernière), s'il était dans ton équipe, son champion.
fn find_met(players: &[Recent], me: &str, groups: &HashMap<i64, u8>) -> HashMap<i64, (u8, bool, i64)> {
    let Some(mine) = players.iter().find(|p| !me.is_empty() && p.puuid == me) else {
        return HashMap::new();
    };
    let mut last: Vec<(&i64, &Past)> = mine.games.iter().collect();
    last.sort_by_key(|(_, past)| std::cmp::Reverse(past.start));
    last.truncate(3);
    let my_group = groups.get(&mine.champion_id);
    players
        .iter()
        .filter(|p| p.puuid != mine.puuid && (my_group.is_none() || groups.get(&p.champion_id) != my_group))
        .filter_map(|p| {
            last.iter().enumerate().find_map(|(k, (game, me_then))| {
                let then = p.games.get(*game)?;
                Some((p.champion_id, (k as u8 + 1, then.team == me_then.team, then.champion)))
            })
        })
        .collect()
}

/// Niveau de compte en dessous duquel un compte est jeune (les classées s'ouvrent au niveau 30).
const YOUNG_ACCOUNT: u64 = 60;

/// Smurf probable (compte d'un joueur plus fort que son rang), d'après ses parties classées de la saison dans la file
/// de la partie (au moins 10) :
/// - peu de parties (100 au plus), au moins 65 % de victoires, et trop pour être de la chance : victoires − défaites
///   ≥ 2 × √parties (plus de 2 écarts-types au-dessus de 50 %). Ex. 15 V – 5 D : oui ; 14 V – 6 D : non ;
///   130 V – 70 D : non (beaucoup de parties : un bon joueur) ;
/// - ou compte jeune (niveau sous 60), au moins 60 % de victoires et victoires − défaites ≥ √parties.
///   Ex. 13 V – 7 D au niveau 41 : oui (non au niveau 120).
///
/// Quand le client cache ses défaites de la saison (`losses_hidden`), les mêmes règles s'appliquent à ses dernières
/// parties dans cette file (`form`, au moins 10), et « peu de parties » devient au plus 65 victoires cette saison
/// (100 parties à 65 %). Sans ses dernières parties (pas encore lues) : non.
fn smurf_like(rank: &Rank, level: Option<u64>, form: Option<&RecentForm>) -> bool {
    let (wins, losses, few) = if rank.losses_hidden {
        let Some(form) = form else {
            return false;
        };
        (u64::from(form.ranked_wins), u64::from(form.ranked_losses), rank.wins <= 65)
    } else {
        (rank.wins, rank.losses, rank.wins + rank.losses <= 100)
    };
    let games = wins + losses;
    // % en entiers (pas d'arrondi à la limite) ; l'écart en nombres à virgule, pour la racine.
    let rate_at_least = |percent: u64| wins * 100 >= percent * games;
    let margin = wins as f64 - losses as f64;
    let spread = (games as f64).sqrt();
    let few_games = few && rate_at_least(65) && margin >= 2.0 * spread;
    let young = level.is_some_and(|level| level < YOUNG_ACCOUNT) && rate_at_least(60) && margin >= spread;
    games >= 10 && (few_games || young)
}

/// Ce que la carte d'un joueur montre quand OP.GG n'a pas donné sa saison après tous les essais.
fn season_failure(error: &str) -> String {
    if error.to_lowercase().contains("not found") {
        "Saison : introuvable sur OP.GG".to_string()
    } else {
        "Saison : OP.GG ne répond pas".to_string()
    }
}
