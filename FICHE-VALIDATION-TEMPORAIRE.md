# ARETOVUS • Fiche de validation temporaire

**15 décembre 2026** · [Feuille de route permanente #178](https://github.com/antoineforterax-cmd/ARETOVUS/issues/178) · [Version de référence](https://github.com/antoineforterax-cmd/ARETOVUS/commit/87c1724c3b650381ee6df2c4a0b271a5e4ed8f84)

**Décision actuelle — NON pour les fonds réels et le mainnet.** Cette fiche de travail reste sur une branche dédiée. Les résultats des branches ne sont pas cumulables comme si tout était déjà dans main.

## Reprendre ici

1. Relire #178, les incidents ouverts et le dernier SHA de main. Comparer les têtes et bases des PR au tableau ci-dessous. Si elles ont changé, renouveler les preuves concernées.
2. **Priorité avant intégration** — [#228](https://github.com/antoineforterax-cmd/ARETOVUS/pull/228) lance bien [les deux tests de réorganisation](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48959980860/job/150586690690). C2 les filtre encore dans [#236](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49161476666/job/151231158192). Ils réussissent dans [la suite générale](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49161471855/job/151231142047). Aucun accord de fusion.
3. **Prochain développement** — relier la preuve d’inclusion à l’interface et tester le retour des paiements après redémarrage (048, 051). Refaire les essais 048, 049 et 051 sur le matériel prévu.
4. Continuer les lots logiciels V0 à V20 sans attendre de matériel. Garder les essais physiques pour V21, puis l’audit externe pour V22. Aucune fusion ou évolution de protocole sans accord spécifique.

## Où tester ?

| Environnement | Ce qu’on peut valider | Preuve insuffisante |
|---|---|---|
| **GH** · GitHub Actions | Code, compilation, tests automatiques, plusieurs processus, systèmes hébergés, Windows et Linux, scénarios bornés | Un test vert qui n’a lancé aucun cas, des machines virtuelles assimilées aux deux PC |
| **PC** · Une machine physique | Installation, ergonomie, comptes Windows, disque local, veille, consommation et périphériques | Une fenêtre ouverte sans interaction, une mesure CPU sans durée ni version |
| **2PC** · Deux ordinateurs physiques | Réseau LAN, indépendance des stockages et horloges, convergence prolongée, pannes asymétriques | Deux processus sur le même PC, deux dossiers, deux machines hébergées ou une durée simulée |
| **AUDIT** · Dernière étape | Examen humain externe sur la version figée, corrections et nouvelle revue | Intérêt d’un lecteur, relecture interne, résultats de CI seuls |

**Matériel** désigne un appareil particulier, par exemple un téléphone ou un portefeuille matériel. **Décision** désigne un choix humain de périmètre, de publication ou de protocole. Les codes cumulés indiquent des preuves complémentaires. Une RFC reste une étude.

## A • GitHub en premier

| Point | Verdict sur l’essai indiqué | Ce qui reste ouvert |
|---|---|---|
| 01–02 • Tests Rust et tests spéciaux | Oui, [huit essais dédiés](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48960493786) sur `883e581d` | Rejouer sur la version intégrée. Ne jamais reporter les huit succès sur un autre SHA. |
| 03–04 • Stockage et saturation | Oui, [volume et restauration](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48963835139) sur #232, disque temporaire isolé | Le million de blocs est vide. Aucune coupure électrique démontrée. |
| 05–06 • Sauvegarde et réorganisation | Oui sur scénarios ciblés, #228 et #232 | [Sélection vide dans C2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49119254528/job/151096538100) sur #233. Les deux tests ont réussi dans la suite générale. |
| 07 • Isolation Windows | Oui pour six refus lecture/écriture et témoin modifiable sur #227 | Non pour une garantie générale. Tester aussi le dossier parent, les supports et les partages. |
| 08–09 • Coupures et endurance | Non | Des arrêts de processus sont testables en CI. Réserver la preuve physique à B et C. |
| 10 • Charge signée | Oui pour #231 en mémoire, #233 en TCP et #234 avec minage CLI | Aucun de ces essais ne prouve 10 000 paiements minés sur deux PC. |
| 11 • Perturbations réseau | Oui pour [neuf cycles locaux](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48962068636), non pour la couverture complète | Pertes prolongées, redémarrages et réorganisations sur LAN. |
| 12 • Performances | Oui pour le formatage et la compatibilité dans #232 | [Comparaison](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48963813857) de deux versions. Le gain de 35,5 % concerne le formatage isolé. Mesurer les E/S et la RAM sur le matériel cible. |
| 13–14 • Consensus et monnaie | Non pour la validation finale | Rejouer vecteurs, nonces, frais, plafond et forks. Le plafond de 500 millions appartient au testnet. Décision séparée pour le réseau final. |
| 15–16 • Confidentialité | Non | Modèle de menace, métadonnées et preuves formelles. Aucune promesse d’anonymat. |
| 17–18 • Wallet et minage graphiques | Non | Signature locale côté Rust, confirmation explicite, restauration, arrêt du mineur et limites CPU à vérifier en interface. |
| 19 • Explorateur | Oui sur branches pour [Historique](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49248196216/job/151511348626) et le [retrait des confirmations](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49345400381/job/151851703911) | Non pour le produit complet. Détail, mempool, essais physiques et comparaison sur deux PC à vérifier. |
| 20 • Distribution | Non | Vérifier les signatures de livraison, la provenance, la reproductibilité, les mises à jour et le retour arrière. Une archive de laboratoire reste expérimentale. |
| 21–23 • Audit et ouvertures publiques | Non | Audit en dernier. Décider séparément de toute ouverture publique et de tout lancement. |

### Branches vérifiées le 14 décembre

Les résultats ci-dessous portent sur chaque tête de PR, sans approbation de fusion. Vérifier le détail des étapes, les tests filtrés et la révision réellement exécutée.

| PR | Périmètre | Base | Révision | Contrôles de PR réussis |
|---|---|---|---|---|
| [#228](https://github.com/antoineforterax-cmd/ARETOVUS/pull/228) | CI P2P • refuser les tests de réorganisation absents et les sondes en échec | main | [883e581dbd](https://github.com/antoineforterax-cmd/ARETOVUS/commit/883e581dbdeca9ab692b0e1846227e2816d65ff8) | 3/3 |
| [#227](https://github.com/antoineforterax-cmd/ARETOVUS/pull/227) | Wallet Windows • tester les trois fichiers sous un second compte local | main | [2bbcea1ccf](https://github.com/antoineforterax-cmd/ARETOVUS/commit/2bbcea1ccf2415dc754d1de9b1119efbc9f07499) | 4/4 |
| [#231](https://github.com/antoineforterax-cmd/ARETOVUS/pull/231) | Charge • vérifier 10 000 paiements ML-DSA-65, les lots invalides et les rejeux | main | [dbe6da0dd9](https://github.com/antoineforterax-cmd/ARETOVUS/commit/dbe6da0dd9f2d001eb33de11da8acd8a206bef7a) | 5/5 |
| [#232](https://github.com/antoineforterax-cmd/ARETOVUS/pull/232) | Stockage • réutiliser le tampon des noms de blocs à la sauvegarde et à la reprise | main | [eeedfd0e81](https://github.com/antoineforterax-cmd/ARETOVUS/commit/eeedfd0e81f5b5735dc5678c7b90ad8ff8cbfebe) | 11/11 |
| [#233](https://github.com/antoineforterax-cmd/ARETOVUS/pull/233) | P2P • synchroniser 10 000 paiements signés et vérifier deux reprises sur disque | main | [bca72c0c6d](https://github.com/antoineforterax-cmd/ARETOVUS/commit/bca72c0c6d3d4564f5a214e857026985a71e068c) | 13/13 |
| [#234](https://github.com/antoineforterax-cmd/ARETOVUS/pull/234) | Wallet • vérifier les paiements minés et leurs preuves après deux redémarrages hors ligne | main | [f2078f2541](https://github.com/antoineforterax-cmd/ARETOVUS/commit/f2078f2541deb0b4a6a3ce3f9bfe53d83bb8a109) | 3/3 |
| [#235](https://github.com/antoineforterax-cmd/ARETOVUS/pull/235) | Explorateur • afficher les confirmations et vérifier un bloc signé dans WebView2 | main | [7c78cbf63a](https://github.com/antoineforterax-cmd/ARETOVUS/commit/7c78cbf63a56afc65ad9e7c0ad26f3932a1fb28b) | 6/6 |
| [#236](https://github.com/antoineforterax-cmd/ARETOVUS/pull/236) | Explorateur • retrouver le paiement par TXID | #235 | [a673827c8f](https://github.com/antoineforterax-cmd/ARETOVUS/commit/a673827c8fd047a59123d44983488cabf7404bb1) | 15/15, réserve C2 ci-dessus |
| [#237](https://github.com/antoineforterax-cmd/ARETOVUS/pull/237) | Explorateur • comparer les inclusions après changement de sommet | #236 | [df0248bd0d](https://github.com/antoineforterax-cmd/ARETOVUS/commit/df0248bd0d6a572c0560d582a3a58a8ce68401a5) | 52 tests par système · [Tests React](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49244553136) · [ensemble des contrôles](https://github.com/antoineforterax-cmd/ARETOVUS/pull/237/checks) |
| [#238](https://github.com/antoineforterax-cmd/ARETOVUS/pull/238) | Historique paginé par adresse | #237 | e2af9c95 | [Historique](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49248196216/job/151511348626) · 15 contrôles de PR réussis |
| [#240](https://github.com/antoineforterax-cmd/ARETOVUS/pull/240) | Retrait des confirmations dans la même fenêtre | #238 | 0a9cad59 | [WebView2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49345400381/job/151851703911) · 5 contrôles de PR réussis |
| [#241](https://github.com/antoineforterax-cmd/ARETOVUS/pull/241) | Vérification du bloc depuis un paiement | #240 | [79573181](https://github.com/antoineforterax-cmd/ARETOVUS/commit/79573181e9db7ed517b5e7ab95786d41530c8e45) | 64 tests par système · [Windows](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49406521328/job/152070043286) et [Linux](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49406521328/job/152070043964) · [WebView2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49406521208/job/152070042762) |
| [#244](https://github.com/antoineforterax-cmd/ARETOVUS/pull/244) | Preuve Merkle hors ligne | #241 | [d094960e](https://github.com/antoineforterax-cmd/ARETOVUS/commit/d094960e4e81653d98535c0103249fe51146fe24) | 15 workflows verts · [Explorateur](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49409275033) · Ne garantit pas la finalité |
| [#245](https://github.com/antoineforterax-cmd/ARETOVUS/pull/245) | Retour des paiements sans doublon | #244 | [e1e03358](https://github.com/antoineforterax-cmd/ARETOVUS/commit/e1e033587869b58cf7d2b9dcf3c454b01bd89127) | [9 tests par OS](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49410261110) · [C2 filtre encore deux tests](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49410261355/job/152083273709), [réussis dans la suite générale](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49410261570/job/152083274421) |
| [#218](https://github.com/antoineforterax-cmd/ARETOVUS/pull/218) | ci(desktop): verify the Linux Tauri host and window | main | [b62a28b585](https://github.com/antoineforterax-cmd/ARETOVUS/commit/b62a28b585bedd02f9b31e7bec3b5f0e484f5c4b) | 7/7 |
| [#219](https://github.com/antoineforterax-cmd/ARETOVUS/pull/219) | ci(desktop): build and exercise the Linux portable testnet lab | #218 | [9baa8c1b06](https://github.com/antoineforterax-cmd/ARETOVUS/commit/9baa8c1b06014f83cf0f7023d0138bb27582ec4d) | 7/7 |
| [#220](https://github.com/antoineforterax-cmd/ARETOVUS/pull/220) | docs: reorganize ARETOVUS guides, archives, packaging and newcomer navigation | main | [b11b7d46c5](https://github.com/antoineforterax-cmd/ARETOVUS/commit/b11b7d46c5cfe371540f8f878d0e5954bedd1335) | 13/13 |
| [#221](https://github.com/antoineforterax-cmd/ARETOVUS/pull/221) | docs(rust): reconcile phase-0 comments with native testnet code | main | [9c53827a3b](https://github.com/antoineforterax-cmd/ARETOVUS/commit/9c53827a3b6b23cf8bcf6428f6eeed9b4747970c) | 6/6 |

### Contrôles de base

Depuis un clone du dépôt sur la révision visée, dans un environnement de test sans clés réelles. Enregistrer chaque résultat et arrêter au premier échec. Les campagnes spéciales utilisent leurs workflows dédiés.

```sh
git rev-parse HEAD
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
python scripts/testnet_smoke.py
```

## B • Un PC physique, à préparer pour V21

Aucun résultat matériel n’est validé ici. Utiliser un profil de laboratoire, des sauvegardes séparées et uniquement des données jetables.

| ID | Vérification à réaliser | Oui uniquement si… |
|---|---|---|
| PC01 | Version, provenance du paquet, empreinte SHA-256, espace libre et état du disque | Les empreintes sont attendues, le dossier est neuf et la machine est apte au test. |
| PC02 | Installation, lancement, arrêt, mise à niveau, retour arrière et désinstallation | Les données restent accessibles selon la politique prévue, sans altération d’un profil existant. |
| PC03 | Clavier, zoom, contraste, lecteur d’écran, chemins avec espaces, état hors ligne | Navigation utilisable, erreurs compréhensibles et aucune valeur fictive. |
| PC04 | Deux utilisateurs standard locaux, témoin lisible/modifiable, intégrité des trois fichiers | L’autre compte n’obtient aucun accès non autorisé. Documenter les droits du dossier et tester le refus sur support incompatible. |
| PC05 | Export chiffré, restauration dans un autre profil, mauvais mot de passe, sauvegarde altérée | Même compte récupéré. Aucun écrasement ou secret dans les journaux. |
| PC06 | Arrêt du processus, redémarrage du système, veille, réveil et manque d’espace sur volume isolé | Sommet et comptes vérifiés, reprise cohérente, erreurs signalées. Ne pas saturer le disque système. |
| PC07 | CPU, mémoire, disque, température, arrêt et reprise du mineur | Mesures horodatées, limites respectées, arrêt réellement effectif. |
| PC08 | Perte électrique réelle, uniquement sur banc dédié et autorisé | Preuve matérielle et contrôle après reprise. Si le banc manque, laisser en attente. Ne pas débrancher le PC personnel. |

Contrôles préalables PowerShell, après sélection des chemins de test. Conserver les preuves localement et masquer les données personnelles dans toute copie.

```powershell
$Binaire = Read-Host "Chemin de l’exécutable de test"
Get-FileHash -Algorithm SHA256 -LiteralPath $Binaire
Get-Volume | Select-Object DriveLetter, HealthStatus, SizeRemaining
```

## C • Deux PC physiques indispensables pour V21

[Campagne #189](https://github.com/antoineforterax-cmd/ARETOVUS/issues/189) · **Non validée**. Deux machines distinctes sur réseau privé autorisé, même version vérifiée, profils séparés, horloges relevées et clés de test différentes. Conserver le pare-feu actif.

| ID | Parcours | Résultat attendu des deux côtés |
|---|---|---|
| LAN01 | Comparer versions, réseau et genèse, connecter A à B puis inverser | Même chaîne, pas de confusion entre profils, chacun peut rattraper l’autre. |
| LAN02 | Miner de chaque côté, synchroniser puis comparer hauteur, hash du sommet et travail cumulé | Accord sur les blocs canoniques et les soldes, avec relevés A et B. |
| LAN03 | Paiements signés A vers B et B vers A depuis les interfaces | Même txid, montant, frais, nonce, bloc, historique et confirmations sur les deux explorateurs. |
| LAN04 | Isoler les deux nœuds, produire des branches puis reconnecter | Convergence vers la branche retenue par les règles, corrections des soldes et confirmations, aucun double débit. |
| LAN05 | Arrêter puis redémarrer un seul nœud ou mineur, inverser les rôles, restaurer une copie | Le pair survivant continue et le pair de retour rattrape le bon état sans perte silencieuse. |
| LAN06 | Endurance réelle de 1 h, 4 h, 24 h puis 72 h | Preuves continues des deux machines, erreurs et interruptions explicitement signalées. Une campagne incomplète reste non validée. |
| LAN07 | Synchronisation au-delà de 100 000 blocs si ressources suffisantes | Temps, débit, mémoire, disque et convergence contrôlés sur les deux hôtes. Sinon conserver la réserve. |

Pour chaque palier, relever heure UTC de début et fin, SHA, nombre d’échantillons, incidents, CPU, RAM, disque, réseau, hauteur, sommet, travail et transactions. En cas de divergence persistante, arrêter l’essai et préserver les deux dossiers. Ne jamais additionner des essais courts pour annoncer 72 heures.

## D • Audit humain externe en dernier

[Revue indépendante #190](https://github.com/antoineforterax-cmd/ARETOVUS/issues/190) · **Non réalisée**. La personne intéressée peut être un premier lecteur. Vérifier ses compétences, son indépendance et son périmètre avant de qualifier la revue d’audit.

1. Après V20 et V21, figer le SHA, les artefacts et la liste des limites. Rassembler architecture, menaces, preuves, incidents et procédures de reproduction sans secrets.
2. Faire examiner consensus, cryptographie, économie, réseau, stockage, portefeuille, pont local, indexeur et distribution. Obtenir un rapport écrit avec gravité, périmètre et reproductions.
3. Corriger, rejouer les contrôles affectés et faire réexaminer les corrections. Consigner les risques résiduels et la décision du responsable. Une revue ne vaut pas autorisation de lancement.
4. À la toute fin, transférer les preuves utiles dans #178 et les tickets concernés avant de retirer le lien et la fiche temporaire. Ne pas supprimer le registre permanent.

## Journal à compléter

| Date UTC | Tâche et environnement | SHA et artefact | Attendu et observé | Validé oui/non | Preuve et réserves |
|---|---|---|---|---|---|
| 13/12/2026 | V5 + V20 · GH | 7c78cbf6 | Bloc signé sélectionné, 2 confirmations | Oui, scénario borné | [#235](https://github.com/antoineforterax-cmd/ARETOVUS/pull/235), non fusionnée |
| 13/12/2026 | 046 et 154 · GH | a673827c | TXID signé, bloc 2, sommet 3, 2 confirmations | Oui, snapshot local | [WebView2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49161476679/job/151231158285) et [réorganisation Rust](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49161476693) testées séparément |
| 14/12/2026 | 051 · GH | df0248bd | Même bloc, bloc remplacé, absence confirmée, ancienne réponse, contradictions | Oui, simulations React | [Windows](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49244553136/job/151499110369) et [Linux](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49244553136/job/151499110199). Aucune validation physique |
| 14/12/2026 | 049 · GH | e2af9c95 | Paiement signé et frais par adresse | Oui sur Windows hébergé | [Historique](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49248196216/job/151511348626) |
| 14/12/2026 | 051 · GH | 0a9cad59 | Deux branches, retrait du paiement après synchronisation | Oui dans la même fenêtre | [WebView2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49345400381/job/151851703911) · Un seul hôte |
| 14/12/2026 | 048 · GH | 367bc078 | Quatre divergences et réponse périmée après changement de sommet | Oui, interface simulée | [Windows](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49404858987/job/152064175415) et [Linux](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49404858987/job/152064174818) · Clic natif et preuve Merkle à faire |
| 14/12/2026 | 048 · GH | 79573181 | Cellule TXID distincte, clic puis saisie indépendante, retrait après synchronisation | Oui, Windows hébergé | [WebView2](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/49406521208/job/152070042762) · Corrige l’échec natif sur 367bc078. Preuve Merkle à faire |

## Inventaire complet V0 à V22

Les 173 lignes suivantes reprennent les cases de la feuille de route #178 au 13 décembre 2026. Cinq cases étaient déjà cochées dans le document source. Elles décrivent des jalons historiques, sans valider le produit complet. Les mentions d’environnement indiquent où mener le travail et où le confirmer. Les références aux anciennes branches sont conservées pour la traçabilité. Les modules P3 restent optionnels.

### V0 — Coordination, architecture et contrats (P0)

- [x] **001 · GH** — **Inventaire du 7 novembre.** `main@51c56a1e2da803b3e4ea9ec0493e68d7c5c401dd` avec trois contrôles postfusion réussis et 0 PR ouverte. Le pointage détaillé des 169 branches et 169 PR avant #211 figure dans « PR héritées à réconcilier ».
- [x] **002 · GH** — **V0/P0 — Modèle de menace du desktop actuel :** PR #202 fusionnée dans `main@d45f162c` ; périmètre documentaire borné, sans valider les API futures ; #201 est depuis fusionnée et documentée ci-dessus.
- [ ] **003 · GH** — Définir les modules et frontières de confiance : `node` P2P Rust, indexeur lecture seule, wallet/signature locale, API locale et interface. [PR #202](https://github.com/antoineforterax-cmd/ARETOVUS/pull/202) **fusionnée** dans `main@d45f162c77819a6d9ad3b0b56d95df774ac8f765` documente le périmètre desktop actuel et les portes futures, avec ses contrôles de PR réussis sur `023ca3ef030bb385f7fca3ba4601078a3235a351` ; [CI postfusion de `main@d45f162c`](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/41880563171) terminée avec succès ; n'implémente pas encore le signer ni un service socket.
- [x] **004 · GH + Décision** — ADR : application desktop d'abord (React/Vite + conteneur Rust Tauri), web distant en lecture seule et mobile **réservés à plus tard**. Voir [ADR_V2_DESKTOP_TAURI.md](https://github.com/antoineforterax-cmd/ARETOVUS/blob/main/docs/planning/ADR_V2_DESKTOP_TAURI.md) et #194 ; packaging et validation multi-OS restent ouverts.
- [ ] **005 · GH** — Découper les responsabilités : aucun navigateur ne signe avec une clé brute et aucune API UI n'accède directement aux fichiers de wallet.
- [ ] **006 · GH** — Versionner les contrats API JSON, modèle d'erreur, pagination/cursors, compatibilité node-UI, isolation Testnet/Regtest.
- [ ] **007 · GH** — Définir schéma de menace GUI/API : CSRF, DNS rebinding, CORS/Origin, sockets loopback, contrôle de processus et accès au filesystem.
- [ ] **008 · GH + PC** — Créer maquettes et parcours (débutant, mineur, développeur) avec critères WCAG, langues FR/EN, clavier, responsive.
- [ ] **009 · GH** — Créer conventions CI, labels, projets GitHub, Definition of Done, preuves et politique de version.

### V1 — Interface locale du nœud et primitives de lecture (P0)

- [x] **010 · GH** — Commande JSON `status` en lecture seule issue du snapshot vérifié : #179 et pont stdio #192 fusionnés. Périmètre local borné ; aucune garantie de sync P2P live ni d'API socket authentifiée.
- [ ] **011 · GH** — Définir API locale Rust **non publique** : bind 127.0.0.1, secret de session éphémère OS, Origin/Host vérifiés, aucun CORS wildcard.
- [ ] **012 · GH** — Exposer état de sync, hauteur/tip/work, réseau, version, lag, horloge, disponibilité et connectivité sans secrets.
- [ ] **013 · GH** — Exposer informations bloc et transaction **validées** : recherche hash/hauteur/txid, détails, pagination, gestion des forks.
- [ ] **014 · GH** — Exposer journal événements et métriques sans fuite de chemins/identifiants privés ; throttling et backlog borné.
- [ ] **015 · GH** — Limiter tailles/temps/concurrence, tests fuzz entrées JSON et refus port public/token/Origin falsifiés.
- [ ] **016 · GH** — Tests d'une interface lecture seule sur deux processus locaux ; pas d'accès en écriture avant revue.

### V2 — Application desktop / tableau de bord nœud (P1)

- [ ] **017 · GH** — Créer workspace frontend avec build reproductible, lint, types, tests, mocks clairement marqués.
- [ ] **018 · GH + PC** — Créer design système ARETOVUS : logo, couleurs, composants, animations sobres, états vides/erreurs.
- [ ] **019 · GH + PC** — Accueil : réseau, hauteur, progression sync, activité, disque, RAM/CPU mesurées et version de protocole.
- [ ] **020 · GH + PC** — Vue blocs, tip, forks, réorgs, confirmation, graphiques et journal temps réel.
- [ ] **021 · GH + PC** — Gestion de démarrage/arrêt du nœud, PID, verrou de dossiers, mise à jour et récupération après arrêt inattendu.
- [ ] **022 · GH + PC** — Profils Testnet/Regtest isolés, sélection dossier de données et vérification intégrité.
- [x] **023 · GH + PC** — Mode accessible hors ligne : état de connexion explicite, pas de chiffres inventés (**périmètre du premier dashboard en lecture seule #194**, sans garantie de sync ou d'installateur).
- [ ] **024 · GH + PC** — Tests desktop sur Windows/Linux/macOS, chemins avec espaces, affichages HiDPI et limitations WebView.

### V3 — Wallet graphique non custodial (P1)

- [ ] **025 · GH + PC** — Écran onboarding : créer/restaurer portefeuille testnet, avertissements, aucun mot de passe dans les logs.
- [ ] **026 · GH** — Intégrer **bibliothèque Rust wallet existante**, et non une réimplémentation JS des signatures ML-DSA-65.
- [ ] **027 · GH + PC** — Écran comptes/adresses, identifiant réseau, solde confirmé/en attente, nonce et historique local.
- [ ] **028 · GH + PC + Matériel** — Écran recevoir : adresse copiée, QR `aretovus://`, validation réseau/format et message de sécurité.
- [ ] **029 · GH + PC** — Écran envoyer : destinataire, unité, montant entier, frais, résumé, confirmation explicite, signature locale.
- [ ] **030 · GH** — Simuler/valider avant signature : solde, nonce, destination, frais, tx size, dry-run et double dépenses.
- [ ] **031 · GH + PC** — Suivre statut pending/confirmé/rejeté/réorg, lien explorer, requêtes expirées, nouvelle tentative sans duplication.
- [ ] **032 · GH + PC** — Importer/exporter sauvegardes **chiffrées**, contrôle avant remplacement, restrictions permissions fichier.
- [ ] **033 · GH + PC** — Verrouillage automatique, masquage montants, mot de passe, anti-capture si disponible sans prétendre protection absolue.
- [ ] **034 · GH + PC** — Mode observateur watch-only, gestion comptes multiples et carnet d'adresses local facultatif.
- [ ] **035 · GH + PC + Matériel** — QR caméra optionnelle, accessibilité et traductions ; tests adversariaux mauvais mot de passe, clés perdues, phishing URI.
- [ ] **036 · GH + PC + 2PC** — Tests fonctionnels de transferts jetables entre plusieurs processus avec vraie validation de signature.

### V4 — Interface de minage (P1)

- [ ] **037 · GH + PC** — Tableau mineur : état, blocs trouvés, difficulté, récompense estimée **selon règles testnet**, worker, uptime.
- [ ] **038 · GH + PC** — Configurer nombre de threads avec garde CPU/température, pause/reprise/arrêt fiable sans privilèges admin.
- [ ] **039 · GH + PC** — Choisir adresse de récompense validée, profil réseau et répertoire nœud séparé.
- [ ] **040 · GH + PC** — Journal de minage, visualisation progression, bloc candidat/tip, réorg et résultat validé.
- [ ] **041 · GH + PC** — Définir métriques hash/s réellement mesurées, latence PoW, consommation CPU/RAM/énergie si mesurable.
- [ ] **042 · GH + PC** — Limiter épuisement batterie/surchauffe, stockage et nombre de workers ; Raspberry Pi plus tard.
- [ ] **043 · GH + PC** — Minage via nœud Rust local, sans minage caché dans le navigateur ni connexion à pool tiers non audité.
- [ ] **044 · GH + PC + 2PC** — Tests arrêt/relance, peer loss, reorg, incompatibilité réseau, permission refusée et reprise.

### V5 — Explorateur ARETOVUS (P1)

- [ ] **045 · GH** — Indexer blocs, transactions, comptes et montants **en lecture seule**, dérivés de données validées par le nœud.
- [ ] **046 · GH** — API recherche par hash/hauteur/txid/adresse, mémopool, confirmation et progression.
- [ ] **047 · GH + PC** — Afficher détails bloc : timestamp, récompense, frais, burn, difficulté, txs, parent, chaîne canonique/forks.
- [ ] **048 · GH + PC** — Afficher détail transaction : nonce, signatures/types, inputs/outputs selon modèle comptes, statut, preuves Merkle.
- [ ] **049 · GH** — Historique d'adresse **sans exposer clés**, pagination stable et index sous contrôle disque.
- [ ] **050 · GH** — Graphiques hauteur, intervalles blocs, hashrate estimé (avec limites), émission, frais/burn et richesse de concentration (sans doxxing).
- [ ] **051 · GH + PC + 2PC** — Afficher réorganisations et confirmations rétractées ; ne jamais présenter un état en attente comme final.
- [ ] **052 · GH** — Concevoir recherche anti-DoS, taille de page maximale, cache invalidé par reorg, données indexées réconciliées.
- [ ] **053 · GH + Décision** — Mode local via API authentifiée et éventuel explorateur public **lecture seule**, séparé du wallet.
- [ ] **054 · GH + PC** — Tests 100k blocs indexés, restauration/reconstruction index et cohérence avec nœud, aucun accès à des secrets.

### V6 — P2P, découverte, réseau et connexion (P0/P1)

- [ ] **055 · GH + PC** — Carte de pairs opt-in, latence, version, qualité du lien, bans et raisons locales ; masquer IP privées dans exports.
- [ ] **056 · GH + 2PC** — Connexions directes LAN via assistant #174, reconnexion, budgets, pare-feu sans désactivation des protections.
- [ ] **057 · GH + Décision** — Discovery seed, bootstrap public **uniquement après revue sécurité et décision d'ouverture**, contrôle éclipse/Sybil.
- [ ] **058 · GH + 2PC** — Définir limite d'upload/download, saturation/bandwidth, QoS, anti-spam, rate limit, fair scheduling NAT.
- [ ] **059 · GH + 2PC** — Journal de partitions, divergences de tip, rejet des pairs incorrects, contrôle fingerprint d'identité.
- [ ] **060 · GH + 2PC** — Reconcilier mempool, annonces, reorg/rebroadcast, rattrapage bloc/tx, protection requêtes lentes.
- [ ] **061 · GH + Décision** — Étudier UPnP/NAT-PMP mais désactivés par défaut ; jamais d'exposition Internet involontaire.
- [ ] **062 · GH + Décision** — Préparer transport chiffré/authentifié et protection métadonnées Tor/I2P **à l'état recherche, pas anonymat garanti**.
- [ ] **063 · GH + 2PC** — Tests multi-processus adversariaux en CI ; essais physiques LAN/WAN repoussés à validation finale.

### V7 — Sécurité wallet et contrôles d'accès (P0)

- [ ] **064 · GH** — Threat model du pont desktop/Rust et séparation signer/observer ; code review sécurité avant endpoints d'écriture.
- [ ] **065 · GH + PC** — Gestion du mot de passe, KDF, effacement mémoire best-effort et aucun secret en localStorage/log/browser/devtools.
- [ ] **066 · GH** — Session locale unique, attestation app-client, Origin/Host/CSRF, verrouillage automatique et refus connexions externes.
- [ ] **067 · GH + PC** — Limitations de copier-coller, clipboard auto-clear facultatif, anti-malware/documentation réaliste.
- [ ] **068 · GH + PC** — Formats et permissions wallet, symlinks/jonctions/reparse points, fichiers tronqués/altérés/backup.
- [ ] **069 · GH + PC** — Confirmation explicite des destinations et frais, protection contre substitutions QR/URI et réseau erroné.
- [ ] **070 · GH** — Audit dépendances JS/Rust et verrouillage versions, builds reproductibles, SBOM et provenance.
- [ ] **071 · GH** — Pen tests UI/bridge sur localhost, fuzz parseurs/JSON et attaques de concurrence.

### V8 — Sauvegardes, profils et résilience (P0)

- [ ] **072 · GH + PC** — Assistant sauvegarde/restauration wallet chiffré, dry-run, validation avant remplacement, copie hors machine.
- [ ] **073 · GH + PC + 2PC** — Assistant snapshot de nœud après arrêt propre, checksum et test de restauration isolé.
- [ ] **074 · GH + PC** — Récupération après panne disque/ENOSPC/renommage interrompu, permissions, kill et reboot, sans fausse réussite.
- [ ] **075 · GH + PC** — Mode réparation en lecture seule, diagnostics exportables sans secrets, éventuel rollback explicite.
- [ ] **076 · GH + PC** — Gestion de multiples réseaux/data dirs et migration de version **compatible seulement** ; ne jamais importer silencieusement des données de l’ancien protocole.
- [ ] **077 · GH + PC** — Automatiser rotation journaux, quotas disque, limite RAM/CPU, crash reports opt-in sans PII.
- [ ] **078 · GH + PC** — Tests adversariaux état local corrompu, index incomplet, snapshot manquant, page checksum faux.

### V9 — Performance, stockage et économie de ressources (P1)

- [ ] **079 · GH + PC** — Profil CPU/RAM/disque du **processus nœud isolé** sur volumes 8k/32k/100k+ simulés en CI.
- [ ] **080 · GH + PC** — Mesurer les scans symlink_metadata/snapshots et proposer index incrémental **sans retirer vérifications de sûreté**.
- [ ] **081 · GH + PC + 2PC** — Optimiser sync TCP pipeline, compression optionnelle, pagination, buffers et quotas avec A/B reproductible.
- [ ] **082 · GH** — Pruned-node et modes light/SPV : modèles de menace, preuves d'intégrité et migration/version explicite.
- [ ] **083 · GH + PC** — Mesurer portefeuille/indexeur/explorer à 100k+ blocs, requêtes concurrentes et cache invalide après réorg.
- [ ] **084 · GH + PC + Matériel** — Profiler signatures ML-DSA-65 sur Windows/Linux/macOS/ARM ; Raspberry Pi et Android plus tard.
- [ ] **085 · GH** — Simuler scénarios 1M/10M/100M/500M **en les étiquetant modèles** ; essais réels bornés et budgétés.

### V10 — Synchronisation avancée et outillage nœud (P1)

- [ ] **086 · GH + 2PC** — Full sync, fast sync **vérifiée**, synchronisation depuis checkpoints explicitement justifiés, resume après crash.
- [ ] **087 · GH + 2PC** — Gestion de forks/réorgs, mempool réintroduction, double-spend observability, convergence.
- [ ] **088 · GH** — Validation des données historiques et génesis, horodatages et versions consensus sans changement silencieux.
- [ ] **089 · GH + PC** — Contrôle réseau/horloge/temps, journaux de blocs, health checks, état de bootstrap.
- [ ] **090 · GH** — CLI cohérente JSON et textes humains, erreurs stables, output déterministe, scripts PowerShell/Bash.
- [ ] **091 · GH + 2PC** — Comparaison de preuves entre plusieurs nœuds en CI et panneaux diagnostics GUI.

### V11 — SPV, light clients et mobile (P2)

- [ ] **092 · GH** — Évaluer modèles de sécurité light clients, serveurs de preuves et centralisation, bande passante.
- [ ] **093 · GH** — SPV proofs de transactions, header sync et validation de la chaîne de travail.
- [ ] **094 · GH + PC + Matériel** — Wallet observateur léger puis wallet mobile non custodial **après validation du bridge et stockage des clés OS**.
- [ ] **095 · GH + Matériel** — Android/iOS notifications de tx avec consentement, aucune clé privée sur serveur push.
- [ ] **096 · GH + PC + Matériel** — QR natif, URI, lien mobile/desktop de lecture seule, export/import sûr.
- [ ] **097 · GH + PC + Matériel** — Tests offline, réseau mobile, faible batterie, gestion d'horloge et migration appareil.

### V12 — Gouvernance, trésorerie et règles économiques (RFC seulement)

- [ ] **098 · GH + Décision** — Construire proposition publiquement vérifiable de trésorerie, allocation, gouvernance et prévention des abus.
- [ ] **099 · GH + Décision** — Proposer mécanismes d'élection, quorum, multi-signatures et votes ; **non actifs**.
- [ ] **100 · GH + Décision** — Simuler récompenses/halvings, inflation et plafond — toute modification du protocole exige RFC+accord dédié.
- [ ] **101 · GH + Décision** — Étudier paramètres frais/burn, mempool fee market, risques de spam et de manipulation.
- [ ] **102 · GH + Décision** — Analyser migration de versions/forks, règles de votes, délai d'activation et scénario de veto.
- [ ] **103 · GH + Décision** — Documenter attaques sur trésorerie, blanchiment de votes, multi-compte et liveness.

### V13 — Confidentialité, récupération et sécurité long terme (RFC/recherche)

- [ ] **104 · GH + Décision** — Modèle de menace réseau et confidentialité transactionnelle : observer vs résister ; pas « anonymat absolu ».
- [ ] **105 · GH + 2PC + Décision** — Évaluer Tor/I2P, IP leakage, DNS, trafic corrélé, timing et attaques éclipse.
- [ ] **106 · GH + Décision** — Étudier confidentialité transactionnelle avec preuves formelles/performances : ne pas l'activer sans expertise.
- [ ] **107 · GH + Décision** — RFC coffre de récupération facultatif, clés perdues, délai de récupération, gardiens, collusion et réorg.
- [ ] **108 · GH + Matériel + Décision** — Hardware-wallet, air-gapped, Ledger **après accord fournisseur et protocole**, QR hors ligne.
- [ ] **109 · GH + Décision** — Étudier signatures post-quantiques futures, rotation cryptographique, taille des preuves, compatibilité et migration.
- [ ] **110 · GH + Décision** — Tests formels, fuzz crypto, algorithmes alternatifs en réseau **séparé**, jamais changement silencieux de consensus.

### V14 — Logiciel de minage et réseau de mineurs (P2)

- [ ] **111 · GH + PC + 2PC** — Support CPU multi-thread fiable, benchmarking sur plusieurs architectures et gestion énergie.
- [ ] **112 · GH + Décision** — Proxy stratum/pool de test éventuel **après modèle de menace** ; éviter concentration du minage.
- [ ] **113 · GH + 2PC** — Tableau workers, gains testnet, solutions acceptées/rejetées et journaux sans informations sensibles.
- [ ] **114 · GH + PC + 2PC** — Notifications de mineur arrêté, récupération des jobs, redémarrage contrôlé et modes basse consommation.
- [ ] **115 · GH + Matériel + Décision** — Études FPGA/GPU et changement PoW **uniquement via RFC consensus**.

### V15 — Applications, développeurs et intégrations (P2)

- [ ] **116 · GH** — SDK Rust typé pour API lecture seule ; exemples Python/TypeScript et clients testnet.
- [ ] **117 · GH** — RPC versionné, documentation OpenAPI/JSON Schema, génération client à partir du contrat.
- [ ] **118 · GH** — Webhooks locaux/événements opt-in avec replay protection et quotas.
- [ ] **119 · GH** — Plugin explorer indépendant, exports CSV/JSON signés et horodatés.
- [ ] **120 · GH** — Écran diagnostics pour agents/copilotes lecture seule (jamais clés, jamais pouvoir de signer sans humain).
- [ ] **121 · GH + Décision** — Faucet pour testnet contrôlé (quota, anti-spam, aucune promesse de valeur).
- [ ] **122 · GH** — Simulateur économie, visualiseur P2P, outil de consensus diff, corpus fuzz exportable.
- [ ] **123 · GH + Décision** — Éventuelle API marchande/QR paiement testnet, **pas système commercial ni exchange réel** avant légal/sécurité.

### V16 — UX, accessibilité et documentation (P1)

- [ ] **124 · GH + PC** — Guides graphiques FR/EN, mode débutant/expert, aide contextuelle, glossaire et vidéos facultatives.
- [ ] **125 · GH + PC** — Parcours erreurs : pas de nœud, sync longue, wallet verrouillé, mauvaise chaîne, reorg, fonds de test insuffisants.
- [ ] **126 · GH + PC** — Contraste/lecteur écran/clavier/surfaces tactiles, zoom, mode sombre/clair, responsive.
- [ ] **127 · GH + PC** — Historique opérations, export des transactions, confirmations et affichage unités sans flottants.
- [ ] **128 · GH** — Documentation API, manuels admin, runbook recovery, architecture de confiance et vidéos de démonstration.
- [ ] **129 · GH** — Conventions d'alertes et de télémétrie respectueuses vie privée ; opt-in et effacement.

### V17 — Qualité, CI, livraison et supply chain (P0/P1)

- [ ] **130 · GH** — CI Rust fmt/clippy/build/test + fuzz corpus, tests Python et front TS/Vite lint/test, dépendances verrouillées.
- [ ] **131 · GH** — CI de contrat API, tests navigateur/desktop, absence de connexion externe au lancement et de secrets dans logs.
- [ ] **132 · GH + PC + Décision** — Build multiplateforme Windows/Linux/macOS et signature des artefacts lorsque possible, provenance/SBOM.
- [ ] **133 · GH** — Vérifier reproductibilité réelle des **binaires**, pas seulement métadonnées ZIP.
- [ ] **134 · GH + PC** — Tests d'install/update/uninstall, rollback hors-ligne, chemins avec accents/espaces, OS permissions.
- [ ] **135 · GH** — CI migration historique et compatibilité version app/node ; release canal expérimental privé.
- [ ] **136 · GH** — Threat-review adversarial par PR, code owners, règles revue, dépendances et tags versionnés.
- [ ] **137 · GH + Décision** — Jamais de release automatique ou publicité mainnet tant que E3/E1 restent NO-GO.

### V18 — Observabilité, support, opérabilité (P1)

- [ ] **138 · GH** — Dashboard événements et diagnostics corrélés entre node, wallet, mineur et indexeur.
- [ ] **139 · GH + PC + 2PC** — Metrics CPU/RAM/disque/IO/peers/bande passante latences réelles avec unités et limitations.
- [ ] **140 · GH** — Logs structurés, redaction IP/account/paths facultative, niveaux et rotation.
- [ ] **141 · GH** — Export paquet de diagnostic sans clés, preuve SHA/run id et timeline incidents.
- [ ] **142 · GH + PC + 2PC** — Smoke scénarios UI, connectivité locale, test peer malveillant en CI et alerting sans télémétrie forcée.
- [ ] **143 · GH** — Plan de réponse incident, canal vulnérabilités privé, bulletin versions et matrices de compatibilité.

### V19 — Modules optionnels et expérimentaux (P3; pas exigés du noyau)

- [ ] **144 · GH + Décision** — Site vitrine, documentation, FAQ, téléchargements vérifiés et statut NO-GO bien visible.
- [ ] **145 · GH + Décision** — Explorateur web public sur infrastructure séparée, indexeur indépendant et limites anti-abus.
- [ ] **146 · GH + Décision** — Faucet communautaire et démonstrations scolaires, simulateur de transactions et réseau sandbox.
- [ ] **147 · GH** — Visualisation 3D/topologie du réseau fictive/agrégée sans exposer IP privées.
- [ ] **148 · GH + PC** — Statistiques environnementales et consommation énergétique **mesurées**, calculs de carbone documentés.
- [ ] **149 · GH** — Extensions et thèmes communautaires sandboxés, signatures/plugins et contrôle permissions.
- [ ] **150 · GH + Décision** — Intégrations commerçants testnet uniquement, API facturation simulée et confirmations reorg-aware.
- [ ] **151 · GH + Décision** — Recherches sidechains, atomic swaps, canaux, contrats intelligents **RFC séparés**, sans activation par défaut.
- [ ] **152 · GH + Décision** — Recherches vie privée avancée, identité et récupération sociale **sous examen cryptographique externe**.

### V20 — Prévalidation logicielle à 100 % sur GitHub (avant 2 PC physiques)

- [ ] **153 · GH + Décision** — Passage de tous les checklists de fonctions livrées, PRs mergées seulement au SHA testé.
- [ ] **154 · GH + PC + 2PC** — Tests Rust et UI E2E end-to-end : wallet signé -> noeud P2P -> minage -> explorateur avec tip/tx concordants.
- [ ] **155 · GH + 2PC** — Tests 2–5 nœuds multi-processus TCP en CI, reorg/partitions/peer-hostiles/restart/backup.
- [ ] **156 · GH** — Fuzz parsers/P2P/wallet/API/UI, erreurs réseau, refus stockage, corruption fichiers.
- [ ] **157 · GH + PC** — Test install/upgrade/cross-OS des bundles complets et simulation de sauvegardes interversion.
- [ ] **158 · GH + PC** — Évaluer RAM CPU disque en CI 8k/32k/100k selon budget, garder preuves exactes sans extrapolation.
- [ ] **159 · GH + Décision** — Réconcilier indicateurs E2, licence, métadonnées, signature, provenance, documentation et NO-GO.

### V21 — TOUT À LA FIN : tests physiques et endurance (sur deux vrais PC)

- [ ] **160 · 2PC** — Pré-vol matériel : deux machines fiables, santé stockage/RAM, réseau LAN privé, versions **identiques** et sauvegardes propres.
- [ ] **161 · PC** — Vérification manuelle installation de l'app desktop, wallet graphique et nœud sur Windows/Linux si disponibles.
- [ ] **162 · 2PC** — Deux PC physiques : découverte/configuration de pairs, synchronisation bidirectionnelle, forks, consensus et comparaison tip/work.
- [ ] **163 · 2PC** — Transactions signées jetables A→B puis B→A par wallet GUI, minage local, confirmation puis reorg/réémission.
- [ ] **164 · 2PC** — Explorateur sur chaque machine concordant après sync, historique et balances correctes.
- [ ] **165 · 2PC** — Partition/reconnexion, interruptions TCP, arrêts forcés/reboots, coupure mineur, disque saturé contrôlé et restaurations.
- [ ] **166 · 2PC** — Mesurer charge CPU/RAM/disque/réseau sur deux vraies machines en continu avec preuves SHA et journaux.
- [ ] **167 · 2PC** — Répéter paliers 1 h, 4 h, 24 h, **72 h réelles** (aucune simulation ne les remplace).
- [ ] **168 · 2PC** — Vérifier 100k+ blocs réels sur deux machines si ressources suffisantes, sans compromettre équipement.
- [ ] **169 · 2PC** — Étiqueter explicitement chaque incident, durée et limite ; aucune campagne partielle requalifiée en succès.
- [ ] **170 · Décision** — Décider E3 GO/NO-GO **pour périmètre strict et borné**, aucune release ni fonds réels automatiques.

### V22 — ULTIME ÉTAPE : revue E1 par une personne extérieure au projet / décision sécurité

- [ ] **171 · AUDIT** — Personne qualifiée extérieure au projet, avec indépendance et éventuels conflits d'intérêts déclarés : périmètre cryptographie/consensus/wallet/bridge/P2P/indexeur/releases au SHA final. Les revues déjà effectuées par le responsable et les agents restent des vérifications internes documentées.
- [ ] **172 · AUDIT** — Reproductions, rapport signé, corrections, re-audit indépendant, risques résiduels et politique réponse incidents.
- [ ] **173 · AUDIT + Décision** — Décision distincte et explicitement approuvée avant toute utilisation de fonds réels/mainnet ; E1 reportée, **jamais assimilée à une CI verte**.
