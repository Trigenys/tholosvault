# Répétitions des mesures scalaires (TV-RD-004)

Le rapport historique reste inchangé. Le sidecar `repetitions.json` (schéma
`tholos-bench-repetitions/1`) conserve les observations utilisées pour H4
(lectures directes, cœur et montage, ratios), H5 (temps bruts, volumes protégés,
graines, résultats de réparation, empreintes des corpus) et H9 (durées des
transferts complets, taille d'archive, graine et digest). Les observations sont
ordonnées comme dans le protocole actuel ; aucune modification des seuils.

Ces répétitions sont internes à un run ; elles ne constituent pas des processus
ni des compilations indépendantes. Les mesures H9 sont groupées par candidat,
et non randomisées. Elles restent exploratoires et ne qualifient pas le débit
sur réseau réel. Le cache OS n'est pas contrôlé. L'absence de montage ou de curl
se traduit par l'absence de la série associée, pas par zéro.

Référence : T. Kalibera, R. Jones, *Rigorous Benchmarking in Reasonable Time*,
ISMM 2013, https://kar.kent.ac.uk/33611/ — distinguer les niveaux de répétition
et allouer le budget en fonction de la variance et du coût. À poursuivre :
répéter des processus distincts sur hôte de référence, estimer l'incertitude,
et vérifier indépendamment les ratios dérivés. Les mesures déterministes de
taille ne nécessitent pas artificiellement plusieurs répétitions identiques.
