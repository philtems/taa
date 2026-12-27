# Étude débit-distorsion — PVQ gain/forme

Étude hors codec, avant d'ajouter un profil PVQ au format. Elle compare, sur
de vraies bandes MDCT TAA, la quantification scalaire compandée actuelle et un
PVQ gain/forme à budget de bits estimé égal.

## Méthode

- Corpus : les quatre extraits d'une minute du benchmark 2026.0.9.
- Analyse MDCT longue de TAA (1024 bins), modèle psy de TAA.
- Bandes au-dessus de 4 kHz, une trame sur quatre.
- Scalaire : pas `2^(e/4)` pour `e = -32..63`, coût entropique estimé
  (zéro / exposant / mantisse / signe) + 5 bits de gain.
- PVQ : `g = ||X||_2`, forme quantifiée par recherche gloutonne
  (`quantize_shape_greedy`), gain optimal puis quantifié sur un quart d'octave,
  coût = index combinatoire + signes + code de `K` + 5 bits de gain.
- Pour chaque point PVQ, on compare l'erreur PVQ à la meilleure erreur
  scalaire de coût inférieur ou égal.

Le coût scalaire est une estimation, pas le range coder réel ; l'étude sert à
décider si le PVQ mérite un profil, pas à prédire exactement l'indice final.

## Résultats

`mean_err_ratio` est le rapport moyen `erreur_PVQ / erreur_scalaire` à coût
égal. En dessous de 1, le PVQ est meilleur.

| Extrait | Bandes | Victoires | Défaites | Égalités | mean_err_ratio |
|---|---:|---:|---:|---:|---:|
| 01 studio | 18 042 | 94 768 | 46 465 | 4 557 | 0,919 |
| 07 live | 17 765 | 100 641 | 41 488 | 4 521 | 0,861 |
| 22 live | 17 590 | 89 070 | 44 376 | 4 491 | 0,950 |
| 29 live | 18 051 | 86 936 | 44 000 | 4 468 | 0,929 |
| **Total** | 71 448 | 371 415 | 176 329 | 18 037 | **0,915** |

Soit environ **8,5 % d'erreur de bande en moins** à budget estimé égal. Le
PVQ gagne sur les passages live, et reste légèrement positif sur le morceau
studio.

## Ce que cela ne prouve pas

- Le coût scalaire est approximé ; le range coder adaptatif réel peut être
  meilleur ou moins bon.
- L'allocation PVQ `K`/gain, le codage des gains, la stéréo, PNS, l'intensité
  et les trames courtes ne sont pas encore intégrés.
- Le gain en MSE ne se traduit pas directement en points d'indice de fidélité.

## Conclusion

Le gain est réel mais modéré. Il justifie un profil 2 expérimental, avec
allocation `K`/gain dédiée et repli scalaire, plutôt qu'un simple recodage
entropique comme le PVQ-lite. Les prochaines étapes sont :

1. quantifieur PVQ gain/forme par bande, avec gain quantifié et `K` choisi
   selon le seuil psy ;
2. allocation de `K` sous contrainte de capacité ;
3. syntaxe profil 2 (longues trames d'abord, courtes en scalaire) ;
4. mesures 64/96 et écoute A/B.

## Suivi — premier prototype du profil 2

Un prototype de profil 2 a été implémenté dans une branche locale
(`pvq-profile2-prototype`, commit `ca66190`) : trames longues PVQ gain/forme,
trames courtes scalaires, stéréo L/R et M/S full-band, `K` choisi selon le
seuil psy puis ajusté à la capacité CBR, gains codés par les scalefactors
DPCM existants.

Résultat sur un extrait mono de 10 s à 64 kb/s, sans post-traitement :

| | Fidélité | Bits scalefactors / trame | Bits coefficients / trame |
|---|---:|---:|---:|
| scalaire | **86,63 %** | ~108 | ~1200 |
| PVQ profil 2 | 80,85 % | ~316 | ~978 |

Le prototype est moins bon que le scalaire. Le facteur limitant est le coût
des gains : les gains optimaux par bande varient rapidement et coûtent
~316 bits/trame en DPCM, contre ~108 bits pour les pas scalaires lissés. Le
PVQ perd donc ~200 bits de budget pour les pulses. L'étude ci-dessus, qui
facturait forfaitairement 5 bits de gain par bande aux deux quantifieurs,
surestimait ce coût pour le scalaire et ne modélisait pas cette difficulté.

Une seconde variante a été testée dans la même branche : **PVQ à pas fixe
non normalisé**. Le pas scalaire lissé sert de gain fixe et le décodeur
reconstruit `pas × q` ; la norme L2 de `q` porte l'amplitude. Sur le même
extrait mono de 10 s à 64 kb/s, sans post-traitement :

| | Fidélité | Bits scalefactors / trame | Bits coefficients / trame |
|---|---:|---:|---:|
| scalaire | **86,63 %** | ~108 | ~1200 |
| PVQ pas fixe | 79,38 % | ~101 | ~1254 |

Le PVQ pas fixe consomme même davantage de bits de coefficients pour une
qualité inférieure : l'indexation combinatoire uniforme est moins efficace
que le codage entropique adaptatif du scalaire compandé, et le pas linéaire
unique ne remplace pas le companding 3/4.

Le profil 2 n'est pas fusionné. Pistes avant de poursuivre : codage fin des
gains (résidus d'environ ±8 quarts d'octave mesurés, donc coûteux sans
prédiction), prédiction inter-trame des gains — qui casserait l'indépendance
des trames —, ou PVQ à pas fixe non normalisé. En l'état, le scalaire +
spreading/folding/anti-collapse reste la référence.

## Reproductibilité

L'étude est un binaire séparé dans
`/PNY-900Gb/Temp/taa-pvq-study` ; elle n'ajoute aucune dépendance au crate.
