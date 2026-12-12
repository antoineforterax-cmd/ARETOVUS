# Transactions de référence avant la mise à jour Dalek

Ces exemples synthétiques ne proviennent pas de comptes réels. Ils figent les octets canoniques complets, clés publiques et signatures incluses, sans clé privée.

| Fichier | Réseau | Test producteur dans signature.rs |
| --- | --- | --- |
| v1.hex | Regtest | accepts_signature_for_canonical_signing_digest |
| v2.hex | Regtest | hybrid_v2_requires_both_ed25519_and_ml_dsa_65_signatures |
| v3.hex | Testnet | native_post_quantum_v3_uses_only_ml_dsa_65 |

Base `caa94228b2fb769e3a5ea479ea5fd07485744489`, ed25519-dalek 2.2.0 et curve25519-dalek 4.1.3. La [capture isolée](https://github.com/antoineforterax-cmd/ARETOVUS/actions/runs/48916580726) au commit `68a1221481e5a38e850238b27e42897e642b2932` imprime chaque transaction avant mutation avec `to_canonical_bytes()`. Chaque ligne contient au maximum 64 octets en hexadécimal, dans l’ordre des indices VECTOR. La capture utilise le verrou d’origine.

Rejouer depuis la racine avec `cargo test --locked -p aretovus-core --test signature_replay`. Garder les fichiers fixes lors des mises à jour de dépendances. Ces trois cas ne couvrent pas toutes les archives historiques.
