# Architecture d'Atlas

Ce document explique les choix techniques, ce qui est en place, et les limites connues.

## Vue d'ensemble

```
┌────────────────────────────┐      ┌───────────────────────────┐
│ Interface (React + TS)     │      │ Serveur MCP (phase 5)     │
│ src/                       │      │ atlas.exe --mcp           │
└─────────────┬──────────────┘      └─────────────┬─────────────┘
              │ commandes Tauri                   │ outils MCP
              ▼                                   ▼
        ┌─────────────────────────────────────────────┐
        │ atlas-core (Rust) : crates/atlas-core       │
        │ règles métier, journal, versions, recherche │
        └──────────────────────┬──────────────────────┘
                               ▼
                 Documents\Atlas\atlas.db (SQLite)
                 Documents\Atlas\medias\
                 Documents\Atlas\sauvegardes\
```

**Une seule logique métier.** L'interface et le futur serveur MCP passent tous deux par `atlas-core`. Une règle (par exemple : une IA ne peut pas supprimer définitivement) n'existe donc qu'à un endroit, et s'applique partout.

## Choix techniques

| Domaine | Choix | Pourquoi |
| --- | --- | --- |
| Application | Tauri 2 | Installateur léger (quelques Mo), utilise WebView2 déjà présent dans Windows 11, accès natif (zone de notification, démarrage, notifications). |
| Logique et données | Rust + SQLite (`rusqlite`, SQLite intégré) | Base unique, fiable, lisible par d'autres outils ; aucune installation séparée. |
| Recherche | SQLite FTS5, insensible aux accents | « egypte » trouve « Égypte » ; recherche par préfixe. |
| Interface | React 18, TypeScript strict, Vite | Écosystème mûr, typage complet. |
| Éditeur | TipTap 2 (ProseMirror) | Éditeur par blocs éprouvé ; documents stockés en JSON structuré, convertible en Markdown. |
| Police | Inter, intégrée à l'application | Fonctionne hors ligne. |

## Modèle de données (v1)

| Table | Rôle |
| --- | --- |
| `pages` | Tout contenu rédigé (note, et plus tard fiche de culture, cours, chapitre…). `space` indique l'espace ; `content` est le document JSON ; `content_text` sert à la recherche ; `deleted_at` = corbeille. |
| `page_versions` | Versions précédentes : au plus une toutes les 10 minutes de modification, et **toujours** avant une modification par une IA. Restaurer une version conserve d'abord l'état courant. |
| `media` | Images et pièces jointes copiées dans `medias\`, nommées `<uuid>.<ext>`. |
| `settings` | Réglages (thème, accent, préférences), en clé → JSON. |
| `change_log` | Journal de toutes les modifications : qui (`user`, `ai:claude`, `system`), quoi, état avant/après. Base du futur « Journal de l'IA » et de l'annulation en un clic. |
| `pages_fts` | Index de recherche plein texte, tenu à jour par déclencheurs. |

### Ajouts de la v2 (organisation)

| Table | Rôle |
| --- | --- |
| `habits` | Les actions (« Marcher »…) et leur rythme : tous les jours, certains jours, une seule fois. Archiver une action la retire des jours suivants sans effacer son historique. |
| `habit_logs` | Une ligne par action et par jour. **Source unique** : le tableau de bord, Mon quotidien, le calendrier et les statistiques la lisent tous. Remplace « Mon rythme » et « Suivi quotidien » de Notion sans doublon. |
| `day_notes` | Le petit mot du jour, privé (seule la personne peut l'écrire ; jamais exposé à une IA). Une version longue peut être ouverte comme page de l'espace `journal`. |
| `inbox` | Le pense-bête. Ranger une note crée une page et retire la note du pense-bête sans l'effacer. |
| `events` | L'agenda, en dates locales. Répétition hebdomadaire, mensuelle (31 → dernier jour du mois) ou annuelle. `notified_for` garantit qu'une occurrence n'est rappelée qu'une fois ; un rappel manqué depuis plus de 6 h (PC éteint) n'est pas envoyé en retard. |

Les rappels sont vérifiés toutes les 30 secondes par Atlas, y compris réduit près de l'horloge, et envoyés comme notifications Windows. La capture rapide (`Ctrl+Alt+N`) est un raccourci global.

### Ajouts de la v3 (connaissances)

| Table | Rôle |
| --- | --- |
| `domains` | Domaines et sous-domaines du carnet, créés librement. Supprimer un sous-domaine renvoie ses fiches au domaine parent. |
| `statuses` | Statuts modifiables (À explorer, En cours, Terminé…). « Terminé » reste toujours modifiable. |
| `culture_cards` | Propriétés d'une fiche (la fiche est une page de l'espace `culture`) : format Panorama/Dossier/Focus, domaine, statut, date, période en années (négatives = av. J.-C.) pour la frise. |
| `page_relations` | Fiches reliées explicitement (relation symétrique). |
| `page_links` | Liens écrits dans le texte avec `[[`, recalculés à chaque enregistrement : ce sont les liens retour (« Mentionnée dans… »). |
| `theme_categories`, `themes` | La banque de thèmes. « Explorer ce sujet » crée la fiche et mémorise son lien : une idée ne peut produire qu'une fiche, jamais de doublon. |

**Imports Notion.** La banque de thèmes est lue côté Rust (`parse_theme_bank`, testé sur l'export réel : 391 idées, 27 catégories) avec prévisualisation et détection des doublons. Une fiche du carnet est convertie côté interface : Markdown → HTML (`marked`) → document de l'éditeur (`@tiptap/html`), images comprises si elles sont sélectionnées.

**Affichages de l'éditeur.** Les encadrés et les liens internes utilisent des affichages ProseMirror natifs (sans React) : c'est plus robuste lors des changements de page.

Les migrations sont numérotées (`PRAGMA user_version`) et appliquées au démarrage dans une transaction. Une migration publiée n'est jamais modifiée.

**Préparé pour la synchronisation.** Identifiants UUID, dates de modification partout, journal des changements : ces trois éléments rendent possible une synchronisation future (iPad, second PC) sans refonte.

### Ajouts de la v4 (apprentissages)

| Table | Rôle |
| --- | --- |
| `subjects` | Matières (Anglais créée d'office, marquée comme langue). |
| `course_meta` | Propriétés d'un cours (page de l'espace `cours`) : matière, type, statut, dernière révision, dossier parent. |
| `sessions`, `session_courses` | Séances : prévues (avec `queue_pos`, la file du programme) ou faites (compte rendu complet en champs texte). Marquer « faite » la sort de la file. |
| `proposals`, `notepad`, `review_notions` | Propositions de l'élève, bloc-notes lu en début de séance, notions à revoir. |
| `error_log` | Journal d'erreurs : une même erreur incrémente un compteur au lieu de se dupliquer. |
| `assessments` | Niveau CECRL par compétence, toujours daté et justifié (10 caractères minimum). |
| `decks`, `cards` | Flashcards. Un paquet peut être lié à une page : ses cartes `page` suivent les tableaux de vocabulaire, les cartes `manual` ne sont jamais touchées. Révision espacée simple (intervalles 1, 3, puis × facilité). |
| `books`, `chapters` | Lectures ; un chapitre est une page de l'espace `lecture`. |

`learning_context()` rassemble tout ce qu'une IA doit savoir avant une séance : c'est ce que copie « Préparer ma séance » et ce que renverra le serveur MCP en phase 5. Les données Notion (séances, programme, chapitre 1 de Sherlock Holmes) sont intégrées au binaire et importées une seule fois.

### Ajouts de la v5 (IA)

**Serveur MCP.** Le même exécutable lancé avec `--mcp` devient un serveur MCP (JSON-RPC, une ligne par message sur l'entrée et la sortie standard), sans fenêtre. Il ouvre la même base SQLite (mode WAL, attente de verrou de 5 s) que l'application, qui peut tourner en même temps. Le protocole et les outils sont dans `atlas-core/src/mcp.rs`, testés sans processus. « Connecter Claude » ajoute l'entrée `atlas` dans `claude_desktop_config.json` (dossier `%APPDATA%\Claude`, et celui de la version Microsoft Store s'il existe) en passant `ATLAS_DATA_DIR`, sans toucher au reste du fichier (copie de sécurité `claude_desktop_config.avant-atlas.json`).

**Markdown.** L'IA écrit en Markdown ; `markdown.rs` le convertit en document de l'éditeur (titres, listes, cases à cocher, tableaux, encadrés `> [!NOTE]`, liens `[[Page]]`) et inversement pour la lecture.

**Autorisations.** Réglage `aiPermissions` : aucun, lecture ou écriture pour anglais, culture, notes, pense-bête, calendrier, quotidien. L'espace `journal` (petit mot du jour) n'est jamais exposé.

| Table | Rôle |
| --- | --- |
| `ai_actions` | Journal de l'IA : résumé, détails lisibles et liste d'opérations inverses (`UndoOp`). « Annuler » les rejoue à l'envers. Une page est versionnée avant chaque modification par l'IA. |

L'application surveille ce journal toutes les 2 secondes et rafraîchit l'interface quand une IA a écrit depuis l'extérieur. Une page ouverte est rechargée si aucune saisie n'est en cours.

**Compte rendu collé.** `parse_report_text` lit un bloc ```atlas (JSON) ; le même `SessionReport` sert à l'outil MCP `save_session_report`.

## Images

Une page stocke une image sous la forme `atlas-media:<fichier>`, indépendante de l'emplacement du dossier. L'application la sert via un protocole interne (`http://atlas.localhost/media/<fichier>` sous Windows). Le serveur de fichiers refuse tout nom qui n'est pas un simple `<uuid>.<ext>` d'un type autorisé : aucun accès possible en dehors de `medias\`.

## Sécurité et confidentialité

- Aucune connexion réseau n'est faite par Atlas.
- Politique de sécurité du contenu stricte : seules les images (y compris distantes, pour les liens collés) et les vidéos YouTube/Vimeo intégrées sont autorisées.
- Les actions venant de l'interface sont attribuées à `user` ; seules elles peuvent supprimer définitivement.

## Démarrage et fenêtre

- Une seule instance : relancer Atlas ramène la fenêtre existante.
- Lancement automatique avec Windows activé au premier démarrage (désactivable) ; Atlas démarre alors réduit (`--minimized`).
- Fermer la fenêtre la réduit près de l'horloge (désactivable) ; « Quitter » dans le menu de l'icône ferme vraiment.
- Sauvegarde automatique quotidienne au démarrage, 14 conservées.

## Données de démonstration

La variable d'environnement `ATLAS_DATA_DIR` permet de lancer Atlas sur un autre dossier. Les données de test ne sont jamais mélangées aux vraies.

### Ajouts de la v6 (fiabilité)

**Mises à jour.** Extension `updater` de Tauri : Atlas lit `latest.json` dans la dernière version publiée sur GitHub (dépôt public). Les installateurs sont signés avec une clé dont la partie privée est dans les secrets du dépôt (`TAURI_SIGNING_PRIVATE_KEY` et son mot de passe) ; la clé publique est dans `tauri.conf.json`. Sans cette clé, impossible de publier une mise à jour acceptée par les Atlas installés : la garder précieusement. Seul l'installateur NSIS est produit.

**Restauration.** `restore_backup` vérifie la sauvegarde (`PRAGMA quick_check`), sauvegarde l'état courant (`atlas_avant-restauration_…`), recopie la sauvegarde dans la connexion ouverte avec l'API de sauvegarde de SQLite, puis applique les migrations manquantes. L'interface se recharge ensuite.

**Exports.** `export.rs` : ZIP avec `pages/<espace>/<titre>.md`, `medias/`, `atlas.json` (toutes les tables sauf l'index de recherche) et un `LISEZMOI.txt`. Les images `atlas-media:` deviennent des chemins relatifs.

**Fichiers joints.** Nœud `fileAttachment` (PDF, Word, Excel, PowerPoint, texte, EPUB, audio) : une carte dans la page qui ouvre le fichier avec l'application de Windows (commande `media_open`, limitée au dossier `medias`).

## Limites connues (v0.6)

- **Application non signée** : avertissement Windows au premier lancement. Une signature de code coûte environ 100 à 300 € par an ; inutile pour un usage personnel.
- **Premier bloc d'une page** : la poignée de déplacement n'apparaît pas sur le tout premier paragraphe (limite de l'extension) ; on peut déplacer les autres blocs au-dessus.
- **Tableaux** : ils ne se déplacent pas encore avec la poignée.
- **Vue graphique des liens** (façon Obsidian) : plus tard.
- **Rappels** : envoyés seulement si Atlas tourne (c'est le cas par défaut, lancé au démarrage de Windows). Un clic sur la notification n'ouvre pas encore l'événement.
- **Répétitions** : une modification s'applique à toutes les occurrences (pas encore d'exception pour une seule date).
- Les images collées depuis un site web sous forme de données intégrées sont conservées telles quelles dans la page plutôt que copiées dans `medias\`.
