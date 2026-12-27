# Comparatif SBR (profil 5) — 64, 96 et 128 kb/s

Test logiciel du 2026-12-23 sur la version 2026.1.1, avec le profil 5 SBR
(`--sbr`). Les profils existants ne sont pas modifiés.

## Corpus et méthode

Même corpus que [`benchmark-64-ps.md`](benchmark-64-ps.md) : quatre extraits
réels de 30 s, 44,1 kHz stéréo 16 bits (`01_studio`, `08_live`, `22_live`,
`ave_maria`). Encodage CBR avec les binaires release `taa` et `quality`.

Modes comparés à chaque débit :

- `scalar` : profil 0 par défaut ;
- `sbr` : profil 5, cœur TAA à demi fréquence (22,05 kHz) + SBR QMF.

## Résultats moyens sur les 4 extraits

| Débit | Mode | F % | >1× % | >4× % | Excès | segSNR | LSD |
|---|---|---:|---:|---:|---:|---:|---:|
| 64 kb/s | `scalar` | 47,11 | 78,3 | 36,8 | 4,28 | 18,1 | 23,7 |
| 64 kb/s | `sbr` | **52,04** | **71,9** | **33,0** | 5,52 | **18,8** | **20,7** |
| 96 kb/s | `scalar` | 70,25 | 55,7 | 11,9 | 1,37 | 22,1 | 14,6 |
| 96 kb/s | `sbr` | **75,10** | **46,2** | 12,1 | 1,73 | **22,4** | 16,2 |
| 128 kb/s | `scalar` | 86,83 | 30,7 | 3,5 | 0,50 | 25,7 | 21,3 |
| 128 kb/s | `sbr` | **89,09** | **22,4** | 5,0 | 0,63 | 24,9 | **15,1** |

## Détail par extrait (fidélité F %)

| Extrait | 64 scalar | 64 SBR | 96 scalar | 96 SBR | 128 scalar | 128 SBR |
|---|---:|---:|---:|---:|---:|---:|
| `01_studio` | 42,93 | 46,41 | 66,73 | 69,97 | 84,25 | 85,32 |
| `08_live` | 54,01 | 59,59 | 82,33 | 85,05 | 97,20 | 96,11 |
| `22_live` | 47,13 | 50,71 | 64,99 | 72,66 | 80,23 | 87,15 |
| `ave_maria` | 44,37 | 51,44 | 66,96 | 72,74 | 85,65 | 87,79 |

## Lecture

- SBR améliore la fidélité moyenne aux trois débits : **+4,9 points à
  64 kb/s**, **+4,9 points à 96 kb/s**, **+2,3 points à 128 kb/s**.
- Le pourcentage de bandes au-dessus du seuil (`>1×`) baisse nettement dans
  les trois cas, avec un gain particulièrement visible sur les extraits live.
- Le `segSNR` est proche ou meilleur à 64/96 kb/s ; le `LSD` est meilleur à
  64 et 128 kb/s, légèrement moins bon à 96 kb/s.
- Les dépassements sévères (`>4×`, excès) restent proches du scalaire, avec
  une légère hausse à 64 et 128 kb/s : SBR reconstruit l'enveloppe et la
  texture hautes fréquences, pas la forme d'onde exacte.
- Le profil 5 est un premier prototype : enveloppes fixes (2 par trame),
  8 groupes de fréquences, bruit et rotation quantifiés grossièrement. Une
  grille adaptative et un réglage plus fin des patchs pourraient encore
  améliorer le résultat.

## Limites

- Quatre extraits de 30 s, sans campagne d'écoute ni comparaison à Opus/AAC.
- Les métriques restent des proxys objectifs ; le rendu des aigus et des
  transitoires doit être validé à l'écoute.
