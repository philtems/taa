# Comparatif 64 kb/s — modes et profils (dont profil 4 PS)

Test logiciel réalisé le 2026-12-23 sur la version 2026.1.1 avec le profil 4
stéréo paramétrique (`--ps`). Les autres profils ne sont pas modifiés.

## Corpus

Quatre extraits réels de **30 s**, **44,1 kHz stéréo 16 bits**, découpés de
25 s à 55 s :

- `01_studio` — « C'est à qui le tour » (studio) ;
- `08_live` — « Diégo, libre dans sa tête » (live) ;
- `22_live` — « Sensualité » (live) ;
- `ave_maria` — « Ave Maria de Caccini » (classique, rééchantillonné depuis
  48 kHz).

Les extraits ont été décodés/rééchantillonnés en WAV PCM 16 bits avec
`ffmpeg`, puis encodés en CBR 64 kb/s avec les binaires `taa` et `quality` en
profil release.

## Modes comparés

| Nom | Encodage | Décodage |
|---|---|---|
| `scalar` | profil 0, réglages par défaut (`-b 64`) | post-traitements 64 kb/s par défaut |
| `scalar_nopost` | profil 0, défauts | `--no-spread --no-fold --no-anti-collapse --no-short-post` |
| `scalar_pns` | profil 0, `--pns` | défauts |
| `scalar_noint` | profil 0, `--no-intensity` | défauts |
| `pvq` | profil 1, `--pvq` | défauts |
| `reservoir` | profil 2, `--reservoir` | défauts |
| `ps` | profil 4, `--ps` | défauts (PS sans post-traitement) |

## Indicateurs

- **F** : indice de fidélité du binaire `quality` (pourcentage moyen de
  bandes-trames dont le bruit de quantification reste sous le seuil de
  masquage TAA ; voir `benchmark-2026.1.0.md`).
- **>1× / >4×** : pourcentage de bandes-trames dont le bruit dépasse 1× ou 4×
  le seuil de masquage.
- **Excès** : moyenne de `max(0, bruit/seuil - 1)`.
- **segSNR** : SNR segmental sur trames de 1024 échantillons, borné à
  `[-10, 35]` dB, moyenne sur les deux canaux.
- **LSD** : distance spectrale log, STFT 2048 points fenêtre Hann, pas 1024,
  moyenne sur trames et canaux.
- **Side dB** : `10 log10(énergie_side_décodée / énergie_side_originale)` ;
  mesure grossière de la largeur stéréo.
- **Side corr** : corrélation entre le side original `(L-R)/2` et le side
  décodé.

## Résultats moyens sur les 4 extraits

Les valeurs entre parenthèses sont `min–max` sur les quatre extraits.

| Mode | F % | >1× % | >4× % | Excès | segSNR | LSD | Side dB | Side corr |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `scalar` | 47,11 (42,93–54,01) | 78,35 (70,73–83,53) | 36,78 (30,01–42,25) | 4,28 (2,78–5,67) | 18,13 (14,99–21,55) | 23,71 (19,06–27,45) | 0,23 (0,03–0,43) | 0,97 (0,93–1,00) |
| `scalar_nopost` | 47,59 (43,60–54,15) | 78,20 (70,67–83,27) | 36,04 (29,79–41,69) | 4,21 (2,76–5,60) | 18,31 (15,16–21,71) | 32,57 (28,91–36,67) | 0,22 (0,03–0,42) | 0,97 (0,93–1,00) |
| `scalar_pns` | 46,68 (42,55–53,44) | 78,46 (71,00–83,43) | 37,78 (31,13–42,63) | 4,42 (2,94–5,83) | 17,98 (14,76–21,48) | 22,83 (17,65–27,03) | 0,23 (0,03–0,44) | 0,96 (0,93–1,00) |
| `scalar_noint` | 47,11 (43,11–53,92) | 78,22 (70,73–83,14) | 36,89 (30,22–42,19) | 4,47 (2,82–6,21) | 18,15 (15,07–21,55) | 23,25 (17,87–27,48) | 0,23 (0,04–0,44) | 0,97 (0,93–1,00) |
| `pvq` | 47,09 (42,90–53,94) | 78,35 (70,78–83,55) | 36,78 (30,12–42,35) | 4,31 (2,80–5,76) | 18,12 (14,98–21,53) | 23,70 (19,06–27,52) | 0,23 (0,03–0,43) | 0,97 (0,93–1,00) |
| `reservoir` | 47,17 (43,04–53,71) | 78,13 (70,97–83,24) | 36,86 (30,48–42,63) | 4,28 (2,82–5,61) | 18,13 (15,02–21,48) | 23,66 (19,12–27,65) | 0,23 (0,03–0,42) | 0,97 (0,93–1,00) |
| `ps` | **47,36** (43,83–53,52) | **76,70** (69,07–81,60) | 38,39 (33,52–42,98) | 5,38 (3,59–6,69) | 17,90 (14,77–20,87) | 29,17 (28,01–30,43) | 0,19 (0,02–0,37) | 0,96 (0,91–0,99) |

## Détail `scalar` vs `ps`

| Extrait | Mode | F % | >1× % | >4× % | Excès | segSNR | LSD | Side dB | Side corr |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `01_studio` | `scalar` | 42,93 | 83,5 | 39,4 | 5,67 | 15,0 | 19,1 | +0,39 | 0,94 |
| `01_studio` | `ps` | 43,83 | 81,6 | 40,6 | 6,50 | 14,8 | 28,9 | +0,32 | 0,91 |
| `08_live` | `scalar` | 54,01 | 70,7 | 30,0 | 2,78 | 20,4 | 25,3 | +0,06 | 0,99 |
| `08_live` | `ps` | 53,52 | 69,1 | 33,5 | 3,59 | 20,3 | 28,0 | +0,05 | 0,99 |
| `22_live` | `scalar` | 47,13 | 79,7 | 35,4 | 3,98 | 15,6 | 23,0 | +0,43 | 0,93 |
| `22_live` | `ps` | 47,19 | 78,9 | 36,5 | 4,73 | 15,6 | 29,4 | +0,37 | 0,92 |
| `ave_maria` | `scalar` | 44,37 | 79,4 | 42,2 | 4,68 | 21,5 | 27,5 | +0,03 | 1,00 |
| `ave_maria` | `ps` | 44,90 | 77,2 | 43,0 | 6,69 | 20,9 | 30,4 | +0,02 | 0,99 |

## Utilisation de PS

Sur les trames longues, le mode PS a été choisi pour :

| Extrait | Trames PS | Repli court | Repli long | Total trames |
|---|---:|---:|---:|---:|
| `01_studio` | 1264 | 17 | 12 | 1293 |
| `08_live` | 1217 | 4 | 72 | 1293 |
| `22_live` | 1240 | 53 | 0 | 1293 |
| `ave_maria` | 1131 | 1 | 161 | 1293 |

Le repli long correspond aux trames où PS n'était pas viable ou ne tenait pas
dans la capacité ; les trames courtes restent en stéréo scalaire.

## Lecture

- **PS est globalement au niveau du scalaire en fidélité** sur ce corpus :
  +0,25 point de F en moyenne, avec moins de bandes au-dessus du seuil
  (-1,6 point de `>1×`). En revanche, quand une bande dépasse le seuil, l'écart
  est plus marqué (`>4×` +1,6 point, excès 5,38 contre 4,28).
- Les métriques de forme d'onde et de spectre sont défavorables à PS
  (`segSNR` -0,2 dB, LSD +5,5 dB) : c'est attendu, le side aigu est synthétisé
  et décorrélé, donc il ne peut pas coïncider échantillon par échantillon avec
  l'original. La largeur stéréo reste proche (`side` +0,19 dB contre +0,23 dB,
  corrélation du side 0,96 contre 0,97).
- Le réglage initial à 1,2 kHz donnait 44,1 % de F en moyenne ; passer la
  coupure PS à 3 kHz (alignée sur le début de l'intensité stéréo) remonte à
  47,36 % et améliore nettement la comparaison. Le réglage reste à affiner.
- Les autres outils à 64 kb/s sont quasi neutres sur ce corpus :
  - `scalar_nopost` gagne 0,48 point de F mais perd beaucoup en LSD ;
  - `scalar_pns` perd 0,43 point ;
  - `scalar_noint`, `pvq` et `reservoir` restent dans le bruit de mesure
    (±0,1 point), avec des effets variables selon l'extrait.

## Limites

- Quatre extraits de 30 s ne remplacent pas une campagne d'écoute ni un
  corpus plus large.
- L'indice F et le LSD sont des proxys objectifs : ils pénalisent
  structurellement la synthèse paramétrique du side et ne mesurent pas
  l'image stéréo perçue.
- Aucun codec externe (Opus, AAC) n'est comparé ici ; le test porte uniquement
  sur les modes et profils TAA à 64 kb/s.
- Conclusion actuelle : PS n'est pas un gain objectif net à 64 kb/s, mais il
  reste compétitif et doit être départagé à l'écoute, en particulier sur les
  aigus et la stabilité de l'image stéréo.
