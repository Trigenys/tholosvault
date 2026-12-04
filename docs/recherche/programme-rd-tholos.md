# Programme R&D Tholos : CDC, Repair, Stream, Compress, FS

Statut : **proposé** (audit du 2026-12-04). Ce document cadre la recherche ; il ne modifie pas le format.
Toute entrée dans une future `spec-v2.md` passe par la porte TV-RD-030 et par un ADR.

## Principe directeur

Pas cinq sous-projets qui réinventent chacun leur représentation des données : cinq moteurs construits sur une
même couche logique stable.

- **Identité logique** (stable) : fichiers → séquence de chunks, `ChunkId = BLAKE3(clair)`, profil CDC explicite.
- **Disposition physique** (adaptable) : regroupement des chunks en *extents*, codec, dictionnaire, offsets,
  groupes de parité, emplacement distant, cache.

La disposition physique peut évoluer sans toucher l'identité logique. Conséquence : on ne rend **pas** les
frontières CDC dépendantes des traces d'accès (on perdrait déduplication inter-versions, cache partagé,
réparation et delta) ; l'adaptation aux traces se fait au niveau du *packing* en extents.

```text
octets → CDC stable (identité) → chunks A B C D → packing adaptatif (extents A+B, C+D) → codec + parité + stockage + réseau
```

## Vérification de l'audit contre le dépôt (2026-12-04)

| Constat | Vérifié | Suite |
|---|---|---|
| README : « format stable par version » alors que `spec-v1.md` est « brouillon, non publié » | oui | README corrigé dans la même PR |
| README : montage (FUSE/WinFsp) en feuille de route alors que `vault-mount` et `tholos mount` existent | oui | idem |
| README : « lecture par plage » en étape suivante alors que `read_range` / `tholos cat` existent | oui | idem |
| MSRV : workspace `1.80`, mais `vault-cli`, `vault-mount`, `vault-fetch*`, `vault-api` en `1.85` | oui | MSRV par composant documentée dans le README ; décision globale → TV-RD-001 |
| `bench/results/ci.json` est un instantané historique (`git_rev` 78aa77a), pas la mesure courante | oui | ne pas citer ses chiffres comme actuels (TV-RD-004) |

Chiffres de l'instantané suivi (historiques, non extrapolables) : H1, H2, H3, H5 supportées ; H4 réfutée sur le
débit du montage (cœur ≈ 0,95, montage ≈ 0,26 pour une cible 0,70, voir ADR-0004) ; H6–H8 non mesurées ;
H9 respecte les invariants de correction mais son ratio de débit HTTP (≈ 0,018 pour 0,90 non bloquant) n'est pas
interprétable avec ce protocole (ADR-0008).

## Définitions de sécurité à garder séparées

- **Intégrité** : ces octets sont-ils ceux attendus ? (BLAKE3, Merkle, CRC — si la valeur attendue est fiable.)
- **Authenticité** : qui a publié ces octets ? Une racine reçue du même serveur que l'archive n'en donne aucune :
  il faut une signature ou une racine obtenue par un canal de confiance.
- **Confidentialité** : hors périmètre actuel de `vault-core`. Le chiffrement n'est pas un simple codec : la
  déduplication inter-utilisateurs révèle l'égalité des contenus (cf. DupLESS).
- **Parité ≠ sauvegarde** : elle répare des dommages locaux, pas la perte du support, un effacement, un
  rançongiciel ou une erreur logique répliquée. À dire dans l'API, le CLI et la documentation produit.

### Modèle de menace commun aux cinq moteurs

Archive tronquée ; octets corrompus ; serveur malveillant ; objet modifié entre deux requêtes `Range` ; cache
local partiellement corrompu ; métadonnées de parité corrompues ; tailles, chemins ou recettes hostiles ;
bombe de décompression ; collision simulée en test ; locataire A qui cherche à déduire un contenu du locataire B.
Conséquence : **pas de déduplication globale par défaut sur des données personnelles** (SchoolOS : isolement par
établissement).

## Contrats proposés (indicatifs)

Cœur synchrone et déterministe, indépendant de Tokio ; le réseau enveloppe ces primitives.

```rust
pub struct ChunkId([u8; 32]);
pub struct ChunkProfileId(u32);
pub struct ChunkRef { pub id: ChunkId, pub clear_len: u32, pub logical_offset: u64 }
pub struct ExtentRef { pub id: ExtentId, pub codec: CodecId, pub stored_offset: u64, pub stored_len: u32, pub chunks: Range<u32> }

pub trait ManifestView { fn chunk_profile(&self) -> ChunkProfileId; fn chunk(&self, i: u32) -> Option<&ChunkRef>; fn extent_for_chunk(&self, i: u32) -> Option<&ExtentRef>; }
pub trait ReadAt { fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<usize>; }
pub trait ChunkStore { fn contains(&self, id: &ChunkId) -> Result<bool>; fn get(&self, id: &ChunkId) -> Result<Option<Bytes>>; fn put_verified(&self, id: ChunkId, b: Bytes) -> Result<()>; }

#[async_trait]
pub trait RemoteBlobSource { async fn len(&self) -> Result<u64>; async fn read_range(&self, r: Range<u64>, v: Option<&RepresentationValidator>) -> Result<Bytes>; }
```

HTTP : `Range` + ETag **fort** + `If-Range` (RFC 9110) pour ne jamais mélanger deux représentations ; un serveur
sans `Range` doit être géré (repli complet ou refus du mode paresseux).

**Manifeste de recherche en sidecar** (`archive.tholos.manifest`) plutôt qu'une modification de v1 : racine,
profil CDC, chunks, extents, hashes de frame, profil de parité, manifestes parents, enveloppe de signature.
Une v2 éventuelle reprendrait les éléments validés en sections typées (`feature_bits`, `min_reader_version`,
section optionnelle inconnue = ignorée, requise inconnue = rejet).

## Les cinq moteurs

### TholosCDC — chunking stable

Antériorité : FastCDC (TPDS 2020), SeqCDC (Middleware 2024), VectorCDC (FAST 2025), DedupBench. Ne pas remplacer
FastCDC d'emblée : programme de **mesure** d'abord ; étude d'antériorité avant toute revendication ou brevet.

- **H-CDC-A** : à frontières FastCDC identiques, le packing adaptatif en extents réduit d'au moins 10 % le coût
  `J = α·octets stockés + β·octets décompressés/lecture + γ·requêtes + δ·métadonnées` par rapport à une frame
  zstd par chunk, sans perte de rappel de déduplication inter-versions.
- **H-CDC-B** : SeqCDC/VectorCDC ou SIMD équivalent ≥ 2× le débit du FastCDC actuel, écart d'économie < 1 point ;
  sinon on garde FastCDC.
- **H-CDC-C** : la détection déterministe des zones à faible entropie réduit d'au moins 20 % les distributions
  pathologiques (p99 de taille, chunks, métadonnées/Gio) sans perdre plus d'1 point de déduplication.

Go : ≥ 10 % de gain système de bout en bout, ou ≥ 2× de débit à économie égale. Un gain de 2–4 % est un résultat
négatif à publier, pas un chunker maison.

### TholosRepair — réparation locale, inter-versions, survie des métadonnées

Antériorité : PAR3, LRC (Azure, ATC 2012), OAR, RS-FFT (Lin et al. 2016). Trois modes distincts :
**exact** (mêmes octets, même identité), **content** (mêmes fichiers, disposition physique possiblement différente),
**rebake** (nouvelle archive canonique, nouvelle identité). Même `ChunkId` n'implique pas même frame zstd :
ajouter `frame_id = BLAKE3(frame stockée)` + descripteur de codec.

Échelle de réparation : vérifier → chercher `frame_id` (cache, versions voisines, stores distants) → sinon
`clear_id` (mode content seulement) → sinon parité RS → reconstruire tables/parité/trailers → vérifier selon le
mode → fichier temporaire + fsync + remplacement atomique.

- **H-Repair-A** : sur 3–10 versions (≤ 20 % modifié), chercher d'abord dans les versions voisines réduit d'au
  moins 50 % les octets lus pour réparer, à taux de récupération égal.
- **H-Repair-B** : un « superbloc » de parité auto-identifiable et répliqué récupère ≥ 99,99 % des scénarios de
  1–2 corruptions de métadonnées, surcoût < 0,1 % au-delà de 100 Mio.
- **H-Repair-C** : interleaving tenant compte de la contiguïté : taux d'échec au moins 2× plus bas sous rafales
  de 64 Kio–8 Mio, à redondance égale.
- **H-Repair-D** : une parité locale par extent réduit d'au moins 40 % les octets lus pour un défaut unique, pour
  ≤ 1 point de redondance en plus ; sinon abandon.

Propriété de fuzzing inverse obligatoire : au-delà de la capacité déclarée, la réparation ne doit **jamais**
annoncer un succès.

### TholosStream — accès progressif vérifiable

Antériorité : casync, eStargz, Nydus, SOCI (dont les risques d'un index externe mutable). La question n'est pas
« peut-on lire avant la fin du téléchargement » (oui, c'est connu) mais : vérification par chunk + déduplication
inter-versions + parité + cache + ordonnancement orienté lectures, dans un format générique, à performances
compétitives.

Ordonnanceur à files Q0 (lectures bloquantes) > Q1 (prédites) > Q2 (réparation) > Q3 (hydratation), fusion de
plages bornée par `C = RTT·N_requêtes + octets/débit + λ·octets_inutiles`. Cache à états explicites
`Absent / Fetching / PresentUnverified / Verified / Poisoned`, vol unique (*single-flight*), confiance accordée
chunk par chunk.

- **H-Stream-A** : WAN simulé 20–100 Mb/s, 20–300 ms : première donnée utile avant 20 % du temps de
  téléchargement complet quand l'accès initial touche ≤ 20 % de l'archive.
- **H-Stream-B** : la fusion adaptative réduit d'au moins 40 % les requêtes HTTP, amplification réseau ≤ 1,20×.
- **H-Stream-C** : mise à jour ≤ 20 % de chunks changés : transfert réduit d'au moins 50 %.
- **H-Stream-D** : une politique hybride paresseux/hydratation (seuil calibré par charge, pas fixé) bat les deux
  politiques fixes sur ≥ 80 % des charges de test.

Go : 0,80× `curl` minimum sur gros transferts après correction du protocole, 0,90× cible d'industrialisation.
Les invariants de sécurité (racine attendue, ETag incompatible refusé, hash par chunk, pas de re-téléchargement à
la reprise) sont bloquants dès le premier prototype. Un bon TTFU avec 0,75× de débit n'est pas un échec pour
Virtual Learn.

### TholosCompress — compression adaptative, recompression bit-exacte

Antériorité : `preflate-rs` (Microsoft, Apache-2.0), reconstruction JPEG de JPEG XL (ISO/IEC 18181-2), OpenZL.
La « fiche de reconstruction universelle » n'est pas nouvelle : la piste défendable est une ABI commune de
transformations réversibles intégrée au chunking/streaming/parité, avec sélection coût/bénéfice et repli sûr.

Trois couches : (A) choix de codec et contournement de l'incompressible ; (B) dictionnaires zstd par classe ;
(C) adaptateurs sémantiques, en commençant **uniquement** par DEFLATE via `preflate-rs`.
Invariant absolu : `reconstruct(transform(x)) == x` octet pour octet, sinon l'adaptateur ne s'applique pas.
Score de décision : `octets stockés + λ1·CPU décodage + λ2·RAM + λ3·amplification de lecture`.

- **H-Compress-A** : dictionnaires par classe : ≥ 10 % de gain sur fichiers ≤ 64 Kio, décodage p95 ≤ 1,20×,
  dictionnaire amorti sur ≥ 100 objets.
- **H-Compress-B** : adaptateur DEFLATE : ≥ 5 % net sur ZIP/PNG/PDF/DOCX, 100 % bit-exact ; une seule
  reconstruction fausse = no-go.
- **H-Compress-C** : extents de chunks corrélés : 5–15 % de gain sur petits fichiers, p99 d'amplification d'une
  lecture 4 Kio < 4 Mio.
- **H-Compress-D** : politique `raw/zstd/zstd+dict/semantic` à moins de 2 % de la meilleure option par fichier,
  analyse < 10 % du temps de pack.

Bases de comparaison : raw, zstd 3/15/19, zstd+dictionnaire, DwarFS, EROFS, SquashFS.

### TholosFS — système de fichiers local/distant

Le montage existe (FUSE, WinFsp, CI). ADR-0004 : le goulot est l'aller-retour noyau/espace utilisateur
(`lookup/getattr/read`), pas le décodage ; le direct I/O a été essayé et rejeté. Ne pas optimiser zstd pour un
problème d'appels système.

`VirtualArchive` (lookup, getattr, readdir, read) ignore HTTP et dépend d'une source `ReadAt` alimentée par
l'archive locale, le cache vérifié ou la source distante (avec repli Repair). Index immuable (arène de noms,
enfants triés, inode stable) ; caches séparés : métadonnées, entrées négatives, chunks vérifiés, extents décodés,
vol unique. Windows : ProjFS + WOF reste une hypothèse d'intégration, pas une architecture acquise. macOS :
veille FSKit sans abandonner macFUSE.

- **H-FS-A** : cache de métadonnées + entrées négatives : p95/p99 réduits d'au moins 30 % sur beaucoup de petits
  fichiers, ≤ 128 Mio de cache pour 100 000 fichiers.
- **H-FS-B** : branché sur Stream : premier `read()` correct avant la fin de l'hydratation dans 100 % des
  scénarios supportés ; une fois chaud, p95 ≤ 2× le montage local.
- **H-FS-C** : readahead par extents et traces : ≥ 40 % d'opérations fetch/decode en moins, ≤ 20 % d'octets en plus.
- **H-FS-D** : packs Virtual Learn : temps « lancer → utilisable » réduit d'au moins 50 % quand le working set
  initial ≤ 20 % ; sinon TholosFS reste une commodité, pas un pilier produit.

Sécurité : lecture seule par défaut pendant la R&D, pas de `..`, politique explicite des liens symboliques,
nœuds spéciaux refusés ou virtualisés, longueurs et profondeurs bornées.

## Priorités

| Priorité | Moteur | Raison |
|---|---|---|
| Critique | Stream + fondations communes | code présent, invariants solides, débit non démontré ; valeur immédiate Virtual Learn / AppFactory |
| Critique | Repair | base RS solide, trous identifiés dans la spec (métadonnées, inter-versions), coût modéré |
| Haute | CDC (mesure d'abord) | concurrence académique sérieuse : comparer avant de coder |
| Haute, ciblée | Compress | dictionnaires et extents rapides ; sémantique via `preflate-rs` seulement |
| Conditionnelle | FS | continuer, mais pas le chantier de performance tant que Stream, cache et layout bougent |

## Quatre-vingt-dix jours

| Semaines | Chantier |
|---|---|
| 1–2 | Fondations : `ChunkId`, `ChunkProfileId`, chunk/extent, modes exact/content/rebake, sidecar, modèle de menace, vecteurs de test v1, MSRV |
| 3–4 | Hygiène du banc : H9 refait (serveur séparé, gros objets, `tc netem`), échantillons bruts p50/p95/p99, corpus versionné, bases CDC dans un même harnais |
| 5–6 | Stream : files de priorité, vol unique, validateur fort, fusion de plages, cache vérifié ; démonstration bloquante : `read_range` réussi avant la fin de l'hydratation |
| 7–8 | Repair : `RepairPlan`, sources multiples, hashes de frame en sidecar, injection de corruptions, RS seul vs inter-versions + RS |
| 9–10 | Compress : dictionnaires, contournement, packing en extents, prototype `SemanticAdapter` autour de `preflate-rs` |
| 11–12 | FS et intégration : `vault-mount` sur la source unifiée, cache Stream, rejeu de traces, rapport de reproductibilité |

À 6 mois : architecture expérimentale complète et mesurée. À 9 mois : seules les fonctions au gain démontré
entrent dans une v2 brouillon. À 12 mois : une publication étroite (p. ex. *Stable logical chunking with
adaptive physical extents for verifiable lazy archives* ou *Cross-version recovery for content-addressed
erasure-coded archives*), si les mesures battent les bases.

## Backlog

| Id | Ticket | Critère |
|---|---|---|
| TV-RD-001 | Figer l'identité logique (`ChunkId`, séparation de domaine pour v2), vecteurs de test multi-plateformes | 100 % identiques Linux/Windows |
| TV-RD-002 | Registre `ChunkProfile` (algorithme, min/avg/max, table, révision) | comparaison CDC incompatible refusée |
| TV-RD-003 | Manifeste de recherche en sidecar (racine, hashes de frame, parents, extents, signature réservée) | parser/writer versionnés |
| TV-RD-004 | Échantillons bruts du banc (JSONL, environnement, commit, état du cache, graine) | p50/p95/p99 recalculables |
| TV-RD-005 | Harnais CDC : fixe, FastCDC, SeqCDC, VectorCDC | mêmes corpus, frontières exportables |
| TV-RD-006 | Corpus CDC pathologique (faible entropie, périodique, zéros, insertion/suppression/déplacement) | graines reproductibles |
| TV-RD-007 | Packer d'extents v0 (glouton, 128 Kio–4 Mio, coût configurable) : `vault_core::extent`, décodage arrêté au morceau lu et frontières ancrées (modes comparés), thèse CDC-A au banc, [ADR-0010](../adr/0010-mesure-h-cdc-a-extents.md) ; plafond borné sur corpus réel ([fondamentaux, § 7](fondamentaux-compression-archivage.md#7-mesures)) | `ChunkId` inchangé |
| TV-RD-008 | Banc H9 v2 (serveur hors processus, 1/4/8 Gio, `tc netem`, Range/no-Range, ETag modifié, coupures) | bloquant pour toute revendication de débit |
| TV-RD-009 | Machine à états du cache vérifié, vol unique, reprise après crash | aucun état ambigu |
| TV-RD-010 | Fusion de plages (RTT vs surcharge) | tests d'intervalles chevauchants/adjacents |
| TV-RD-011 | Ordonnanceur Q0–Q3 | temps d'attente et échéances manquées mesurés |
| TV-RD-012 | Lecteur partiel : `read_range` avec chunks récupérés à la demande | lecture avant hydratation complète |
| TV-RD-013 | `frame_id` dans le sidecar | stable sur pack identique |
| TV-RD-014 | Planificateur de réparation sans écriture (intact / reuse-frame / reuse-clear / RS / irrécupérable) | plan reproductible |
| TV-RD-015 | Source inter-versions (frame puis chunk clair dans N archives) | H-Repair-A mesurée |
| TV-RD-016 | Injecteur de fautes dans les métadonnées de parité | carte de récupérabilité |
| TV-RD-017 | Modes exact/content | content refusé quand une racine exacte est exigée |
| TV-RD-018 | Banc dictionnaires zstd ; premières mesures : 21–24 % sur petits fichiers réels ([fondamentaux, § 7](fondamentaux-compression-archivage.md#7-mesures)) | taille nette dictionnaire inclus, décodage p95/p99 |
| TV-RD-019 | Contournement de compression (estimateur d'incompressibilité) | seuil sur gain net |
| TV-RD-020 | API `SemanticAdapter` (ABI versionnée, limites de ressources) | invariant aller-retour |
| TV-RD-021 | Spike `preflate-rs` sur ZIP/PNG/PDF/DOCX publics | 100 % bit-exact |
| TV-RD-022 | Profilage des métadonnées VFS (opérations, transitions, hits) | par charge |
| TV-RD-023 | Prototype de montage distant sur la source partielle | premier read avant hydratation |
| TV-RD-024 | Politique multi-locataire : pas de CAS/dédup globale pour les espaces confidentiels | tests de configuration SchoolOS |
| TV-RD-025 | Signature Ed25519 de la racine du manifeste | vérification crypto ≠ politique de confiance |
| TV-RD-026 | Suite de fuzzing unifiée (`cargo-fuzz`) : format, repair, adaptateurs, ordonnanceur, VFS | dans la CI nocturne |
| TV-RD-027 | Bundle de reproductibilité (hashes de corpus, build, résultats, graphiques) | une commande, machine CPU standard |
| TV-RD-028 | Registre de nouveauté (antériorité, delta, preuve, risque brevet, publication) | aucune phrase « premier/nouveau » sans entrée |
| TV-RD-029 | Journal des résultats négatifs (direct I/O FUSE, chunkers perdants, dictionnaires sans gain…) | tenu à jour |
| TV-RD-030 | Porte v2 : test vectors + fuzzing + banc reproductible + migration lecteur + compatibilité | obligatoire avant `spec-v2.md` |

## Critères de décision à 90 jours

- **Stream** continue si tous les invariants tiennent, si un vrai `read_range` se termine avant la fin du
  téléchargement et si le débit séquentiel redevient compétitif une fois le protocole corrigé.
- **Repair** continue si l'inter-versions réduit nettement le travail de reconstruction ou si le travail sur les
  métadonnées ferme un vrai trou de récupérabilité de v1.
- **CDC maison** continue seulement s'il bat nettement FastCDC/SeqCDC sur l'objectif système. « Différent »
  n'est pas un critère.
- **Compress** s'élargit au-delà de DEFLATE seulement après 100 % de bit-exact et un gain net mesuré.
- **FS** devient stratégique seulement si de vraies charges Virtual Learn / AppFactory s'en trouvent améliorées.

## Usages Trigenys

- **Virtual Learn** : CDC stable + extents + Stream + cache ; traces de démarrage de vraies simulations comme
  corpus ; le TTFU compte souvent plus que le débit complet.
- **SchoolOS** : ressources pédagogiques, packs hors ligne, médias immuables, exports archivés ; dossiers élèves
  isolés, sans déduplication globale ; manifeste signé pour l'authenticité des packs.
- **AppFactory** : toolchains, artefacts CI/CD, caches de build ; toujours comparer à OCI et casync avant de
  reconstruire moins bien un système mûr.

## Bibliographie

- Xia et al., FastCDC, IEEE TPDS 2020, DOI `10.1109/TPDS.2020.2984632`.
- Udayashankar, Baba, Al-Kiswany, SeqCDC, Middleware 2024, DOI `10.1145/3652892.3700766` ; VectorCDC, USENIX FAST 2025.
- Bellare et al., DupLESS, USENIX Security 2013.
- Huang et al., *Erasure Coding in Windows Azure Storage* (LRC), USENIX ATC 2012.
- Lin et al., *Novel Polynomial Basis With FFT and Its Application to Reed–Solomon Erasure Codes*, IEEE TIT 2016.
- PAR3 / par3cmdline ; systemd/casync ; containerd eStargz ; Nydus ; AWS SOCI Snapshotter.
- RFC 9110, *HTTP Semantics* (`Range`, `206`, `If-Range`, validateurs forts).
- Microsoft `preflate-rs` (Apache-2.0) ; ISO/IEC 18181-2 (JPEG XL) ; Meta OpenZL.

## Synthèse

L'originalité potentiellement publiable est dans les **interactions mesurées** entre identité logique stable,
vérification, déduplication, réparation, disponibilité partielle et disposition physique reconfigurable, pas
dans BLAKE3, FastCDC, zstd, Reed–Solomon, le chargement paresseux ou la recompression bit-exacte pris isolément.
Les premières semaines servent à réfuter vite les idées faibles.
