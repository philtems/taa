# Benchmark de fidélité — TAA 2026.0.9

Ce document décrit le comparatif de fidélité des six débits TAA sur des
extraits de musique réelle d'une minute. Il n'est pas normatif.

## Corpus

Quatre extraits de **60 s**, **44,1 kHz stéréo 16 bits**, tirés des FLAC des
Enfoirés 2026, à partir de 25 s :

- `01 - Tout se casse (Version radio)` — studio ;
- `07 - Mauvais garçon (Live)` — live ;
- `22 - Sensualité (Live)` — live ;
- `29 - Tout se casse (Live)` — live.

Encodage avec les réglages par défaut de TAA 2026.0.9 : TNS actif,
allocation par bande, intensité stéréo, PNS désactivé, tilt et lissage
automatiques selon le débit (tilt 8 et médiane 7 + arrondi 2 à 64/96,
tilt 8 et médiane 7 à 128, pas de tilt au-delà).

## Indice de fidélité

Pour chaque trame et chaque bande, on calcule le rapport

    r = énergie du bruit de quantification / seuil de masquage

à partir de l'analyse MDCT longue et du modèle psychoacoustique de TAA. L'indice
est la moyenne, sur toutes les bandes et toutes les trames des deux canaux :

    F = 100 × moyenne( 1 / (1 + max(0, r - 1)) )

- **100 %** : toutes les erreurs sont au niveau ou sous le seuil de masquage ;
- **50 %** : l'excès moyen vaut environ un seuil (bruit ≈ 2× le seuil) ;
- **0 %** : bruit très largement au-dessus du masquage.

C'est un **indice de conformité au masquage**, propre à TAA. Ce n'est pas un
score PEAQ, ViSQOL ou ODG, et il ne se compare pas directement aux scores MOS
publiés. Le segSNR et la distance spectrale log (LSD) sont donnés comme
contrôles purement signal.

## Résultats

Moyennes sur les 4 extraits. `min–max` donne la dispersion entre morceaux.

| Débit | Fidélité | min–max | segSNR | LSD | Bandes > seuil | Bandes > 4× seuil | Excès moyen |
|---|---|---|---|---|---|---|---|
| 64 kb/s | **50,70 %** | 47,66–53,63 | 17,21 dB | 35,84 dB | 76,95 % | 30,33 % | 3,293 |
| 96 kb/s | **72,82 %** | 65,58–78,02 | 20,73 dB | 27,47 dB | 53,93 % | 8,98 % | 1,093 |
| 128 kb/s | **87,83 %** | 80,07–92,70 | 23,89 dB | 21,44 dB | 29,69 % | 2,86 % | 0,405 |
| 192 kb/s | **97,92 %** | 95,91–99,11 | 26,48 dB | 18,25 dB | 6,76 % | 0,17 % | 0,052 |
| 256 kb/s | **99,67 %** | 99,15–99,94 | 31,15 dB | 13,85 dB | 1,14 % | 0,03 % | 0,007 |
| 384 kb/s | **100,00 %** | 99,99–100,00 | 39,31 dB | 6,05 dB | 0,02 % | 0,00 % | 0,000 |

« Bandes > seuil » est le pourcentage de bandes-trames dont le bruit dépasse
le seuil de masquage ; « > 4× seuil » celles qui le dépassent de plus de
12 dB.

## Lecture

- Le saut le plus important est **64 → 96 kb/s** (+22 points), puis
  **96 → 128** (+15).
- **128 kb/s** est bon mais encore loin de la transparence sur ce corpus
  (88 %, 30 % des bandes-trames au-dessus du seuil).
- **192 kb/s** approche la transparence (98 %, moins de 7 % des bandes-trames
  au-dessus du seuil, 0,17 % à plus de 4×).
- **256 kb/s** est quasi transparent (99,7 %) ; **384 kb/s** arrondit à
  100,00 %.
- Les morceaux live sont généralement les plus difficiles (bornes basses des
  plages à 96/128 kb/s), le morceau studio plutôt en haut.

## Note — spreading décodeur

Depuis l'ajout des post-traitements décodeur, les décodages à 64 et 96 kb/s
appliquent par défaut le spreading `3,8000,0.05`, le folding `0.1,8000` sur
les trames longues et courtes, et l'anti-collapse `0.3,4000` sur les trames
courtes. Sur le même corpus, l'indice devient 50,10 % à 64 kb/s et 72,13 % à
96 kb/s, mais l'écoute A/B préfère ce rendu (moins d'« oiseaux », de trous et
d'attaques métalliques). Les valeurs du tableau ci-dessus restent celles de
TAA 2026.0.9 sans ces post-traitements ; `--no-spread`, `--no-fold`,
`--no-anti-collapse` et `--no-short-post` permettent de retrouver exactement
l'ancien décodage.

## Limites

- Quatre extraits ne remplacent pas une campagne d'écoute ; l'indice est un
  proxy objectif.
- L'indice dépend du modèle psy de TAA et du réglage de l'encodeur ; il sert à
  comparer les débits TAA entre eux, pas à classer TAA face à Opus/AAC sur des
  scores publiés.
- Les valeurs de segSNR et LSD sont sensibles aux trous spectraux et à la
  phase ; elles complètent l'indice mais ne le remplacent pas.
- Le benchmark utilise les réglages par défaut. PNS, tilt ou lissage modifiés
  peuvent déplacer les chiffres.
