//! Profil et historique : rang, courbe de LP, dernières parties, enregistrement de la partie finie,
//! repères du bilan.

use super::*;

/// Partie plus courte (en secondes) : partie annulée (« remake »), pas comptée.
pub(super) const REMAKE_SECONDS: u64 = 300;

/// Parties montrées dans l'historique du salon.
const MATCHES_SHOWN: usize = 10;

/// Après une partie, ses stats arrivent dans l'historique du client avec un peu de retard.
const RECORD_RETRY: Duration = Duration::from_secs(5);

pub(super) const RECORD_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// Partie classée dans l'historique mais pas encore comptée dans ton rang : on attend au plus ça ses LP.
const LP_WAIT: Duration = Duration::from_secs(3 * 60);

/// Profil relu tant que le client donne moins de 20 parties (il recharge ton historique chez Riot, surtout juste
/// après la connexion ou un changement de compte) : toutes les 10 s, au plus 6 fois.
pub(super) const PROFILE_RETRY: Duration = Duration::from_secs(10);

pub(super) const PROFILE_RETRIES: u8 = 6;

/// Tes dernières parties lues dans le client.
pub(super) const RECENT_GAMES: usize = 20;

/// Rang classé dans une file. `tier` vide = non classé.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    /// "IRON", "BRONZE"... "CHALLENGER".
    pub tier: String,
    /// "I" à "IV" ; vide à partir de Maître.
    pub division: String,
    pub lp: i64,
    pub wins: u64,
    pub losses: u64,
    /// true : le client n'a pas donné les défaites (il les met à 0 pour les autres joueurs) ; `wins` est juste,
    /// `losses` ne veut rien dire.
    pub losses_hidden: bool,
    /// Victoires et défaites prises chez OP.GG, faute de les avoir dans le client (rang et LP restent ceux du
    /// client) : parfois en retard de quelques parties.
    pub record_from_opgg: bool,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    /// Tes 20 dernières parties, sans les parties annulées (« remakes ») : idem pour tout ce qui suit.
    pub recent_games: u64,
    pub recent_wins: u64,
    /// Victoire (true) ou défaite pour chacune de ces parties, de la plus récente à la plus ancienne.
    pub recent_results: Vec<bool>,
    /// Champion de ta partie la plus récente ; 0 si aucune.
    pub last_champion_id: i64,
    /// Tes champions les plus joués sur ces parties.
    pub recent_champions: Vec<RecentChampion>,
    /// Tes 10 dernières parties, de la plus récente à la plus ancienne (adversaire et poste si l'app les a suivies).
    pub matches: Vec<history::GameRecord>,
    /// Ta courbe de LP en solo/duo (voir `lp_curve`) ; vide pour un joueur cherché.
    pub lp_curve: Vec<LpPoint>,
}

/// Un point de ta courbe de LP : ton rang après une partie classée solo/duo (ou juste avant la plus ancienne).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LpPoint {
    /// Place sur l'échelle classée (voir `ladder`) : 100 par division.
    pub value: i64,
    pub tier: String,
    pub division: String,
    pub lp: i64,
    /// La partie qui t'y a mené ; 0 pour le point de départ.
    pub game_id: i64,
    pub date: i64,
    pub champion_id: i64,
    pub champion: String,
    pub win: bool,
    /// LP gagnés (positif) ou perdus pendant cette partie.
    pub change: i64,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RecentChampion {
    pub champion_id: i64,
    pub name: String,
    pub games: u64,
    pub wins: u64,
    /// Sa place dans le classement d'OP.GG, à son poste (absent tant que le classement n'est pas lu).
    pub meta: Option<ChampionMeta>,
}

/// Un champion dans le classement d'OP.GG d'un poste.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChampionMeta {
    /// "top", "jungle", "mid", "adc" ou "support".
    pub position: String,
    /// 1 (le meilleur) à 5.
    pub tier: u8,
    /// Sa place parmi les `ranked` champions classés à ce poste, et au patch précédent (0 : inconnue).
    pub rank: u32,
    pub ranked: u32,
    pub rank_prev_patch: u32,
    pub win_rate: f64,
}

/// Partie finie, en attente de ses stats dans l'historique du client.
pub(super) struct Finished {
    pub(super) game: CurrentGame,
    pub(super) next_try: Instant,
    pub(super) give_up: Instant,
    /// Partie classée déjà dans l'historique : jusqu'à quand attendre que ton rang la compte (voir LP_WAIT).
    pub(super) lp_until: Option<Instant>,
    /// Écran de fin du client déjà lu (voir read_end_of_game).
    pub(super) end_read: bool,
}

/// File classée de la partie (pour ses LP), d'après son numéro de file.
fn ranked_queue(queue_id: i64) -> Option<&'static str> {
    match queue_id {
        420 => Some("RANKED_SOLO_5x5"),
        440 => Some("RANKED_FLEX_SR"),
        _ => None,
    }
}

impl Tracker {
    /// Tes champions du moment dans le classement d'OP.GG, au poste où tu les joues le plus d'après les parties
    /// suivies par l'app, sinon à leur poste principal (celui où ils sont le plus joués).
    pub(super) fn rate_champions(&self, profile: &mut Profile) {
        let Some(meta) = &self.meta else {
            return;
        };
        let puuid = self.puuid.as_deref();
        for champion in &mut profile.recent_champions {
            let id = champion.champion_id;
            let at = |position: &str| {
                let list = meta.get(position)?;
                let found = list.iter().find(|c| c.champion_id == id)?;
                Some((position.to_string(), found, list.len()))
            };
            let mine = self.history.main_position(puuid, id).and_then(|position| at(&position));
            let main = || POSITIONS.iter().filter_map(|p| at(p)).max_by(|a, b| a.1.role_rate.total_cmp(&b.1.role_rate));
            champion.meta = mine.or_else(main).map(|(position, c, ranked)| ChampionMeta {
                position,
                tier: c.tier,
                rank: c.rank,
                ranked: ranked as u32,
                rank_prev_patch: c.rank_prev_patch,
                win_rate: c.win_rate,
            });
        }
    }

    /// Ton rang (solo/duo et flexible) et tes 20 dernières parties, d'après le client.
    /// Ton profil, et le nombre de parties que le client a données (moins de 20 : historique peut-être incomplet).
    pub(super) async fn read_profile(&mut self, base: &str, password: &str) -> Option<(Profile, usize)> {
        let ranked = self.get(&format!("{base}/lol-ranked/v1/current-ranked-stats"), Some(password)).await;
        let url = format!(
            "{base}/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex={}",
            RECENT_GAMES - 1
        );
        let matches = self.get(&url, Some(password)).await;
        if ranked.is_none() && matches.is_none() {
            return None;
        }
        let games = matches.as_ref().and_then(|m| m["games"]["games"].as_array()).cloned().unwrap_or_default();
        let given = games.len();
        let fresh = games.iter().filter_map(|g| history::record_from(g, self.puuid.as_deref(), self.summoner_id, 0)).collect();
        let records = self.complete_records(fresh);
        let solo = ranked.as_ref().map(|r| rank_in(r, "RANKED_SOLO_5x5"));
        let flex = ranked.as_ref().map(|r| rank_in(r, "RANKED_FLEX_SR"));
        let mut curve = lp_curve(solo.as_ref(), &records, |r| self.history.get(r.game_id, &r.puuid).and_then(|k| k.lp_change));
        for point in curve.iter_mut().filter(|p| p.champion_id > 0) {
            point.champion = self.champ(base, password, point.champion_id).await.name;
        }
        let mut profile = summarize(solo, flex, records);
        profile.lp_curve = curve;
        if profile.solo.iter().chain(&profile.flex).any(|r| r.losses_hidden) {
            self.fill_records(&mut profile).await;
        }
        for champion in &mut profile.recent_champions {
            champion.name = self.champ(base, password, champion.champion_id).await.name;
        }
        for record in &mut profile.matches {
            record.champion = self.champ(base, password, record.champion_id).await.name;
            // Partie suivie par l'app : on connaît aussi ton adversaire direct, ton poste et ton skin.
            if let Some(known) = self.history.get(record.game_id, &record.puuid) {
                record.position.clone_from(&known.position);
                record.opponent_id = known.opponent_id;
                record.opponent.clone_from(&known.opponent);
                record.lp_change = known.lp_change;
                record.skin_id = known.skin_id;
            }
        }
        Some((profile, given))
    }

    /// Tes 20 dernières parties : celles que le client vient de donner, complétées par celles déjà vues (lecture
    /// précédente, parties suivies par l'app). Le client renvoie parfois une liste raccourcie, jusqu'à une seule
    /// partie (juste après une partie, ou pendant qu'il recharge ton historique chez Riot) : sans ce complément,
    /// le salon n'affichait plus que ta dernière partie jusqu'au redémarrage de l'app.
    fn complete_records(&mut self, fresh: Vec<history::GameRecord>) -> Vec<history::GameRecord> {
        const KEPT: usize = RECENT_GAMES;
        let puuid = self.puuid.clone().unwrap_or_default();
        let given = fresh.len();
        let mut records = fresh;
        let known = self.recent_records.iter().cloned().chain(self.history.latest(&puuid, KEPT));
        for record in known.filter(|r| r.puuid == puuid) {
            if !records.iter().any(|r| r.game_id == record.game_id) {
                records.push(record);
            }
        }
        records.sort_by_key(|r| std::cmp::Reverse(r.date));
        records.truncate(KEPT);
        if given < KEPT && records.len() > given {
            eprintln!("[profil] le client n'a donné que {given} partie(s) : complété avec celles déjà vues ({})", records.len());
        }
        self.recent_records.clone_from(&records);
        records
    }

    /// Le client cache tes défaites : victoires et défaites d'OP.GG (rang et LP gardés).
    async fn fill_records(&mut self, profile: &mut Profile) {
        let Some(riot_id) = self.riot_id.clone() else {
            return;
        };
        let (Some((name, tag)), Some(region)) = (riot_id.rsplit_once('#'), self.assets.client_region().await) else {
            return;
        };
        match self.opgg.summoner_profile(name, tag, &region).await {
            Ok(doc) => crate::search::fill_records(profile, &doc),
            Err(e) => eprintln!("[profil] défaites cachées par le client ; {e}"),
        }
    }

    /// Parties enregistrées avant le rangement par compte : celui qui jouait leur champion, d'après la partie
    /// complète dans le client, est leur compte. Celles introuvables restent sans compte (réessayé au prochain
    /// démarrage du client).
    /// 5 parties par tour ; true quand il n'y en a plus à essayer.
    pub(super) async fn assign_owners(&mut self, base: &str, password: &str) -> bool {
        // Les premières parties sans compte sont celles déjà essayées en vain (elles gardent leur place).
        let batch: Vec<(i64, i64)> = self.history.unowned().into_iter().skip(self.owners_skip).take(5).collect();
        if batch.is_empty() {
            if self.owners_skip > 0 {
                eprintln!("[historique] {} anciennes parties : compte introuvable pour l'instant", self.owners_skip);
            }
            return true;
        }
        let mut owners = HashMap::new();
        for (game_id, champion_id) in &batch {
            let doc = self.get(&format!("{base}/lol-match-history/v1/games/{game_id}"), Some(password)).await;
            match doc.as_ref().and_then(|doc| history::owner_of(doc, *champion_id)) {
                Some(puuid) => {
                    owners.insert(*game_id, puuid);
                }
                None => self.owners_skip += 1,
            }
        }
        if owners.is_empty() {
            return false;
        }
        match self.history.set_owners(&owners) {
            Ok(()) => {
                eprintln!("[historique] {} anciennes parties rangées sous leur compte", owners.len());
                // Les lignes de l'historique reprennent ce que l'app sait de ces parties (adversaire, LP...).
                self.profile_due = true;
                false
            }
            Err(e) => {
                // Fichier pas réécrit : on réessaiera au prochain démarrage du client.
                eprintln!("[historique] {e}");
                true
            }
        }
    }

    /// Repères du bilan : les parties de ta liste du client pas encore lues (files de
    /// history::counts_for_references), 5 par tour. Chaque partie lue ajoute ses 9 autres joueurs.
    pub(super) async fn fill_references(&mut self, base: &str, password: &str) {
        let Some(puuid) = self.puuid.clone() else {
            return;
        };
        let batch: Vec<(i64, i64)> = {
            let references = self.assets.references.lock().unwrap();
            self.recent_records
                .iter()
                .filter(|g| g.puuid == puuid && history::counts_for_references(g.queue_id))
                .filter(|g| !references.has(&puuid, g.game_id))
                .filter(|g| self.references_failed.get(&g.game_id).copied().unwrap_or(0) < 3)
                .take(5)
                .map(|g| (g.game_id, g.champion_id))
                .collect()
        };
        let mut read = 0;
        for (game_id, champion_id) in batch {
            match self.get(&format!("{base}/lol-match-history/v1/games/{game_id}"), Some(password)).await {
                Some(doc) => read += usize::from(self.assets.references.lock().unwrap().add(&puuid, &doc, champion_id)),
                None => *self.references_failed.entry(game_id).or_default() += 1,
            }
        }
        if read > 0 {
            self.references_changed(&puuid, &format!("{read} partie(s) lue(s)"));
        }
    }

    /// Repères complétés : enregistrés, et les détails de parties déjà ouverts seront refaits avec eux.
    fn references_changed(&self, puuid: &str, what: &str) {
        let references = self.assets.references.lock().unwrap();
        match references.save() {
            Ok(()) => eprintln!("[repères] {what} ; joueurs par poste : {}", references.summary(puuid)),
            Err(e) => eprintln!("[repères] {e}"),
        }
        self.assets.matches.lock().unwrap().clear();
    }

    /// Écran de fin du client : ses stats sont là dès la fin de la partie, l'historique ne l'a que quelques minutes
    /// plus tard. La page de fin de partie s'ouvre avec elles (Snapshot::end_game, et ses joueurs par
    /// Assets::match_details). Lues une fois ; en classée, les LP dès que ton rang compte la partie.
    pub(super) async fn read_end_of_game(&mut self, base: &str, password: &str) {
        let Some(game) = self.finished.as_ref().map(|finished| finished.game.clone()) else {
            return;
        };
        if self.finished.as_ref().is_some_and(|finished| finished.end_read) {
            self.read_end_lp(base, password, &game).await;
            return;
        }
        let Some(block) = self.get(&format!("{base}/lol-end-of-game/v1/eog-stats-block"), Some(password)).await else {
            return;
        };
        let length = block["gameLength"].as_u64().unwrap_or(0);
        if block["gameId"].as_i64() != Some(game.game_id) || length < REMAKE_SECONDS {
            return;
        }
        let Some(doc) = history::doc_from_end_of_game(&block, game.queue_id) else {
            return;
        };
        let Some(mut record) = history::record_from(&doc, self.puuid.as_deref(), self.summoner_id, game.champion_id) else {
            return;
        };
        record.champion = self.champ(base, password, record.champion_id).await.name;
        record.position.clone_from(&game.position);
        if game.skin_id / 1000 == record.champion_id {
            record.skin_id = game.skin_id;
        }
        if let Some(id) = game.opponent_id {
            record.opponent_id = id;
            record.opponent = self.champ(base, password, id).await.name;
        }
        eprintln!("[historique] partie {} : stats de l'écran de fin lues, en attendant l'historique", game.game_id);
        *self.assets.end_of_game.lock().unwrap() = Some(doc);
        self.end_game = Some(record);
        if let Some(finished) = &mut self.finished {
            finished.end_read = true;
        }
        self.read_end_lp(base, password, &game).await;
    }

    /// LP de la page de fin de partie, sans attendre l'historique : ton rang maintenant moins celui du début de la
    /// partie, dès qu'il la compte (une victoire ou une défaite de plus).
    async fn read_end_lp(&mut self, base: &str, password: &str, game: &CurrentGame) {
        if self.end_game.as_ref().is_none_or(|end| end.lp_change.is_some()) {
            return;
        }
        let (Some(queue), Some(before)) = (ranked_queue(game.queue_id), game.lp_before.as_ref().filter(|r| ladder(r).is_some())) else {
            return;
        };
        let stats = self.get(&format!("{base}/lol-ranked/v1/current-ranked-stats"), Some(password)).await;
        let after = stats.map(|stats| rank_in(&stats, queue)).filter(|after| counted(before, after));
        if let (Some(after), Some(end)) = (after, &mut self.end_game) {
            end.lp_change = lp_gap(before, &after);
        }
    }

    /// Partie finie : ses stats exactes arrivent dans l'historique du client un peu après la fin.
    /// On réessaie toutes les 5 secondes, 20 minutes au plus.
    pub(super) async fn record_finished(&mut self, base: &str, password: &str) {
        let Some(finished) = &self.finished else {
            return;
        };
        let now = Instant::now();
        if now < finished.next_try {
            return;
        }
        let game = finished.game.clone();
        if now > finished.give_up || self.history.contains(game.game_id, self.puuid.as_deref().unwrap_or_default()) {
            eprintln!("[historique] partie {} : abandon (introuvable ou déjà enregistrée)", game.game_id);
            self.finished = None;
            return;
        }
        let doc = self.get(&format!("{base}/lol-match-history/v1/games/{}", game.game_id), Some(password)).await;
        let record = doc
            .as_ref()
            .and_then(|doc| history::record_from(doc, self.puuid.as_deref(), self.summoner_id, game.champion_id));
        let (Some(doc), Some(mut record)) = (doc, record) else {
            if let Some(finished) = &mut self.finished {
                finished.next_try = now + RECORD_RETRY;
            }
            return;
        };
        // Classée : LP gagnés ou perdus = tes LP maintenant moins ceux du début de la partie, une fois que
        // ton rang compte la partie (une victoire ou une défaite de plus). D'habitude c'est déjà le cas
        // quand elle arrive dans l'historique ; sinon on l'attend un peu.
        if let (Some(queue), Some(before)) = (ranked_queue(record.queue_id), game.lp_before.as_ref().filter(|r| ladder(r).is_some())) {
            let stats = self.get(&format!("{base}/lol-ranked/v1/current-ranked-stats"), Some(password)).await;
            let after = stats.map(|stats| rank_in(&stats, queue));
            match after.filter(|after| counted(before, after)) {
                Some(after) => record.lp_change = lp_gap(before, &after),
                None => {
                    if let Some(finished) = &mut self.finished {
                        let until = *finished.lp_until.get_or_insert(now + LP_WAIT);
                        if now < until {
                            finished.next_try = now + RECORD_RETRY;
                            return;
                        }
                    }
                    eprintln!("[historique] partie {} : LP pas encore comptés, enregistrée sans", game.game_id);
                }
            }
        }
        self.finished = None;
        if record.duration < REMAKE_SECONDS {
            eprintln!("[historique] partie {} annulée (remake) : pas enregistrée", game.game_id);
            self.end_game = None;
            return;
        }
        record.champion = self.champ(base, password, record.champion_id).await.name;
        record.position = game.position;
        // Le skin joué, s'il est bien celui de ce champion.
        if game.skin_id / 1000 == record.champion_id {
            record.skin_id = game.skin_id;
        }
        if let Some(id) = game.opponent_id {
            record.opponent_id = id;
            record.opponent = self.champ(base, password, id).await.name;
        }
        // Son bilan avec les repères d'avant elle, puis ses joueurs dans les repères.
        let review = history::review_for(&doc, record.champion_id, &self.assets.references.lock().unwrap());
        if let Some(review) = review {
            record.strengths = review.good.iter().map(|point| point.key.clone()).collect();
            record.weaknesses = review.bad.iter().map(|point| point.key.clone()).collect();
        }
        if let Some(puuid) = self.puuid.clone() {
            let added = self.assets.references.lock().unwrap().add(&puuid, &doc, record.champion_id);
            if added {
                self.references_changed(&puuid, &format!("partie {} ajoutée", record.game_id));
            }
        }
        let line = format!(
            "[historique] partie {} enregistrée : {} {}, {}/{}/{}, {} CS",
            record.game_id,
            record.champion,
            if record.win { "victoire" } else { "défaite" },
            record.kills,
            record.deaths,
            record.assists,
            record.cs
        );
        // La page de fin de partie passe à la partie enregistrée (LP s'ils manquaient, bilan complet).
        self.end_game = Some(record.clone());
        match self.history.add(record, &doc) {
            Ok(()) => {
                eprintln!("{line}");
                self.profile_due = true;
            }
            Err(e) => eprintln!("[historique] {e}"),
        }
    }
}

/// Salon d'un joueur d'après ses rangs et ses 20 dernières parties (sans les parties annulées) : bilan, forme,
/// 3 champions les plus joués (à égalité, dans l'ordre de la liste) et les 10 dernières parties, de la plus
/// récente à la plus ancienne. Les noms des champions restent à remplir.
pub fn summarize(solo: Option<Rank>, flex: Option<Rank>, records: Vec<history::GameRecord>) -> Profile {
    let mut records: Vec<history::GameRecord> = records.into_iter().filter(|r| r.duration >= REMAKE_SECONDS).collect();
    let mut counts: Vec<(i64, u64, u64)> = Vec::new();
    for record in &records {
        match counts.iter_mut().find(|(id, _, _)| *id == record.champion_id) {
            Some((_, played, won)) => {
                *played += 1;
                *won += u64::from(record.win);
            }
            None => counts.push((record.champion_id, 1, u64::from(record.win))),
        }
    }
    counts.sort_by_key(|(_, games, _)| std::cmp::Reverse(*games));
    records.sort_by_key(|r| std::cmp::Reverse(r.date));
    let recent_champions = counts
        .into_iter()
        .take(3)
        .map(|(champion_id, games, wins)| {
            // Nom déjà connu si les parties l'ont (OP.GG le donne ; joueur cherché dans le client : rempli avant).
            let name = records.iter().find(|r| r.champion_id == champion_id).map(|r| r.champion.clone()).unwrap_or_default();
            RecentChampion { champion_id, name, games, wins, meta: None }
        })
        .collect();
    Profile {
        solo,
        flex,
        recent_games: records.len() as u64,
        recent_wins: records.iter().filter(|r| r.win).count() as u64,
        recent_results: records.iter().map(|r| r.win).collect(),
        last_champion_id: records.first().map_or(0, |r| r.champion_id),
        recent_champions,
        matches: records.into_iter().take(MATCHES_SHOWN).collect(),
        lp_curve: Vec::new(),
    }
}

/// Ce que le salon d'un joueur cherché montre en plus du tien, d'après ses 20 dernières parties (sans les parties
/// annulées) : ses classées solo/duo de la plus ancienne à la plus récente (sa courbe de forme) et ses champions
/// les plus joués (ses stats).
pub fn searched_extras(records: &[history::GameRecord]) -> (Vec<history::GameRecord>, Vec<history::Totals>) {
    let played = || records.iter().filter(|r| r.duration >= REMAKE_SECONDS);
    let mut ranked: Vec<history::GameRecord> = played().filter(|r| r.queue_id == 420).cloned().collect();
    ranked.sort_by_key(|r| r.date);
    (ranked, history::champion_totals(played()))
}

/// Rang d'une file dans une réponse de /lol-ranked (liste « queues », ou table « queueMap »).
/// Pas d'entrée pour cette file, ou tier « NONE » : non classé.
pub fn rank_in(stats: &Value, queue: &str) -> Rank {
    let entry = stats["queues"]
        .as_array()
        .and_then(|queues| queues.iter().find(|q| q["queueType"] == queue))
        .unwrap_or(&stats["queueMap"][queue]);
    let text = |key: &str| entry[key].as_str().unwrap_or_default().to_string();
    let tier = text("tier");
    if matches!(tier.as_str(), "" | "NONE" | "UNRANKED") {
        return Rank::default();
    }
    let division = text("division");
    let wins = entry["wins"].as_u64().unwrap_or(0);
    let losses = entry["losses"].as_u64().unwrap_or(0);
    Rank {
        tier,
        division: if division == "NA" { String::new() } else { division },
        lp: entry["leaguePoints"].as_i64().unwrap_or(0),
        wins,
        losses,
        // Le client met les défaites des autres joueurs à 0 (vérifié sur un vrai client, novembre 2026) : des
        // victoires sans aucune défaite veulent dire « défaites cachées ».
        losses_hidden: wins > 0 && losses == 0,
        record_from_opgg: false,
    }
}

/// Ton rang compte la partie finie : une victoire ou une défaite de plus, ou d'autres LP, un autre rang (le client
/// peut cacher les défaites).
fn counted(before: &Rank, after: &Rank) -> bool {
    let record = |r: &Rank| r.wins + r.losses;
    let place = |r: &Rank| (r.tier.clone(), r.division.clone(), r.lp);
    record(after) != record(before) || place(after) != place(before)
}

/// Rangs à divisions, du plus bas au plus haut.
const BELOW_MASTER: [&str; 7] = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND"];

/// Position d'un rang sur l'échelle classée, en LP depuis Fer IV 0 LP : 400 par rang, 100 par division ;
/// à partir de Maître, les LP s'ajoutent sans division. None hors classement (ou en placement).
fn ladder(rank: &Rank) -> Option<i64> {
    if matches!(rank.tier.as_str(), "MASTER" | "GRANDMASTER" | "CHALLENGER") {
        return Some(7 * 400 + rank.lp);
    }
    let tier = BELOW_MASTER.iter().position(|t| *t == rank.tier)? as i64;
    let division = ["IV", "III", "II", "I"].iter().position(|d| *d == rank.division)? as i64;
    Some(tier * 400 + division * 100 + rank.lp)
}

/// Rang d'une place sur l'échelle classée (l'inverse de `ladder`) : (rang, division, LP). Au-delà de Diamant,
/// l'échelle ne distingue pas Maître, Grand Maître et Challenger : le rang `apex` s'il en est un, sinon Maître.
fn rank_at(value: i64, apex: &str) -> (String, String, i64) {
    if value >= 7 * 400 {
        let tier = if matches!(apex, "MASTER" | "GRANDMASTER" | "CHALLENGER") { apex } else { "MASTER" };
        return (tier.to_string(), String::new(), value - 7 * 400);
    }
    let value = value.max(0);
    let division = ["IV", "III", "II", "I"][((value % 400) / 100) as usize];
    (BELOW_MASTER[(value / 400) as usize].to_string(), division.to_string(), value % 100)
}

/// Ta courbe de LP en solo/duo, de la plus ancienne partie à la plus récente : ton rang après chacune de tes
/// dernières parties classées solo/duo, retrouvé à rebours depuis ton rang actuel avec les LP gagnés ou perdus
/// que l'app a vus (`lp_change`), plus un point de départ juste avant la plus ancienne. S'arrête à la première
/// partie dont l'app ne connaît pas les LP (jouée sans elle, LP pas encore comptés) : au-delà, la courbe serait
/// fausse. `records` : de la plus récente à la plus ancienne. Vide sans partie connue.
fn lp_curve(
    solo: Option<&Rank>,
    records: &[history::GameRecord],
    lp_change: impl Fn(&history::GameRecord) -> Option<i64>,
) -> Vec<LpPoint> {
    let Some(rank) = solo else {
        return Vec::new();
    };
    let Some(mut value) = ladder(rank) else {
        return Vec::new();
    };
    let at = |value: i64, game_id: i64| {
        let (tier, division, lp) = rank_at(value, &rank.tier);
        LpPoint { value, tier, division, lp, game_id, ..Default::default() }
    };
    let mut points = Vec::new();
    for record in records.iter().filter(|r| r.queue_id == 420 && r.duration >= REMAKE_SECONDS) {
        let Some(change) = lp_change(record) else {
            break;
        };
        points.push(LpPoint {
            date: record.date,
            champion_id: record.champion_id,
            win: record.win,
            change,
            ..at(value, record.game_id)
        });
        value -= change;
    }
    if !points.is_empty() {
        points.push(at(value, 0));
    }
    points.reverse();
    points
}

/// LP gagnés (ou perdus) d'un rang à l'autre, montées et descentes de division comprises.
/// None si l'un n'est pas classé, ou si l'écart est impossible en une partie (nouvelle saison...).
fn lp_gap(before: &Rank, after: &Rank) -> Option<i64> {
    let gap = ladder(after)? - ladder(before)?;
    (gap.abs() <= 100).then_some(gap)
}
