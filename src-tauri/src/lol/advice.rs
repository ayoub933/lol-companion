//! Aide au choix en sélection : contres de ton adversaire, partenaires, tes meilleurs choix et bans
//! conseillés.

use super::*;

/// Contres proposés en sélection (les champions qui battent le mieux ton adversaire).
const COUNTERS_SHOWN: usize = 10;

/// Tes meilleurs choix proposés en sélection (tes champions à ton poste).
const BEST_SHOWN: usize = 5;

/// Bans conseillés : au plus 2 champions qui battent le tien, complétés par les plus forts de ton poste.
const BANS_SHOWN: usize = 3;

const BAN_COUNTERS: usize = 2;

/// Un de tes champions à ton poste, pour « Tes meilleurs choix ».
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BestPick {
    pub champion_id: i64,
    pub name: String,
    /// Tes parties et victoires avec lui à ce poste (parties suivies par l'app et ta liste du client).
    pub games: u64,
    pub wins: u64,
    /// Son tier OP.GG à ce poste (0 : pas classé) et ses victoires à ce poste.
    pub tier: u8,
    pub position_rate: f64,
    /// Ses victoires contre ton adversaire direct sur OP.GG, et ses parties contre lui (None : duel inconnu).
    pub versus_rate: Option<f64>,
    pub versus_games: u64,
    /// Ton bilan contre ton adversaire direct avec lui (parties suivies par l'app).
    pub duel_games: u64,
    pub duel_wins: u64,
}

/// Avant de verrouiller : les champions qui battent ton adversaire direct,
/// et ceux qui vont le mieux avec ton partenaire (ton jungler, ou ton duo du bas).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PickHelp {
    pub opponent: String,
    pub counters: Vec<opgg::Pick>,
    pub partner: String,
    pub synergies: Vec<opgg::Pick>,
    /// true tant qu'une réponse d'OP.GG manque encore.
    pub pending: bool,
}

/// Pendant les bans : qui bannir, d'abord contre ton champion (survolé ou choisi), puis d'après le classement
/// d'OP.GG de ton poste.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BanHelp {
    /// Ton champion ; vide tant que tu n'en as pas survolé.
    pub champion: String,
    /// Ton poste ("top", "jungle", "mid", "adc", "support").
    pub position: String,
    pub bans: Vec<BanPick>,
    /// true tant qu'une réponse d'OP.GG manque encore.
    pub pending: bool,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BanPick {
    pub champion_id: i64,
    pub name: String,
    /// true : il bat ton champion (`win_rate` = ses victoires contre lui) ; false : parmi les plus forts de ton
    /// poste (`win_rate` = ses victoires à ce poste, `tier` son tier).
    pub counter: bool,
    pub win_rate: f64,
    pub games: u64,
    pub tier: u8,
}

impl Tracker {
    /// Une seule question à OP.GG par tour (la suivante au tour d'après), pour que l'interface reste réactive.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn pick_help(
        &mut self,
        base: &str,
        password: &str,
        position: &str,
        mode: &str,
        opponent: Option<&opgg::Champ>,
        partner: Option<(i64, &str)>,
        taken: &[i64],
    ) -> Option<PickHelp> {
        if opponent.is_none() && partner.is_none() {
            return None;
        }
        // Les meilleurs, sans les champions déjà pris ou bannis.
        let free = |list: &[opgg::Pick], count: usize| -> Vec<opgg::Pick> {
            list.iter().filter(|p| !taken.contains(&p.champion_id)).take(count).cloned().collect()
        };
        let mut help = PickHelp::default();
        let mut asked = false;
        if let Some(opponent) = opponent {
            help.opponent = opponent.name.clone();
            match self.help_of(opponent, position, mode, &mut asked).await {
                Some(found) => {
                    // Les 10 qui le battent le mieux ; en attendant (ou si OP.GG ne la donne pas), les 3 de l'analyse.
                    let all = self.counters_of(base, password, opponent, &found, position, &mut asked).await;
                    help.pending |= all.is_none();
                    let list = all.as_deref().filter(|all| !all.is_empty()).unwrap_or(&found.counters);
                    help.counters = free(list, COUNTERS_SHOWN);
                }
                None => help.pending = true,
            }
        }
        if let Some((id, partner_position)) = partner {
            let partner = self.champ(base, password, id).await;
            help.partner = partner.name.clone();
            match self.help_of(&partner, partner_position, mode, &mut asked).await {
                Some(found) => help.synergies = free(found.synergies.get(position).map(Vec::as_slice).unwrap_or_default(), 3),
                None => help.pending = true,
            }
        }
        Some(help)
    }

    /// Tes meilleurs choix : tes champions à ce poste (voir History::champions_at), sans ceux déjà pris ou bannis,
    /// du plus joué au moins joué, puis par ton % de victoires, puis par leurs victoires contre ton adversaire
    /// direct sur OP.GG. Avec, pour chacun, son tier et ses victoires à ce poste, et contre ton adversaire. Rien de
    /// nouveau à demander : la liste des contres (« Contre X ») et le classement du poste sont déjà en mémoire.
    pub(super) async fn best_picks(
        &mut self,
        base: &str,
        password: &str,
        position: &str,
        opponent: Option<&opgg::Champ>,
        taken: &[i64],
    ) -> Vec<BestPick> {
        let pool = self.history.champions_at(self.puuid.as_deref(), position, &self.recent_records);
        if pool.is_empty() {
            return Vec::new();
        }
        let ranked: HashMap<i64, (u8, f64)> = self
            .lane_meta(base, password)
            .await
            .and_then(|meta| meta.get(position))
            .map(|list| list.iter().map(|c| (c.champion_id, (c.tier, c.win_rate))).collect())
            .unwrap_or_default();
        let versus: HashMap<i64, (f64, u64)> = opponent
            .and_then(|o| self.counters_cache.get(&(o.id, position.to_string())))
            .map(|list| list.iter().map(|p| (p.champion_id, (p.win_rate, p.games))).collect())
            .unwrap_or_default();
        let mut picks: Vec<BestPick> = pool
            .into_iter()
            .filter(|(id, _, _)| !taken.contains(id))
            .map(|(id, games, wins)| {
                let (tier, position_rate) = ranked.get(&id).copied().unwrap_or((0, 0.0));
                let duel = versus.get(&id).copied();
                let (duel_games, duel_wins) =
                    opponent.map_or((0, 0), |o| self.history.versus(self.puuid.as_deref(), id, o.id));
                BestPick {
                    champion_id: id,
                    games,
                    wins,
                    tier,
                    position_rate,
                    versus_rate: duel.map(|(rate, _)| rate),
                    versus_games: duel.map_or(0, |(_, games)| games),
                    duel_games,
                    duel_wins,
                    ..Default::default()
                }
            })
            .collect();
        let rate = |p: &BestPick| p.wins as f64 / p.games.max(1) as f64;
        picks.sort_by(|a, b| {
            b.games
                .cmp(&a.games)
                .then(rate(b).total_cmp(&rate(a)))
                .then(b.versus_rate.unwrap_or(0.0).total_cmp(&a.versus_rate.unwrap_or(0.0)))
        });
        let mut best: Vec<BestPick> = picks.into_iter().take(BEST_SHOWN).collect();
        for pick in &mut best {
            pick.name = self.champ(base, password, pick.champion_id).await.name;
        }
        best
    }

    /// Liste complète des contres de ton adversaire (gardée en mémoire). OP.GG la donne avec un guide
    /// de couloir, qui demande un duel : on prend son premier contre de l'analyse, un duel courant.
    /// None : question remise au tour suivant (`asked`).
    #[allow(clippy::too_many_arguments)]
    async fn counters_of(
        &mut self,
        base: &str,
        password: &str,
        opponent: &opgg::Champ,
        help: &opgg::Help,
        position: &str,
        asked: &mut bool,
    ) -> Option<Vec<opgg::Pick>> {
        let key = (opponent.id, position.to_string());
        if let Some(found) = self.counters_cache.get(&key) {
            return Some(found.clone());
        }
        let Some(first) = help.counters.first() else {
            return Some(Vec::new());
        };
        if *asked {
            return None;
        }
        *asked = true;
        let against = self.champ(base, password, first.champion_id).await;
        // En cas d'échec, on garde une liste vide (les 3 de l'analyse restent affichés) pour ne pas redemander.
        let found = match self.opgg.counters(opponent, &against, position).await {
            Ok(found) => {
                eprintln!("[aide] {} {position} : {} contres (liste complète)", opponent.name, found.len());
                found
            }
            Err(e) => {
                eprintln!("[aide] {} {position}, liste des contres : {e}", opponent.name);
                Vec::new()
            }
        };
        self.counters_cache.insert(key, found.clone());
        Some(found)
    }

    /// Contres et partenaires d'OP.GG, gardés en mémoire. None : question remise au tour suivant (`asked`).
    async fn help_of(&mut self, champ: &opgg::Champ, position: &str, mode: &str, asked: &mut bool) -> Option<opgg::Help> {
        let key = (champ.id, position.to_string(), mode.to_string());
        if let Some(found) = self.help_cache.get(&key) {
            return Some(found.clone());
        }
        if *asked {
            return None;
        }
        *asked = true;
        // En cas d'échec, on garde une aide vide pour ne pas redemander à chaque tour.
        let found = match self.opgg.help(champ, position, mode).await {
            Ok(found) => {
                eprintln!("[aide] {} {position} : {} contres, {} postes de partenaires", champ.name, found.counters.len(), found.synergies.len());
                found
            }
            Err(e) => {
                eprintln!("[aide] {} {position} : {e}", champ.name);
                opgg::Help::default()
            }
        };
        self.help_cache.insert(key, found.clone());
        Some(found)
    }

    /// Bans conseillés : d'abord les champions qui battent le tien à ton poste (s'ils gagnent plus d'une partie
    /// sur deux contre lui), puis les mieux classés de ton poste sur OP.GG. Jamais un champion déjà banni ou pris
    /// (`avoid`), ni un de ton équipe, survolé ou choisi. Une seule question à OP.GG par tour pour les contres.
    pub(super) async fn ban_help(
        &mut self,
        base: &str,
        password: &str,
        mine: Option<i64>,
        position: &str,
        mode: &str,
        avoid: &[i64],
    ) -> BanHelp {
        let mut help = BanHelp { position: position.to_string(), ..Default::default() };
        let mut asked = false;
        if let Some(id) = mine {
            let champ = self.champ(base, password, id).await;
            help.champion = champ.name.clone();
            match self.help_of(&champ, position, mode, &mut asked).await {
                Some(found) => {
                    let all = self.counters_of(base, password, &champ, &found, position, &mut asked).await;
                    help.pending |= all.is_none();
                    let list = all.as_deref().filter(|all| !all.is_empty()).unwrap_or(&found.counters);
                    let counters = list.iter().filter(|p| p.win_rate > 0.5 && !avoid.contains(&p.champion_id));
                    help.bans.extend(counters.take(BAN_COUNTERS).map(|p| BanPick {
                        champion_id: p.champion_id,
                        name: p.name.clone(),
                        counter: true,
                        win_rate: p.win_rate,
                        games: p.games,
                        tier: 0,
                    }));
                }
                None => help.pending = true,
            }
        }
        let Some(list) = self.lane_meta(base, password).await.and_then(|meta| meta.get(position)) else {
            return help;
        };
        let free: Vec<BanPick> = list
            .iter()
            .filter(|c| c.champion_id > 0 && !avoid.contains(&c.champion_id))
            .filter(|c| !help.bans.iter().any(|b| b.champion_id == c.champion_id))
            .take(BANS_SHOWN.saturating_sub(help.bans.len()))
            .map(|c| BanPick {
                champion_id: c.champion_id,
                name: c.name.clone(),
                counter: false,
                win_rate: c.win_rate,
                games: c.play,
                tier: c.tier,
            })
            .collect();
        help.bans.extend(free);
        help
    }
}
