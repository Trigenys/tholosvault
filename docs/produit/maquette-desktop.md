# tholosvault desktop — Maquette de référence

Version 1.0 · 2026-11-28 · Statut : validée (validation explicite du commanditaire, 2026-11-28).

Cette maquette est la référence visuelle et rédactionnelle de l'app desktop (`apps/desktop`, Tauri 2 + React).
Maquette interactive (privée) : https://claude.ai/artifact/YSGu6aYoEE9c5W3rYgdi5Y

## Règle de gel

Aucun écran desktop n'est implémenté sans maquette validée. Ce document lève le gel : les écrans ci-dessous
peuvent être construits. Tout écran absent de cette liste, ou tout écart visible (libellé, parcours, ordre des
étapes), exige d'abord une mise à jour de la maquette et une nouvelle validation, consignée ici.

## Écrans

| # | Écran | Contenu attendu |
|---|---|---|
| 1 | Mes archives | Tableau des archives (nom, taille, place gagnée, état « En bon état » / « À réparer », dernier contrôle), actions Ouvrir / Fermer / Réparer, « Ajouter une archive existante ». |
| 2 | Premier lancement | Accueil, installation du composant d'ouverture, première archive guidée. |
| 3 | Nouvelle archive | Assistant en 4 étapes : contenu, type de contenu, réserve de secours (3 / 5 / 10 %), récapitulatif « Ce que vous obtiendrez ». |
| 4 | Contenu d'une archive | Fichiers d'une archive, actions « Ouvrir comme lecteur », « Contrôler », « Extraire… ». |
| 5 | Contrôler l'archive | Grille de progression avec légende, liste des fichiers touchés, accès à Réparer. |
| 6 | Réparer | Source de réparation (réserve de secours ou autre copie), bilan réparés / non récupérables, copie de sécurité préalable. |
| 7 | Ouvrir comme un lecteur | Lettre du lecteur, lecture seule par défaut, archives ouvertes, aide « Impossible de fermer ? ». |
| 8 | Réglages et aide | Composant d'ouverture, performances, vie privée (statistiques désactivées par défaut), fichier de diagnostic, historique en phrases simples. |

## Vocabulaire de l'interface

L'interface parle à quelqu'un qui ne connaît pas le format. Les termes techniques restent dans le code et la CLI ;
à l'écran, ils n'apparaissent que dans des sections repliées « Détails techniques ».

| Terme technique | Libellé à l'écran |
|---|---|
| parité Reed-Solomon | réserve de secours |
| monter (mount) | ouvrir comme un lecteur |
| démonter | fermer |
| vérifier (verify, Merkle) | contrôler |
| bloc / chunk corrompu | partie abîmée, morceau manquant |
| WinFsp | composant d'ouverture |
| paramètres | réglages |
| journal / logs | historique, fichier de diagnostic |

## Revue d'une PR desktop

Une PR qui touche `apps/desktop` est comparée à cette maquette : écrans présents, libellés du tableau ci-dessus,
navigation (Mes archives, Nouvelle archive, Réglages, Aide et support). Un écart non justifié bloque la fusion.
