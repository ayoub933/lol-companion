---
name: opgg
description: Fiche sur les données d'OP.GG (serveur MCP) : outils, champs, arrondis, limites. À lire avant d'ajouter ou de modifier une fonction qui lit OP.GG (src-tauri/src/opgg.rs, search.rs, lol.rs).
user-invocable: false
---

# OP.GG (serveur MCP)

- Adresse : `https://mcp-api.op.gg/mcp` (la variable `OPGG_MCP_URL` la remplace, pour un faux serveur en
  développement). Échange MCP en HTTP : `initialize`, en-tête `mcp-session-id`, `notifications/initialized`, puis
  `tools/call`. Les réponses sont du texte « à classes » (`class X: champ1,champ2` puis `X(…)`), converti en JSON
  par `to_json_doc` dans `opgg.rs`.
- Toujours passer `lang` (`LANG`) et `client_app` (`APP`). `desired_output_fields` est une liste fermée, donnée
  par la description de chaque outil : n'en demander qu'une partie, jamais un champ inventé.
- Noms de champions au format d'OP.GG (`AHRI`, `TWISTED_FATE`…) : `name_of` / `opgg_name`.
- Postes : `top`, `jungle`, `mid`, `adc`, `support`.
- Un seul échange à la fois par client (`Mutex`) : lire au fur et à mesure, garder les réponses en mémoire
  (3 h pour les classements), ne jamais redemander en boucle.

## Outils utiles

- `lol_list_lane_meta_champions` (`position`, ou `all` pour les 5 en une demande) : classement d'un poste.
  Champs : `champion`, `is_rip`, `tier` (1 OP … 5 faible), `rank`, `rank_prev_patch`, `play`, `win`, `win_rate`,
  `pick_rate`, `ban_rate`, `role_rate`, `kda`, `kill`. Pas de filtre de rang : tous rangs confondus.
- `lol_get_champion_analysis` (`champion`, `position`, `game_mode`, `tier`) : stats par poste, build, runes,
  3 champions qui le battent (`weak_counters`), 3 qu'il bat (`strong_counters`), 3 partenaires par poste
  (`synergies`). Seul outil avec un filtre de rang (`tier`, voir la constante `TIER`).
- `lol_get_lane_matchup_guide` (`position`, `my_champion`, `opponent_champion`) : donne aussi la liste complète
  des duels du champion (`data.counters`, avec `play`/`win`), quel que soit l'adversaire. Réponse lourde, sans
  filtre de champs.
- `lol_get_champion_synergies` (`champion`, `my_position`, `synergy_position`) : 10 partenaires, classés par le
  score d'OP.GG (pas par % de victoires). Petite réponse.
- Autres : profil et parties d'un joueur (`lol_get_summoner_profile`, `lol_list_summoner_matches`,
  `lol_get_summoner_game_detail`), meilleurs joueurs d'un champion (`lol_list_champion_leaderboard`), listes de
  champions et d'objets, skins en promotion, esport.

## Pièges

- Les % sont arrondis au centième (0,51 pour 51,3 %) : calculer le % de victoires avec `play` et `win`
  (`exact_win_rate`) quand ils sont là. Pick et bans n'ont pas de nombres bruts : les afficher en entier
  (« < 1 % » sous 0,5 %).
- Le tier d'OP.GG ne suit pas que le % de victoires : le pick et les bans comptent aussi.
- Les champions retirés (`is_rip`) sont écartés du classement.
- Pas de moyennes de jeu par champion, poste ou rang (CS, vision, participation aux kills, balises, dégâts) :
  les outils de champions ne donnent que % de victoires, pick, bans, KDA, kills et nombre de parties (vérifié
  sur `tools/list` le 30/11/2026). Les moyennes d'un joueur, elles, existent : `lol_get_summoner_profile`,
  `data.summoner.ranked_most_champions.my_champion_stats[]` (classées solo/duo de la saison, par champion) avec
  `play`, `game_second` et `basic.{cs,kill_participation,damage_participation,vision_score,vision_ward,…}`.
  Ce sont des totaux sur `play` parties (`kill_participation` et `damage_participation` : sommes de fractions,
  ex. 606,76 sur 1 309 parties = 46 %). Vide pour un compte sans classées cette saison.
