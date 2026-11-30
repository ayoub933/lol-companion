# LoL Companion : règles du projet

App compagnon League of Legends (comme Porofessor / U.GG) : Tauri 2, Rust (`src-tauri/src`) et
HTML/CSS/JS sans framework (`src/`), pour Windows (WebView2). Installée depuis les releases GitHub avec mise à
jour automatique : des amis l'utilisent aussi. Le README (en français) décrit chaque fonction ; sa section
« Où est quoi » donne le rôle de chaque fichier.

## Échanges

- Toujours répondre en français.
- Demander les informations manquantes quand c'est nécessaire, avant de se lancer.
- Pour une information à chercher : sources fiables, citées.
- Pas de sur-ingénierie : faire ce qui est demandé, sans fichiers ni architecture en plus.
- Pour un conseil, donner plusieurs options à comparer, pas une seule.
- Demander avant de supprimer un fichier (sauf ses propres fichiers temporaires).

## Après chaque changement demandé

1. Vérifier : `cargo clippy --all-targets` sans avertissement et `cargo build` (dans `src-tauri`) ; pour
   l'interface, lancer l'app et regarder (elle s'adapte à la fenêtre par un zoom depuis 1280 × 720 : rien ne
   doit déborder ni se couper, en petit comme en grand).
2. Mettre à jour le README si le changement se voit dans l'app.
3. Commit (message en français qui dit ce qui change) puis push sur `main`, sans attendre qu'on dise « push ».

Une autre session Claude (dans le cloud) travaille aussi sur ce dépôt : toujours `git pull` avant de commencer.

## « publie »

Seulement quand on dit « publie » (ou `/publie`) : suivre le skill `publie` (`.claude/skills/publie/SKILL.md`).
Pour toute fonction qui lit OP.GG : le skill `opgg` résume ses outils, ses champs et ses pièges.

## Organisation du code

- Rust : `src-tauri/src/lol/` est rangé par fonction (voir la carte en tête de `lol/mod.rs`) ; ce qui ne sert
  qu'à un fichier y reste privé, le reste est `pub(super)`.
- Interface : un fichier par écran dans `src/js/` et `src/css/`. Les scripts sont classiques (pas de modules) et
  partagent la portée globale : ils ne font que déclarer, tout ce qui s'exécute au chargement est dans
  `js/main.js` (chargé en dernier). L'ordre des feuilles de style dans `index.html` compte (cascade).

## Contraintes

- Garder la RAM, le processeur et le GPU bas : rien qui tourne en continu sans raison, peser le pour et le
  contre de chaque ajout (demandes réseau, données gardées en mémoire, animations).
- Rust : pas de let-chains (`if let … && …`) ; utiliser par exemple `.filter(…)` ou `take_if` avec un seul
  `if let`.
- Commentaires, textes de l'interface et messages du terminal en français, comme le reste du code.
- Ne jamais désactiver la vérification TLS : l'app n'accepte le certificat du client LoL que pour 127.0.0.1.
- Ne jamais mettre la clé privée de signature des mises à jour dans le dépôt ; ne pas changer la clé publique
  ni les adresses de mise à jour de `tauri.conf.json`.

## Lancer et tester

- `cd src-tauri` puis `cargo run` (la première compilation prend quelques minutes). Fermer avant l'app
  LoL Companion installée, pour ne pas en avoir deux en même temps.
- Données : client LoL (lockfile, API locale), partie en cours (API Live Client, 127.0.0.1:2999), OP.GG (MCP
  `https://mcp-api.op.gg/mcp`). OP.GG arrondit ses % au centième : calculer le % de victoires sur les parties
  et les victoires quand il les donne.
