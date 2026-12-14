# Inclusion d’un paiement du testnet ARETOVUS

L’explorateur relit un snapshot local vérifié. La recherche habituelle par
`--txid` contrôle désormais le chemin de Merkle avant de renvoyer le bloc.
Le format de cette recherche reste identique. Pour obtenir le chemin
séparément, utiliser `--proof` avec un identifiant de 64 caractères hexadécimaux minuscules.

## Contrôle hors ligne

Depuis la racine du dépôt, avec un dossier de test et un shell Bash,
renseigner DATA, TXID, BLOCK, INDEX et COUNT à partir de références vérifiées.
BLOCK est l’empreinte du bloc contenant le paiement, INDEX la position à
partir de zéro et COUNT le nombre de transactions du bloc. Ne pas recopier
ces valeurs depuis la preuve à contrôler.

```bash
set -o pipefail
cargo run --locked -q -p aretovus-node --bin aretovus-explorer -- \
  --data-dir "$DATA" --proof "$TXID" |
  python3 apps/desktop/scripts/verify_inclusion.py \
    --txid "$TXID" --block "$BLOCK" --index "$INDEX" --count "$COUNT"
```

Le lecteur accepte au plus 2 048 octets, 10 000 feuilles et 14 voisins.
Il vérifie le réseau, l’empreinte de l’en-tête canonique de 117 octets,
l’ordre des voisins et la racine. Le nombre de feuilles n’est pas écrit
directement dans l’en-tête. Le dernier nœud d’un niveau impair est doublé.
La comparaison au nombre attendu évite de déduire la taille de l’arbre de
sa seule racine. Le fichier contient des identifiants publics susceptibles
de relier des paiements. Aucune clé privée n’est nécessaire.

## Limites

Une preuve valide reste valable pour le bloc fourni si ce bloc quitte la
chaîne active. Relire le nœud pour connaître le sommet et les confirmations.
Après réorganisation, un paiement absent de la branche active renvoie
`not_found`, sans chemin. Une erreur de lecture ne prouve pas une absence.
Ce lecteur ne valide ni le travail cumulé, ni les signatures, ni le solde.

Exécuter `python3 apps/desktop/scripts/test_verify_inclusion.py` et
`cargo test --locked -p aretovus-node --bin aretovus-explorer`.
Le vecteur synthétique partagé contrôle les domaines et le dernier chemin
d’un arbre à trois feuilles. Le test du ZIP Windows utilise un paiement signé.
