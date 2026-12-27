# TAA — TeMS Advanced Audio — Format v1 (brouillon de travail)

Statut : **brouillon de travail**, non normatif. Décisions verrouillées le
2026-12-13 (v0), puis évolution v1 le 2026-12-13 : ajout du PNS (substitution
de bruit perceptuelle) et de l'intensité stéréo pour les bas débits. Ce
document décrit le bitstream et le conteneur ; il ne contient pas de code. Les
points marqués **À FIGER** doivent être validés (test TDAC, génération des
tables, écoute) avant de devenir normatifs.

## 1. Portée

- Musique, 44,1 kHz et 48 kHz uniquement.
- Mono (1 canal) et stéréo (2 canaux). La stéréo est la cible de qualité.
- Entrée/sortie PCM 16 bits signé, entrelacé.
- Débits CBR : 64, 96, 128 (défaut), 192, 256, 384 kb/s. Le profil 3
  « léger » se limite à 128, 192, 256 et 384 kb/s.
- MDCT, blocs longs 1024, blocs courts 128 (trames longues uniquement dans le
  profil 3).
- PNS disponible ; intensité stéréo, tilt spectral et lissage des
  scalefactors activés à 64/96/128 kb/s.
- Licence du projet : GPL-2.0-or-later. Pas de dépendance, pas de `unsafe`.

## 2. Conventions

- Dans le bitstream, les bits sont empaquetés **MSB d'abord** dans chaque
  octet. Les champs multi-bits sont écrits MSB d'abord.
- Dans le conteneur, les entiers sont **little-endian**.
- Le décodeur peut utiliser IEEE-754 double. La conformité est définie par
  tolérance (±1 LSB sur la sortie 16 bits), pas par bit-exactitude.
- `fs` ∈ {44100, 48000}. `nch` ∈ {1, 2}.
- Version de flux et de trame : **1**.
- Constantes de transformée : `N = 1024`, `Ns = 128`, 8 blocs courts par trame.
- Une trame couvre `N` échantillons par canal.

## 3. Vue d'ensemble du flux

Un fichier `.taa` = conteneur (en-tête, chunks optionnels) + suite de trames.

Une trame = en-tête de 32 bits, CRC optionnel de 16 bits, puis charge utile
codée par range coder, complétée par du padding jusqu'à la taille nominale de
la trame.

Les trames sont **indépendantes** : aucune prédiction inter-trame, aucun
réservoir de bits. Le seul état qui traverse une frontière de trame est
le recouvrement MDCT (les 1024 échantillons de recouvrement du bloc courant
avec le bloc précédent).

## 4. Trames et CBR

Durée de trame : `N / fs`, soit 23,22 ms à 44,1 kHz et 21,33 ms à 48 kHz.

Taille nominale en octets :

    nominal_bytes = floor(bitrate * 128 / fs)

Le bit `padding` de l'en-tête ajoute 1 octet. L'encodeur maintient un
accumulateur pour que la moyenne soit exacte :

    R = (bitrate * 128) mod fs
    acc += R
    if acc >= fs: padding = 1; acc -= fs

Table des tailles nominales (octets/trame) :

| Débit  | 44,1 kHz | 48 kHz |
|--------|----------|--------|
| 64k    | 185      | 170    |
| 96k    | 278      | 256    |
| 128k   | 371      | 341    |
| 192k   | 557      | 512    |
| 256k   | 743      | 682    |
| 384k   | 1114     | 1024   |

Le décodeur ne connaît pas la longueur de la charge utile : il décode un
nombre fixe de symboles (déterminé par `nch`, `block_type` et les tables de
bandes), puis ignore les octets restants. Le padding doit fournir au moins
4 octets de zéros après le dernier symbole pour la terminaison du range coder.

**Réservoir.** Absent dans les profils 0, 1 et 3 : le champ `reservoir` de
l'en-tête vaut 0. Le profil 2 expérimental ajoute un réservoir de bits
(voir §15.1).

## 5. En-tête de trame (32 bits)

| Champ          | Bits | Valeur / sens                                   |
|----------------|------|-------------------------------------------------|
| sync           | 12   | `0xFFF`                                          |
| version        | 3    | 1                                                |
| profile        | 2    | 0 (musique)                                      |
| bit_depth      | 1    | 0 = 16 bits (1 réservé)                          |
| fs_index       | 2    | 0 = 44100, 1 = 48000, 2–3 réservés               |
| br_index       | 3    | 0=64, 1=96, 2=128, 3=192, 4=256, 5=384, 6–7 rés. |
| channel_mode   | 2    | 0 = mono, 1 = stéréo, 2–3 réservés               |
| block_type     | 2    | 0=long, 1=start, 2=short, 3=stop                 |
| padding        | 1    | ajoute 1 octet à la trame                        |
| crc_flag       | 1    | 1 = CRC-16 présent après l'en-tête               |
| reservoir      | 1    | profil 0/1/3 : 0 ; profil 2 : extension présente   |
| reserved       | 2    | profil 0/1/3 : 0 ; profil 2 : 2 bits hauts de begin |

Le `block_type` est **au niveau trame** : les deux canaux partagent le même
type de bloc (commutation couplée). Si `crc_flag = 1`, un CRC-16/CCITT-FALSE
suit l'en-tête, calculé sur l'en-tête (champ CRC à zéro) et la charge utile.

## 6. Charge utile : ordre de décodage

La charge utile est un unique flux range-codé, commun aux deux canaux. Le
décodeur décode les symboles dans cet ordre exact :

1. Pour chaque canal `ch = 0..nch-1` : `global_gain[ch]` (8 bits uniformes).
2. Si `nch = 2` : mode stéréo (voir §11), y compris `ms_start_band`,
   `intensity_mode`/`intensity_start_band`, `pns_mode`/`pns_start_band`.
3. TNS (voir §13) : en mono, un jeu de paramètres après l'en-tête PNS ; en
   stéréo, deux jeux (gauche et droite) après l'en-tête stéréo. Les trames
   courtes n'ont pas de TNS.
4. Pour chaque canal `ch = 0..nch-1` :
   a. `scalefactor[ch][b]` pour toutes les bandes, en DPCM (voir §9).
   b. `pns_flag[ch][b]` pour les bandes `b >= pns_start_band` (voir §12) ;
      si le drapeau vaut 1, l'énergie PNS `pns_energy[ch][b]` suit et la bande
      n'a pas de coefficients.
   c. Si `ch = 1` et `intensity_mode = 1` : `intensity_flag[b]` pour les
      bandes `b >= intensity_start_band` (voir §11) ; si le drapeau vaut 1,
      l'échelle d'intensité `intensity_scale[b]` suit et le canal 1 n'a pas de
      coefficients dans cette bande.
   d. Pour chaque bande non PNS et non intensité : drapeau « bande active »
      puis coefficients quantifiés `q[ch][k]`.
5. Fin de trame, terminaison du range coder, padding.

Pour `block_type = 2` (short), l'étape 3d parcourt les 8 blocs courts
`j = 0..7`, chacun avec `Ns` coefficients.

Dans le profil 3, cet ordre est réduit : le type de bloc est toujours long
(0), la charge utile commence par `global_gain[ch]`, puis le mode M/S pleine
bande (stéréo uniquement) et le TNS par canal ; chaque canal porte ensuite ses
scalefactors et ses coefficients scalaires, sans en-tête ni drapeau PNS ou
intensité. Voir §15.2.

## 7. MDCT et fenêtres

### 7.1 Transformée

Pour un bloc de `N` coefficients et une fenêtre `w[0..2N-1]` :

    X[k] = sum_{n=0}^{2N-1} w[n] x[n] cos( (pi/N) (n + 1/2 + N/2)(k + 1/2) )

    y[n] = (2/N) sum_{k=0}^{N-1} X[k] cos( (pi/N) (n + 1/2 + N/2)(k + 1/2) )

La reconstruction est `x_rec[n] += w[n] y[n]`, le bloc suivant étant décalé de
`N` échantillons. Pour les blocs courts, `N` est remplacé par `Ns` et le
décalage par `Ns`.

### 7.2 Position des blocs courts (alignement centré)

Les 8 blocs courts d'une trame sont centrés sur la fenêtre longue. Le bloc
court `j` (`j = 0..7`) commence à l'offset

    s0 + j*Ns,  avec s0 = N/2 - Ns/2 = 448

par rapport au début de la trame. Sa fenêtre couvre
`[s0 + j*Ns, s0 + j*Ns + 2Ns)`. Le groupe s'étend donc de 448 à 1600, soit
576 échantillons au-delà de la fin de la trame : l'encodeur doit disposer d'un
lookahead de 576 échantillons (la latence n'étant pas une contrainte).

Conséquence structurelle : les 448 premiers échantillons de la région de
sortie d'une trame courte ne sont pas couverts par ses blocs courts. Ils sont
reconstruits par la seconde moitié de la trame précédente, qui doit être une
**LONG_START**.

### 7.3 Fenêtres

`W_LONG[n] = sin( pi/(2N) (n + 1/2) )`, `n = 0..2N-1`.

`W_SHORT[n] = sin( pi/(2Ns) (n + 1/2) )`, `n = 0..2Ns-1`.

Avec `N = 1024`, `Ns = 128`, `N/2 - Ns/2 = 448`.

**LONG_START** (transition long → court) :

- `n` dans `[0, N)` : `W_LONG[n]`
- `n` dans `[N, N+448)` : `1`
- `n` dans `[N+448, N+448+Ns)` : `cos( pi/(2Ns) (n - N - 448 + 1/2) )`
- `n` dans `[N+576, 2N)` : `0`

**LONG_STOP** (transition court → long) :

- `n` dans `[0, 448)` : `0`
- `n` dans `[448, 448+Ns)` : `sin( pi/(2Ns) (n - 448 + 1/2) )`
- `n` dans `[576, N)` : `1`
- `n` dans `[N, 2N)` : `W_LONG[n]`

**EIGHT_SHORT** : 8 fenêtres `W_SHORT`, placées aux offsets `448 + j*Ns`,
`j = 0..7`.

Le décodeur effectue les 8 IMDCT courtes, fenêtre chacune, et les additionne
dans un tampon de `2N` aux offsets `448 + j*Ns`. Le recouvrement avec la trame
précédente et la trame suivante se fait ensuite de la manière habituelle :
la région `[0, N)` du tampon est la sortie de la trame, la région `[N, 2N)`
est conservée pour la trame suivante. La queue du groupe court au-delà de `N`
(jusqu'à `1600`) est donc prise en compte par le recouvrement, sans traitement
spécial.

Les zones de recouvrement vérifient `w_a[n]^2 + w_b[n]^2 = 1` :
la LONG_START complète la première fenêtre courte sur 128 échantillons, la
LONG_STOP complète la dernière fenêtre courte de la trame précédente sur 128
échantillons, et les fenêtres longues se complètent entre elles sur `N`.
**À FIGER** : valider numériquement le TDAC sur les quatre types de fenêtre
avant de figer le bitstream.

### 7.4 Séquences de blocs autorisées

    long  -> long | start
    start -> short
    short -> short | stop
    stop  -> long | start

La première trame du flux est `long`. La dernière trame est complétée par des
zéros. Toute autre séquence est invalide et doit être rejetée par le décodeur.

## 8. Bandes

Les bandes sont générées à partir d'une échelle de bark :

    bark(f) = 13 atan(0.00076 f) + 3.5 atan((f/7500)^2)

Le nombre de bandes est **fixe** : 49 bandes longues et 14 bandes courtes,
pour les deux fréquences d'échantillonnage.

Pour les blocs longs, `freq(k) = k * fs / (2N)`, `k = 0..N`.
Pour les blocs courts, `freq(k) = k * fs / (2Ns)`, `k = 0..Ns`.

Génération : on répartit l'intervalle `[0, bark(fs/2)]` en `B` intervalles de
bark égaux (`B = 49` ou `14`). Chaque bord cible est converti en indice de bin
(plus petit bin dont la bark atteint la cible), avec une largeur minimale de
2 bins en long et 1 bin en court, en conservant des bords strictement
croissants et un dernier bord égal à `N` (ou `Ns`). Les tables résultantes
sont normatives et figées en annexe A.

## 9. Quantification et scalefactors

Le pas de quantification de la bande `b` du canal `ch` est :

    Delta = 2^( (global_gain[ch] + scalefactor[ch][b] - 190) / 4 )

`global_gain` ∈ [0, 255]. `scalefactor` ∈ [-64, 63], transmis en DPCM
(7 bits utiles, valeurs hors plage interdites). Le pas suit une échelle de
2^(1/4) en amplitude (≈ 1,5 dB).

Quantification (avec `x` le coefficient MDCT) :

    u = ( |x| / Delta )^(3/4)
    q = floor(u + 1/2), puis q = 0 si q = 0
    signe stocké séparément

Déquantification :

    |x| = q^(4/3) * Delta

Grandes valeurs : `q` est codé par exposant + mantisse (§10) ; aucun plafond
fixe n'est nécessaire pour une entrée 16 bits.

**À FIGER** : calibrer la constante 190 pour que la musique 16 bits typique
utilise le milieu de la plage, et vérifier que le pas minimal (1) reste
suffisamment fin à 384 kb/s.

## 10. Codage entropique

### 10.1 Range coder

Range coder binaire adaptatif, 32 bits de range, low 64 bits, probabilités sur
11 bits (0..2047), mises à jour avec un décalage de 5. Le comportement exact
(initialisation, retenue, terminaison, ordre des octets, padding) est
**normatif** et décrit en annexe C, avec des vecteurs de test.

### 10.2 Modèle

- `global_gain` : 8 bits uniformes (bypass).
- `scalefactor` : DPCM, différence codée en zigzag puis exposant + mantisse
  avec des probabilités adaptatives par classe de bande.
- Coefficients : pour chaque coefficient, si `q = 0`, coder le symbole zéro ;
  sinon coder `e = floor(log2(q)) + 1` (nombre de bits significatifs, 1..25)
  avec un modèle adaptatif dont le contexte est la classe de magnitude du
  coefficient précédent dans la bande, puis `e - 1` bits de mantisse en
  bypass.
- Signe : 1 bit adaptatif par coefficient non nul, contexte = classe de bande.
- Un drapeau adaptatif « bande active » par bande permet de coder les bandes
  entièrement nulles en un seul bit.
- Drapeaux stéréo (M/S, intensity) et PNS : 1 bit adaptatif par drapeau.
- PNS : drapeau par bande + énergie en DPCM (zigzag, exposant + mantisse).
- Intensité : drapeau par bande + échelle en DPCM (zigzag, exposant + mantisse).

Les contextes exacts et l'initialisation des probabilités sont figés en
annexe B.

## 11. Outils stéréo

En mode stéréo, la charge utile commence par :

- `ms_mode` (1 bit) : 0 = L/R, 1 = M/S ;
- si `ms_mode = 1` : `ms_start_band` (6 bits) ; M/S s'applique aux bandes
  `b < ms_start_band`, L/R à partir de `ms_start_band`. `ms_start_band = 0`
  signifie aucune bande M/S, `ms_start_band = B` (49 en long) signifie toutes
  les bandes en M/S ; dans le profil 3, `ms_mode = 1` implique toujours M/S
  pleine bande et le champ `ms_start_band` est absent ;
- `intensity_mode` (1 bit) : 1 = intensité stéréo disponible ;
- si `intensity_mode = 1` : `intensity_start_band` (6 bits) ;
- `pns_mode` (1 bit) : 1 = PNS disponible ;
- si `pns_mode = 1` : `pns_start_band` (6 bits).

Transformée M/S, appliquée aux coefficients MDCT :

    M = (L + R) / sqrt(2)
    S = (L - R) / sqrt(2)

Le décodeur applique l'inverse.

**Intensité stéréo.** Pour les bandes `b >= intensity_start_band`, un drapeau
`intensity_flag[b]` est codé dans le flux du canal 1. Si le drapeau vaut 1,
le canal 1 n'a pas de coefficients : le décodeur reconstruit

    X1[k] = (is[b] / 4) * X0[k]

où `X0` est le canal codé 0 (M si la bande est en M/S, L sinon) et `is[b]`
∈ `[-8, 7]` est transmis en DPCM (voir annexe B). L'échelle couvre donc
`[-2, 1.75]`. Le canal 1 garde ses scalefactors (ils ne servent pas dans les
bandes d'intensité). Le décodeur applique l'intensité avant la transformée
M/S inverse.

**PNS.** Pour les bandes `b >= pns_start_band`, un drapeau `pns_flag[ch][b]`
est codé dans le flux du canal concerné. Si le drapeau vaut 1, la bande n'a
pas de coefficients et une énergie de bruit `pe[ch][b]` est transmise (voir
§12). PNS et intensité sont mutuellement exclusifs pour une bande donnée.

## 12. PNS

Le PNS remplace une bande par du bruit déterministe dont l'énergie est
transmise. Il est destiné aux bandes hautes fréquences bruitées et très
parcimonieusement codées.

- `pns_start_band` (6 bits) limite les drapeaux aux bandes hautes.
- `pns_flag[ch][b]` : 1 bit adaptatif par bande à partir de `pns_start_band`.
- `pns_energy[ch][b]` : indice `pe` ∈ `[0, 63]` codé en DPCM par rapport au
  précédent indice PNS du même canal. L'énergie de la bande est

      E = Delta^2 * 2^(pe/4)

  avec `Delta` le pas de la bande (§9), soit une résolution d'environ
  0,75 dB. Un décodeur qui lit `pe` hors plage rejette le flux.
- Générateur : xorshift32, graine `seed(frame, ch, b)` (voir annexe B.8).
  Les `w` coefficients de la bande reçoivent des valeurs uniformes
  indépendantes de variance `E / w`, ce qui donne une énergie totale `E`.
  Le générateur est normatif.
- PNS n'est pas utilisé dans les trames courtes (`block_type = 2`) : le décodeur
  n'y lit ni drapeau ni énergie PNS.

## 13. TNS

Le TNS (Temporal Noise Shaping) est appliqué aux trames longues, dans le
domaine L/R, avant le mixage M/S à l'encodage et après la reconstruction
M/S/intensité au décodage. Il couvre les bandes `36..B-1` (environ 5 kHz à
Nyquist) avec un filtre LPC d'ordre 4.

**Analyse (encodeur).** Sur les coefficients MDCT de la plage, calculer
l'autocorrélation, puis les coefficients de réflexion `k[1..4]` par
Levinson-Durbin. Les quantifier sur 4 bits dans `[-7, 7]` :

    q[i] = round(k[i] * 8),  borné à [-7, 7]
    k[i] = q[i] / 8

Reconstruire les coefficients LPC `a[1..4]` à partir des `k` quantifiés par la
même récursion que le décodeur. Calculer le gain de prédiction

    G = 10 log10( E / (E * prod_i (1 - k[i]^2)) )

et n'activer le TNS que si `G >= 1 dB` (seuil encodeur). Le filtre d'analyse
est alors appliqué en place :

    y[n] = x[n] + sum_{i=1..4} a[i] x[n-i]

avec `x[n-i] = 0` pour `n-i < debut`. Le décodeur applique le filtre
synthèse inverse :

    x[n] = y[n] - sum_{i=1..4} a[i] x[n-i]

avec la même initialisation. Pour une bande d'intensité, le canal 1 est
reconstruit avant la synthèse TNS.

**Syntaxe.** Pour chaque canal de sortie (mono, ou gauche/droite en stéréo) :

- `tns_mode` : 1 bit adaptatif ;
- si `tns_mode = 1` : les quatre codes `q[1..4]`, 4 bits chacun en complément
  à deux, en bypass. Un décodeur qui lit `q = -8` rejette le flux.

Le TNS n'est pas transmis dans les trames courtes. Table `P_tns_mode`,
initialisée à 1024.

## 14. Conformité

- Le décodeur de référence est l'implémentation Rust du projet.
- Un décodeur est conforme si, sur les vecteurs de test, l'erreur absolue par
  échantillon reste ≤ 1 LSB (16 bits) par rapport au décodeur de référence.
- L'encodeur n'est pas normatif : deux encodeurs peuvent produire des flux
  différents pour la même entrée.
- Vecteurs de test à produire : silence, sinus, bruit blanc, transitoires,
  stéréo décorrélée, cas mono, chaque débit, chaque fréquence.

## 15. Conteneur `.taa`

En-tête fixe (little-endian) :

| Champ          | Taille | Sens                          |
|----------------|--------|-------------------------------|
| magic          | 4      | `TAA1`                        |
| version        | 1      | 1                             |
| profile        | 1      | 0 = scalaire, 1 = PVQ-lite, 2 = scalaire + réservoir, 3 = léger, 4 = stéréo paramétrique, 5 = SBR |
| fs_index       | 1      | 0=44100, 1=48000              |
| channels       | 1      | 1 ou 2                        |
| bit_depth      | 1      | 16                            |
| br_index       | 1      | 0..5                          |
| reserved       | 1      | 0                             |
| total_samples  | 8      | échantillons par canal        |
| header_crc     | 2      | CRC-16/CCITT-FALSE de l'en-tête |

Puis des chunks optionnels, chacun `id` (4 octets) + `length` (u32 LE) +
données, skippables :

- `TAG0` : métadonnées texte (format type Vorbis comments, à figer).
- `TOC0` : table de seek (positions de trame, à figer).
- `END0` : marqueur de fin optionnel.

Le profil sélectionne le codage des coefficients pour toutes les trames :

- **0** (défaut) : codage scalaire adaptatif, format stable de la v1.
- **1** : PVQ-lite expérimental. Les vecteurs `q` déjà quantifiés sont
  recodés par composition combinatoire des magnitudes plus un signe par
  coefficient non nul ; la reconstruction est identique au scalaire. Un
  drapeau par fenêtre choisit le mode et permet un repli scalaire. Ce profil
  n'est pas recommandé pour l'archivage et n'est pas décodé par les versions
  antérieures.

- **2** : scalaire + réservoir de bits (expérimental). Le profil 1 (PVQ-lite)
  n'est pas combinable avec le réservoir.
- **3** : profil léger. Débits 128, 192, 256 et 384 kb/s uniquement, trames
  longues uniquement, M/S pleine bande, TNS optionnel, codage scalaire, sans
  PNS, intensité, PVQ, réservoir ni post-traitements décodeur (voir §15.2).
- **4** : stéréo paramétrique (PS). Débit 64 kb/s uniquement, stéréo
  uniquement, 44,1 ou 48 kHz. Trames longues en mode PS, repli stéréo
  scalaire pour les trames courtes et les trames longues inadaptées (voir
  §15.3).
- **5** : SBR (extension de bande spectrale) en QMF. Débits 64, 96 et
  128 kb/s, mono ou stéréo, 44,1 ou 48 kHz en sortie, cœur TAA à demi
  fréquence (22,05/24 kHz), 1024 échantillons cœur par trame soit 2048
  échantillons de sortie par trame (voir §15.4).

Le champ `profile` de l'en-tête de trame (§5) reste à 0 : il appartient à la
syntaxe de trame v1, tandis que le profil du conteneur choisit le modèle
entropique des coefficients et, pour le profil 2, l'extension réservoir. Un
profil inconnu doit être refusé.

### 15.1 Profil 2 — réservoir de bits (expérimental)

Chaque trame du profil 2 a un en-tête de 5 octets : les 4 octets habituels,
avec le bit `reservoir` à 1 et les 2 bits réservés portant les deux bits hauts
de `main_data_begin`, suivis d'un octet d'extension contenant les 8 bits bas.
`main_data_begin` est un entier de 10 bits (`0..=1023`) : nombre d'octets avant
le début de la charge utile physique de la trame où commence sa charge utile
logique. La capacité physique de charge utile devient `taille_trame - 5`.

Les charges utiles logiques sont placées bout à bout dans un flux de données
principales continu, avec éventuellement des octets perdus lorsque le
réservoir dépasse sa borne. Le décodeur ajoute la charge utile physique de
chaque trame à un tampon glissant limité aux 1023 derniers octets, puis décode
la trame à partir de l'offset `longueur_avant_extension - main_data_begin`.
Un `main_data_begin` supérieur aux octets disponibles est une erreur de flux.
Le seek dans un flux profil 2 nécessite un pré-roll d'au moins la fenêtre de
réservoir. L'encodeur de référence n'emprunte que pour les trames courtes ou
de transition et capitalise sur les trames longues ; cette politique n'est
pas normative.

Puis les trames. La dernière trame est complétée par des zéros et le décodeur
tronque à `total_samples`.

Remarque : le bit de padding fait varier la taille de trame de 0 ou 1 octet.
Le `TOC0` est donc recommandé pour un seek direct ; sinon le décodeur scanne.

### 15.2 Profil 3 — léger

Le profil 3 réduit la syntaxe pour un décodeur et un encodeur simples. Un flux
profil 3 doit respecter les contraintes suivantes ; un décodeur conforme doit
rejeter les flux qui les violent :

- débit dans `{128, 192, 256, 384}` kb/s (index 2..5) ;
- 44,1 ou 48 kHz, mono ou stéréo, 16 bits ;
- `block_type = 0` (long) pour toutes les trames ;
- `reservoir = 0`, sans extension de réservoir ;
- aucun outil PNS, intensité stéréo et PVQ n'est présent dans le bitstream ;
- aucun post-traitement décodeur (spreading, folding, anti-collapse,
  hole-fill) n'est appliqué.

L'en-tête de trame reste celui du §5 (avec `block_type = 0`, `reservoir = 0` et
les champs réservés à 0). La charge utile range-codée est, dans l'ordre :

1. Pour chaque canal `ch = 0..nch-1` : `global_gain[ch]` (8 bits bypass).
2. Si `nch = 2` : un bit adaptatif `ms_full` (contexte `stereo[0]`). S'il vaut
   1, toutes les bandes sont en M/S pleine bande (`M = (L+R)/sqrt(2)`,
   `S = (L-R)/sqrt(2)`) ; s'il vaut 0, les canaux sont codés en L/R. Il n'y a
   ni `ms_start_band`, ni en-tête intensité/PNS.
3. TNS : pour chaque canal de sortie (mono, ou gauche/droite en stéréo), le
   même codage `tns_mode` + quatre codes de réflexion que le §13. Le TNS reste
   interdit dans les trames courtes, qui n'existent pas dans ce profil.
4. Pour chaque canal `ch = 0..nch-1` :
   a. `scalefactors` DPCM (B.5) ;
   b. pour chaque bande : drapeau « bande active » (B.6, sans PNS ni
      intensité) puis coefficients scalaires (B.7).
5. Fin de trame et terminaison du range coder.

Le code scalaire, les classes de bandes, les tables de bandes longues, le TNS
et le range coder sont ceux des annexes A, B et C. Les tables PNS, intensité
et PVQ ne sont jamais lues dans ce profil.

### 15.3 Profil 4 — stéréo paramétrique (PS)

Un flux profil 4 doit respecter les contraintes suivantes ; un décodeur
conforme doit rejeter les flux qui les violent :

- débit exactement 64 kb/s (`br_index = 0`) ;
- 44,1 ou 48 kHz, stéréo, 16 bits ;
- aucun outil PNS, intensité, PVQ ou réservoir.

Chaque charge utile de trame commence par un octet `ps_mode` :

- `0` : trame stéréo scalaire ordinaire (longue ou courte, sans PNS, sans
  intensité, sans PVQ), encodée comme au §6 avec les tables et le range coder
  habituels. C'est le mode utilisé pour les trames courtes et pour les trames
  longues où PS n'est pas retenu par l'encodeur.
- `1` : trame longue PS. Le reste de la charge utile est un flux range-codé
  contenant, dans l'ordre :
  1. `global_gain[0]`, `global_gain[1]` : 8 bits bypass chacun ;
  2. `crossover_band` : 6 bits bypass, indice de la première bande
     paramétrique (`0..=B`) ;
  3. pour chaque groupe de bandes à partir de `crossover_band` (groupes de
     deux bandes consécutives, nombre `ceil((B - crossover_band) / 2)`) :
     un code ILD sur 5 bits bypass (`0..=31`, correspondant à
     `-16..=15` par pas de 2 dB) puis un code ICC sur 3 bits bypass
     (`0..=7`, table `[0, 0.25, 0.5, 0.7, 0.85, 0.94, 0.985, 1.0]`) ;
  4. TNS des canaux 0 et 1 (même codage que le §13) ;
  5. canal 0 : scalefactors DPCM, drapeaux « bande active » et coefficients
     scalaires, sans PNS ni intensité ; c'est le spectre médian (mid) codé
     sur toute la bande ;
  6. canal 1 : même syntaxe ; c'est le spectre latéral (side) codé seulement
     sous `crossover_band`, les bandes au-dessus étant inactives.

Le décodeur reconstruit les bandes sous `crossover_band` par
`L = (M + S) / sqrt(2)`, `R = (M - S) / sqrt(2)`. Pour les bandes
paramétriques, il déduit du couple ILD/ICC un gain `g = 10^(ILD/20)` et une
cohérence `rho`, puis reconstruit un side synthétique
`S = alpha * M + beta * D`, où `D` est un signal décorrélé déterministe de
`M` (orthogonal, même énergie) et
`alpha = (g² - 1) / (g² + 1 + 2 rho g)`,
`beta = 2 g sqrt(1 - rho²) / (g² + 1 + 2 rho g)`.

Le profil 4 n'utilise ni SBR, ni post-traitements décodeur (spreading,
folding, anti-collapse, hole-fill).

### 15.4 Profil 5 — SBR

Un flux profil 5 doit respecter les contraintes suivantes ; un décodeur
conforme doit rejeter les flux qui les violent :

- débit dans `{64, 96, 128}` kb/s ;
- 44,1 ou 48 kHz en sortie, mono ou stéréo, 16 bits ;
- aucun outil PNS, intensité, PVQ ou réservoir.

Le cœur est encodé à la moitié de la fréquence de sortie (`fs/2`) avec la
syntaxe scalaire habituelle (trames longues ou courtes, TNS optionnel). Une
trame contient 1024 échantillons cœur et produit 2048 échantillons de sortie.
La taille physique d'une trame est :

    taille = (débit × 256) / fréquence_de_sortie + padding

Chaque charge utile commence par le bloc SBR fixe de 20 octets par canal :

- 2 enveloppes temporelles × 8 groupes de fréquences × 7 bits d'énergie
  quantifiée (`0` = énergie nulle, `1..127` = `2^((q-1)/2 - 8)`) ;
- 8 groupes × 4 bits de fraction de bruit (`q/16`) ;
- 8 groupes × 2 bits de rotation de phase (`0..3`).

Les groupes couvrent les bandes QMF 32 à 56 (3 bandes QMF par groupe) :
32..44 sont copiées depuis 16..28, et 44..56 depuis 20..32. Les deux
enveloppes couvrent chacune 16 des 32 pas QMF de la trame.

Après ce bloc SBR vient la charge utile range-codée du cœur, sur la capacité
restante. Le décodeur décode le cœur à demi fréquence, l'analyse avec un QMF
complexe à 32 bandes, reconstruit les bandes hautes par copie, gain
d'enveloppe, bruit et rotation, puis synthétise 2048 échantillons par trame
avec un QMF complexe à 64 bandes. Le décalage de sortie du QMF et du MDCT du
cœur est compensé au décodage.

Le banc QMF (fenêtre prototype et transformées) s'inspire de l'implémentation
mp3PRO de `tems-mp3` (licence MIT) ; la syntaxe et les tables de paramètres
SBR sont propres à TAA.

## 16. Recommandations encodeur (non normatif)

- Modèle psy : analyse dans le domaine MDCT (mêmes unités que le bruit de
  quantification), partitions ~1/3 bark, étalement, tonalité, ATH, `minval`,
  `masking_lower`, correction M/S (LAME) ; inspiré de LAME. Block switching
  par détection d'attaque, trames courtes encodées avec 14 bandes. Pré-écho
  temporel fin et loudness à ajouter.
- Allocation : pour chaque bande, pas le plus grossier dont le bruit mesuré
  reste sous le seuil, offset global sur les scalefactors (gain fixé au
  centre), réparation locale bornée à 16 pas de raffinement, puis
  réallocation par bande en stéréo :
  des mouvements donneur/bénéficiaire déplacent un pas des bandes bien
  masquées vers les bandes encore au-dessus de leur seuil. Chaque mouvement
  est validé par un encodage réel et n'est gardé que s'il réduit la somme des
  excès de seuil. À 64 kb/s le budget ne permet pas toujours de tenir les
  seuils.
- Détection d'attaque : énergies par sous-bloc, seuils réglés par écoute.
- Tilt spectral : ajout de `b * tilt / B` aux pas cibles avant l'offset
  global. `tilt = 8` (quarts de pas) à 64/96/128 kb/s, 0 au-delà.
- Lissage : médiane glissante sur 7 bandes de la forme des scalefactors, puis
  arrondi à 2 quarts de pas à 64/96 kb/s ; médiane seule à 128 kb/s. Réduit
  fortement le coût DPCM des scalefactors.
- Intensité : bandes au-dessus de 3 kHz où le résidu `X1 - (is/4) X0` reste
  sous le seuil du canal 1 et où la corrélation dépasse 0,5. À 64/96 kb/s
  seulement.
- TNS : bandes 36..B-1, ordre 4, seuil de gain 1 dB ; activé par défaut,
  désactivable par configuration.
- PVQ-lite : disponible en profil 1, désactivé par défaut. Le mode est décidé
  par fenêtre en comparant un coût scalaire estimé au coût combinatoire
  (norme `K`, indice, signes) ; toute bande non représentable force le mode
  scalaire. Mesuré neutre à légèrement négatif face au scalaire seul.
- PNS : disponible mais désactivé par défaut (l'écoute le trouve moins bon
  que le tilt + lissage). Seuils : bandes au-dessus de 3 kHz, spectre plat
  (flatness ≥ 0,3), bruit de quantification au-dessus du seuil et codage
  parcimonieux (≤ 25 % de coefficients non nuls).
- Essais de mode stéréo : essai grossier L/R et M/S total, puis recherche
  locale de l'offset du mode retenu. Un mode M/S partiel n'est pas essayé par
  l'encodeur de référence (il reste syntaxiquement valide).
- Priorité d'implémentation : blocs courts, M/S, PNS, intensité, TNS, range
  coder et allocation sont codés. Reste le réservoir de bits (profil
  ultérieur).

## 17. Points ouverts (À FIGER)

1. Fenêtres validées par les tests TDAC de `src/mdct` (`ONLY_LONG`,
   transitions, trames courtes multiples) et écoutées sur des extraits de
   30 s ; restent les cas limites de transition sur plusieurs trames.
2. Tables de bandes générées et figées (annexe A) ; découpage validé à
   l'écoute, notamment les dernières bandes courtes.
3. Annexes B et C vérifiées par les tests de `src/entropy` (V1–V3), y compris
   les trames stéréo, les blocs courts, le PNS et l'intensité.
4. Constante de pas (190) et zone morte utilisées telles quelles ; reste à
   confirmer la calibration sur un corpus plus large et au débit 384 kb/s.
5. Figer le format des chunks `TAG0` et `TOC0`.
6. Politique de qualité des modes 64 et 96 kb/s : PNS et intensité sont
   implémentés, les seuils restent à valider à l'écoute.
7. Décider du support 24 bits (champ réservé pour l'instant).
8. Éventuel réservoir de bits dans un profil ultérieur.

## 18. État de l'implémentation de référence (v1)

Cette section n'est pas normative. Elle décrit ce que le crate `taa` implémente
aujourd'hui, pour situer le brouillon par rapport au code.

Couvert :

- en-tête de flux, trames CBR avec padding, en-tête de trame et CRC de flux ;
- range coder et modèle de l'annexe B, y compris les trames stéréo et les
  blocs courts ;
- MDCT/IMDCT et toutes les séquences de fenêtres du §7 ;
- quantification, scalefactors DPCM, drapeaux de bande active, signes ;
- modèle psy dans le domaine MDCT (partitions, étalement, tonalité, ATH,
  `minval`, `masking_lower`, correction M/S), allocation et réparation bornée ;
- détection d'attaque et bascule long/court ;
- M/S total ou L/R, avec `ms_start_band` (0 ou `B`) ;
- intensité stéréo (64/96 kb/s), tilt spectral et lissage des scalefactors
  (64/96/128 kb/s) ;
- réallocation par bande en stéréo (tous débits) ;
- TNS d'ordre 4 sur les trames longues, activé par défaut ;
- PNS disponible, désactivé par défaut ;
- post-traitements décodeur par défaut à 64/96 kb/s : spreading `3,8000,0.05`,
  folding `0.1,8000`, anti-collapse `0.3,4000`, sur trames longues et
  courtes ; options expérimentales `--hole-fill`, `--spread`, `--fold`,
  `--anti-collapse`, `--short-post` ;
- profil 1 PVQ-lite expérimental (`--pvq`), profil 0 scalaire par défaut ;
- profil 2 réservoir de bits expérimental (`--reservoir`, `main_data_begin`
  10 bits, réservoir 1023 octets) ;
- profil 3 léger (`--light`) : 128..384 kb/s, trames longues uniquement,
  M/S pleine bande, TNS optionnel, codage scalaire, sans PNS/intensité/PVQ/
  réservoir ni post-traitements décodeur ; allocation encodeur simplifiée
  (pas de réparation ni de réallocation par bande) ;
- `taa import` via `ffmpeg`/`ffprobe` pour MP3/AAC/FLAC/Opus/Vorbis.

Non couvert (réservé) : chunks `TAG0`/`TOC0`, 24 bits, réservoir de bits.

### 18.1 API du crate

Le crate traite des flux WAV ou du PCM brut entrelacé `i16`. Les deux chemins
partagent le même encodeur et produisent le même bitstream.

```rust
use taa::{decode_pcm, decode_wav, encode_pcm, encode_wav, EncodeConfig, PcmFormat};

// WAV en flux.
encode_wav(&wav_bytes[..], &mut taa, 128_000)?;
decode_wav(&taa[..], &mut wav)?;

// PCM brut entrelacé : L, R, L, R, ...
let format = PcmFormat::new(48_000, 2);
encode_pcm(&samples, format, EncodeConfig::new(192_000), &mut taa)?;
let info = decode_pcm(&taa[..], &mut raw_le_bytes)?;
```

`PcmFormat` porte la fréquence d'échantillonnage et le nombre de canaux du
PCM d'entrée. `PcmInfo` renvoie ces mêmes champs et `samples_per_channel`
après décodage. Le PCM de sortie est 16 bits signé little-endian entrelacé.

`EncodeConfig` regroupe les réglages de l'encodeur :

- `bitrate` : 64, 96, 128, 192, 256 ou 384 kb/s ;
- `block_switching` : détection d'attaque et blocs courts ;
- `stereo_ms` : essai M/S total en plus de L/R ;
- `pns` : PNS (désactivé par défaut) ;
- `intensity_stereo` : intensité stéréo (active par défaut) ;
- `spectral_tilt` : tilt en quarts de pas (8 par défaut à 64/96/128 kb/s) ;
- `shape_smoothing` : lissage de la forme des scalefactors
  (`Median7Round2` à 64/96, `Median7` à 128, `None` au-delà) ;
- `per_band` : réallocation par bande en stéréo (active par défaut) ;
- `tns` : TNS d'ordre 4 sur les trames longues (actif par défaut) ;
- `pvq` : PVQ-lite expérimental (profil 1) ;
- `reservoir` : réservoir de bits expérimental (profil 2) ;
- `lightweight` : profil 3 léger (désactivé par défaut), débits 128..384 kb/s
  uniquement, incompatible avec `pvq` et `reservoir` ; force les trames
  longues, désactive PNS/intensité/réallocation par bande et les
  post-traitements décodeur.

PNS et l'intensité ne sont appliqués qu'aux débits 64 et 96 kb/s. Les valeurs
par défaut sont 128 kb/s avec le tilt et le lissage actifs. Un `u32` est
accepté comme raccourci de `EncodeConfig::new(bitrate)`. Les combinaisons hors
format (fréquence, canaux, débit) sont rejetées avant l'écriture.

Pour suivre l'avancement, les variantes `*_with_progress` appellent une
fermeture après chaque trame. Le statut est cohérent avec les octets réellement
écrits et permet de calculer un pourcentage, une durée, un débit moyen et un
taux de compression :

```rust
use taa::{encode_pcm_with_progress, EncodeStatus, PcmFormat};

encode_pcm_with_progress(
    &samples,
    PcmFormat::new(44_100, 2),
    128_000,
    &mut taa,
    |s: &EncodeStatus| eprintln!("{:.1} %", s.percent()),
)?;
```

`EncodeStatus` et `DecodeStatus` exposent `total_samples`, `samples_encoded`
(ou `samples_decoded`), `frames_encoded` (ou `frames_decoded`), `total_frames`,
`header_bytes`, `bitstream_bytes`, `bytes_written` (ou `bytes_read`),
`progress`, `percent`, `duration_seconds`, `bitrate_kbps`,
`compression_ratio` et `is_complete`. Un premier rappel est émis avant la
première trame (progression 0) et un dernier après la dernière trame
(progression 1).

## 19. Feuille de route (non normatif)

Cette section n'engage pas la v1 et n'est pas normative. Elle liste les
évolutions envisagées, classées par rapport gain/complexité. La version
2026.1.0 ajoute des post-traitements décodeur (spreading, folding,
anti-collapse) mais reste un codec MDCT scalaire CBR ; le réservoir de bits
est le prochain chantier. La version 2026.1.1 ajoute le profil 3 léger
(§15.2).

| Étape | Gain attendu à 64 kb/s | Complexité | Impact format |
|---|---|---|---|
| 19.1 Remplissage de bruit fin | faible à moyen | faible | aucun ou v2 |
| 19.2 Réservoir de bits | moyen (transitoires) | moyenne | v2 |
| 19.3 PVQ limité sur sous-bandes | moyen à fort | élevée | v2 |
| 19.4 PVQ complet, SBR/PS, VBR, parole | fort | très élevée | nouveau profil |

L'ordre ci-dessus est l'ordre conseillé : d'abord les outils les moins
risqués, puis le réservoir, puis un prototype de quantification vectorielle,
et seulement ensuite une refonte de type CELT/AAC-HE si le projet vise la
compétition à très bas débit.

### 19.1 Remplissage de bruit fin (court terme, risque faible)

Objectif : réduire les artefacts « métalliques/robotiques » à 64 kb/s en
remplissant les trous spectraux des bandes actives très parcimonieuses avec
un bruit de faible niveau, façonné par l'énergie des bandes voisines et/ou le
seuil psy.

État : le PNS par bande est implémenté mais désactivé ; le remplissage
uniforme testé à 0,4 n'a pas convaincu. Prochaine étape : injection
uniquement dans les zéros, niveau relié au seuil ou à l'énergie locale, puis
écoute ciblée.

Format : aucun changement si le niveau est dérivé du pas et des coefficients
décodés ; sinon, un champ de niveau par bande (v2).

Gain attendu : faible à moyen à 64 kb/s, neutre au-delà.

### 19.2 Réservoir de bits (moyen terme, complexité moyenne)

Objectif : permettre à une trame complexe d'emprunter les octets non utilisés
des trames précédentes, tout en gardant une taille de trame fixe et un débit
moyen CBR. Gain attendu sur les transitoires et les attaques.

État : prototype expérimental profil 2 (`--reservoir`) implémenté, avec
`main_data_begin` 10 bits, tampon décodeur de 1023 octets et emprunt sur les
trames courtes/transition. Mesuré sur le corpus d'une minute avec les
post-traitements par défaut : +0,28 point à 64 kb/s, +0,29 à 96 et +0,19 à
128 kb/s. Désactivé par défaut ; validation à l'écoute et politique
d'allocation/seek à compléter.

Contenu :

- champ `main_data_begin` (6–9 bits) dans l'en-tête de trame, ou extension
  conditionnelle (v2) ;
- tampon de « main data » côté décodeur ;
- contrôle de débit séquentiel côté encodeur (accumulateur, borne de
  réservoir) ;
- pré-roll de seek et politique de reprise après erreur ;
- tests de famine, de dépassement et de corruption.

Format : v2. Les trames ne sont plus totalement indépendantes ; le seek
demande un pré-roll.

Gain attendu : moyen à 64/96 kb/s sur les passages complexes ; neutre sur les
passages stables.

Variante : VBR/ABR (taille de trame variable ou budget par super-trame) si
l'objectif devient la qualité à débit moyen plutôt que le CBR strict.

### 19.3 PVQ limité sur sous-bandes (prototype v2, complexité élevée)

État : un premier prototype **PVQ-lite** est implémenté en profil 1
expérimental. Il ne change pas la quantification : il recode seulement les
vecteurs `q` déjà quantifiés par un rang combinatoire et des signes, avec un
choix scalaire/PVQ par fenêtre. Résultat mesuré sur le corpus d'une minute :
−0,06 point de fidélité à 64 kb/s, −0,05 à 96 et 128 kb/s, car le code
scalaire adaptatif exploite mieux la distribution des coefficients et le
drapeau de mode suffit à annuler le gain. Le module `src/entropy/pvq.rs` est
conservé comme base pour la suite, mais l'option reste désactivée par défaut.
Les essais ultérieurs de PVQ gain/forme (profil 2 normalisé puis pas fixe non
normalisé) n'ont pas dépassé le scalaire : le coût des gains ou l'indexation
combinatoire annulent le gain de forme. Voir `docs/pvq-rd-study.md`.

Un **spreading décodeur** (rotation orthogonale de type `exp_rotation`) est
appliqué par défaut sur les trames longues à 64 et 96 kb/s, avec le réglage
`3,8000,0.05` ; il est désactivé au-delà et peut être coupé par
`--no-spread`. L'écoute A/B sur quatre extraits préfère ce traitement (moins
d'oiseaux, pas de défaut audible), malgré un coût objectif de 0,36 point à
64 kb/s et 0,46 à 96 kb/s. L'indice de fidélité ne capture pas ce gain car il
somme l'erreur par bande, alors que la rotation change sa répartition
intra-bande. Le spreading utile du PVQ, appliqué avant quantification puis
inversé, reste à faire.

Un **folding des bandes inactives** (option `--fold`) copie un segment
spectral plus grave dans les bandes sans coefficient, avec des inversions de
signe et un niveau cible borné par le pas de quantification. Il est activé par
défaut à 64 et 96 kb/s avec `0.1,8000`, en complément du spreading, et
désactivé au-delà ; `--no-fold` le coupe. Le coût objectif est d'environ
0,15 point à 64 kb/s et 0,16 à 96 kb/s, soit avec le spreading environ 0,51 et
0,62 point au total ; l'écoute A/B préfère ce rendu.

Un **anti-collapse des trames courtes** (option `--anti-collapse`) remplit
les fenêtres dont une bande est inactive avec un bruit de faible niveau,
lorsque la bande reste active dans la majorité des fenêtres. Il est activé par
défaut à 64 et 96 kb/s avec `0.3,4000`, et désactivé au-delà ; `--no-anti-collapse`
le coupe. Le coût objectif est d'environ 0,02 point ; l'écoute A/B préfère ce
rendu sur les attaques. Avec le spreading et le folding, le coût total est
d'environ 0,53 point à 64 kb/s et 0,64 à 96 kb/s.

Le spreading et le folding sont aussi appliqués aux trames courtes à 64 et
96 kb/s (`--no-short-post` le coupe) ; l'écoute A/B préfère ce réglage combiné.
Le coût objectif est d'environ 0,07 point à 64 kb/s et 0,05 à 96 kb/s, soit
avec tous les post-traitements environ 0,60 point à 64 kb/s et 0,69 à
96 kb/s.

Objectif de la version complète : remplacer la quantification scalaire par
une quantification vectorielle par bande/sous-bande, pour attaquer la cause
structurelle des artefacts à 64 kb/s.

Contenu :

- découpage des bandes larges (jusqu'à 236 bins) en sous-vecteurs de 8–16
  bins ;
- PVQ à budget de pulses `K` plafonné, gain quantifié, indices combinatoires ;
- recherche gloutonne du vecteur (pas exhaustive), puis affinage ;
- extension du range coder pour coder un indice uniforme multi-symbole ;
- nouvelle allocation rate-distorsion (K/gain par sous-bande), réutilisant
  les seuils psy par bande ;
- comparaison A/B avec le scalaire actuel à 64/96 kb/s.

Format : v2 (nouveaux symboles, nouveau mode de quantification). Le layout de
bandes peut rester, mais les grandes bandes doivent être découpées.

Complexité : prototype 2–4 semaines, version compétitive 2–3 mois avec
beaucoup de tuning. Risque : un PVQ mal réglé peut être moins bon que le
scalaire actuel.

### 19.4 PVQ complet, SBR/PS, VBR, mode parole (long terme)

- PVQ type CELT : allocation rate-distorsion complète, gains prédits,
  découpage adaptatif, noise filling intégré.
- SBR / PS : reconstruction des aigus et stéréo paramétrique pour les très
  bas débits.
- VBR/ABR : contrôle de débit par trame ou super-trame.
- Mode parole : LPC/pitch/LTP (type SILK) pour les contenus parlés à bas
  débit.
- Éventuellement 24 bits, multicanaux, métadonnées et seek complets.

Complexité : plusieurs mois, nouveau profil, refonte de l'encodeur et du
décodeur. À envisager seulement si TAA vise la compétition avec Opus/AAC-HE
à 64 kb/s et moins.

## Annexe A — Tables de bandes (v1, normatif)

Les quatre tables ci-dessous sont normatives. Elles contiennent les bords de
bandes (`B + 1` valeurs, de 0 au nombre de bins). Les largeurs sont les
différences entre bords consécutifs. Elles ont été générées par la règle du
§8 (répartition égale en bark, 49/14 bandes, largeur minimale 2 bins en long
et 1 bin en court) et sont figées pour la v1.

### A.1 44,1 kHz — blocs longs (49 bandes, 1024 bins)

```
[0, 3, 5, 8, 10, 12, 15, 17, 20, 23, 25, 28, 31, 34, 37, 40, 44, 47,
 51, 55, 60, 64, 69, 75, 80, 87, 94, 101, 110, 119, 130, 141, 154, 168,
 183, 200, 219, 238, 260, 283, 308, 336, 367, 403, 445, 496, 562, 652,
 788, 1024]
```

Largeurs : `[3, 2, 3, 2, 2, 3, 2, 3, 3, 2, 3, 3, 3, 3, 3, 4, 3, 4, 4, 5,
4, 5, 6, 5, 7, 7, 7, 9, 9, 11, 11, 13, 14, 15, 17, 19, 19, 22, 23, 25, 28,
31, 36, 42, 51, 66, 90, 136, 236]`.

### A.2 44,1 kHz — blocs courts (14 bandes, 128 bins)

```
[0, 2, 3, 4, 5, 7, 8, 11, 14, 19, 25, 34, 46, 66, 128]
```

Largeurs : `[2, 1, 1, 1, 2, 1, 3, 3, 5, 6, 9, 12, 20, 62]`.

### A.3 48 kHz — blocs longs (49 bandes, 1024 bins)

```
[0, 3, 5, 7, 9, 12, 14, 16, 19, 21, 24, 26, 29, 32, 34, 37, 41, 44,
 47, 51, 55, 60, 64, 69, 75, 81, 87, 94, 102, 111, 121, 131, 143, 156,
 171, 187, 204, 223, 243, 265, 288, 315, 344, 378, 419, 469, 533, 624,
 765, 1024]
```

Largeurs : `[3, 2, 2, 2, 3, 2, 2, 3, 2, 3, 2, 3, 3, 2, 3, 4, 3, 3, 4, 4,
5, 4, 5, 6, 6, 6, 7, 8, 9, 10, 10, 12, 13, 15, 16, 17, 19, 20, 22, 23, 27,
29, 34, 41, 50, 64, 91, 141, 259]`.

### A.4 48 kHz — blocs courts (14 bandes, 128 bins)

```
[0, 1, 2, 4, 5, 6, 8, 10, 13, 18, 24, 32, 43, 63, 128]
```

Largeurs : `[1, 1, 2, 1, 1, 2, 2, 3, 5, 6, 8, 11, 20, 65]`.

Remarque : les dernières bandes courtes sont larges en bins (jusqu'à 65) mais
étroites en bark (~2), ce qui est le comportement attendu à haute fréquence.
Un réglage ultérieur de la répartition est possible sans changer la syntaxe,
mais changerait les flux : à figer avant toute implémentation.

## Annexe B — Modèle de contexte (v1)

Cette annexe est la partie normative du codage entropique. Elle complète
§10 ; le range coder lui-même est décrit en §10.1 et sera figé avec des
vecteurs de test.

### B.1 Principes

- **Tous les contextes sont réinitialisés au début de chaque trame.** Les
  trames sont donc indépendantes du point de vue du décodage entropique ; un
  seek ne demande qu'une trame de pré-roll pour le recouvrement MDCT.
- Probabilités sur 11 bits. Mise à jour :
  - bit 0 : `p += (2048 - p) >> 5`
  - bit 1 : `p -= p >> 5`
- La plupart des tables sont initialisées à 1024. Les tables `P_zero`,
  `P_act`, `P_exp` et `P_sf[bc][0]` utilisent les priors de B.7/B.5, qui
  portent l'essentiel de la statistique à bas débit où une trame contient peu
  de symboles par contexte.
- Bit **bypass** : `p = 1024`, sans mise à jour.
- Tous les symboles sont codés MSB d'abord.

### B.2 Classes de bandes

Soit `B` le nombre de bandes (49 en long, 14 en court). Pour une bande `b` :

    band_class(b) = min( (b * 8) / B, 7 )

Huit classes, de 0 (graves) à 7 (aigus). Les tables ci-dessous sont indexées
par cette classe, ce qui les rend indépendantes du type de bloc.

### B.3 gain global

`global_gain[ch]` : 8 bits bypass par canal.

### B.4 Drapeaux stéréo et PNS

En stéréo, ordre : `ms_mode`, puis si présent `ms_start_band`, puis
`intensity_mode`, puis si présent `intensity_start_band`, puis `pns_mode`, puis
si présent `pns_start_band`.

En mono long, après `global_gain`, coder `pns_mode` puis, si présent,
`pns_start_band` (même table et même codage que la stéréo).

| Symbole                | Codage              | Contexte |
|------------------------|---------------------|----------|
| `ms_mode`              | 1 bit adaptatif     | S0       |
| `ms_start_band`        | 6 bits bypass       | —        |
| `intensity_mode`       | 1 bit adaptatif     | S1       |
| `intensity_start_band` | 6 bits bypass       | —        |
| `pns_mode`             | 1 bit adaptatif     | S2       |
| `pns_start_band`       | 6 bits bypass       | —        |

`intensity_mode` et `pns_mode` peuvent valoir 1. Trois probabilités
`S0..S2` (plus `P_pns_mode` pour le mode mono, initialisée à 1024).

### B.5 scalefactors (DPCM)

Pour chaque canal, pour `b = 0..B-1` :

    d = sf[b] - sf[b-1],  avec sf[-1] = 0
    u = 2*|d| - (1 si d > 0, sinon 0)      # zigzag
    e = bit_length(u)                       # 0 si u = 0

Coder `e` par un code unaire adaptatif : `e` bits de continuation (valeur 1)
suivis d'un bit d'arrêt (valeur 0). Les bits de continuation de position
`i = 0..e-1` et le bit d'arrêt de position `e` utilisent
`P_sf[band_class(b)][i]`. La plage de `d` garantit `e <= 8` ; un décodeur qui
lit `e > 8` doit rejeter le flux. Puis coder
les `e-1` bits de mantisse de `u` (bits sous le MSB), en bypass, MSB d'abord.
Pour `e = 0`, on n'émet que le bit d'arrêt.

Le décodeur vérifie `sf[b]` dans `[-64, 63]` ; une valeur hors plage est une
erreur de flux.

Table `P_sf[8][9]`, initialisée à 1024.

Inverse du zigzag : `d = (u+1)/2` si `u` est impair, `d = -(u/2)` si `u` est
pair.

### B.6 Drapeaux « bande active », PNS et intensité

Pour chaque canal et chaque fenêtre (1 en long, 8 en court), pour chaque
bande `b` :

1. Si `b >= pns_start_band` (PNS actif), coder `pns_flag` avec le contexte
   `(band_class(b), prev_pns)` ; si le drapeau vaut 1, coder l'énergie PNS
   (B.8) et passer à la bande suivante.
2. Si le canal est le canal 1 et `b >= intensity_start_band`, coder
   `intensity_flag` avec le contexte `(band_class(b), prev_intensity)` ; si le
   drapeau vaut 1, coder l'échelle d'intensité (B.8) et passer à la bande
   suivante.
3. Coder le drapeau « bande active » avec le contexte
   `(band_class(b), prev_active)`, où `prev_active` est le drapeau de la bande
   précédente de la même fenêtre (0 au début de la fenêtre, et après une bande
   PNS ou intensité). Si le drapeau vaut 0, tous les coefficients de la bande
   valent 0 et on passe à la bande suivante. Sinon, on décode les coefficients
   selon B.7.

Tables `P_act[8][2]`, `P_pns_flag[8][2]`, `P_intensity_flag[8][2]`,
initialisées à 1024.

### B.7 Coefficients

Pour chaque bande active, parcourir ses `w` coefficients d'affilée. On
maintient `prev_e` (classe de magnitude du dernier non-nul, 0 après un zéro)
et `zero_run` (nombre de zéros consécutifs, plafonné à 3). Les deux valent 0
au début de la bande.

Le contexte du drapeau « zéro » est :

    si prev_e == 0 :  zc = zero_run              # 0..3
    sinon :           zc = 4 + min(prev_e, 4) - 1 # 4..7

Pour chaque coefficient de magnitude `a = |q|` :

**Si `a == 0` :**
- coder le bit « zéro » = 1 avec `P_zero[band_class(b)][zc]` ;
- `prev_e = 0` ; `zero_run = min(zero_run + 1, 3)` ; passer au suivant.

**Si `a > 0` :**
- coder le bit « zéro » = 0 avec le même contexte ;
- `e = bit_length(a)` (1..25) ;
- coder `e-1` bits de continuation (1) puis un bit d'arrêt (0), soit `e` bits
  aux positions `i = 0..e-1` : si `i <= 15`, utiliser
  `P_exp[band_class(b)][min(prev_e,7)][i]`, sinon bypass. Pour `e = 1`, on
  n'émet que le bit d'arrêt ;
- coder les `e-1` bits de mantisse de `a` (bits sous le MSB), en bypass, MSB
  d'abord ;
- coder le signe avec `P_sign[band_class(b)]` (0 = positif, 1 = négatif) ;
- `prev_e = min(e, 7)` ; `zero_run = 0`.

Tables `P_zero[8][8]`, `P_exp[8][8][16]`, `P_sign[8]`.

Priors (valeurs initiales ; `P_act[bc][prev_active]`, `P_zero[bc][zc]`,
`P_exp[bc][pe][i]`, `P_sf[bc][0]`) :

    P_act   = [[410,205],[410,205],[512,307],[717,512],
               [1024,819],[1331,1126],[1536,1331],[1741,1536]]
    P_zero  = [1024,512,307,205,1229,1331,1434,1536]   (même pour les 8 classes)
    P_exp[0..3] = [1290,881,758,717]                    (i >= 4 : 717)
    P_sf[*][0] = 1495, P_sf[*][i>0] = 1024

Le bit « zéro » et le premier bit d'arrêt de l'exposant sont redondants
(`a = 0` contre `e = 0`). On garde le bit zéro séparé pour lui donner un
contexte distinct.

### B.8 PNS et intensité

**Énergie PNS.** Pour chaque canal, les bandes PNS sont parcourues dans
l'ordre croissant. `prev_pe = 0` avant la première bande PNS. Pour une énergie
`pe[b]` :

    d = pe[b] - prev_pe
    u = 2*|d| - (1 si d > 0, sinon 0)
    e = bit_length(u)                    # 0 si u = 0

Coder `e` en unaire adaptatif avec `P_pns_sf[band_class(b)][i]` (i = 0..e-1
pour les continuations, i = e pour le bit d'arrêt), puis les `e-1` bits de
mantisse en bypass. La plage de `pe` garantit `e <= 7`. Le décodeur vérifie
`pe` ∈ `[0, 63]`, sinon erreur de flux. `prev_pe = pe[b]`.

**Échelle d'intensité.** Pour le canal 1 uniquement, les bandes d'intensité
sont parcourues dans l'ordre croissant. `prev_is = 0` avant la première.
Même codage DPCM avec `P_intensity_sf[band_class(b)][i]`, `e <= 5`. Le décodeur
vérifie `is` ∈ `[-8, 7]`, sinon erreur de flux. `prev_is = is[b]`.

**Générateur PNS.** Pour une bande de largeur `w`, d'énergie `E` et de graine

    seed = (frame_index * 0x9E3779B9
            + channel * 0x85EBCA6B
            + band * 0xC2B2AE35) | 1

où `frame_index` est l'indice 0-based de la trame dans le flux (trame
d'amorçage incluse), on génère `w` valeurs par xorshift32 :

    state = seed
    répéter w fois :
        state ^= state << 13
        state ^= state >> 17
        state ^= state << 5
        u = (state >> 8) / 2^24
        X[k] = (2u - 1) * sqrt(3E / w)

Les coefficients sont ainsi de variance `E / w` et d'énergie totale `E`.
PNS n'est pas utilisé dans les trames courtes.

Tables `P_pns_sf[8][8]` et `P_intensity_sf[8][6]`, initialisées à 1024.

**TNS.** Pour chaque canal de sortie (mono ou gauche/droite), coder
`tns_mode` (1 bit adaptatif, `P_tns_mode`, initialisée à 1024). Si le drapeau
vaut 1, coder les quatre codes de réflexion `q[1..4]`, 4 bits chacun en
bypass, en complément à deux. Le décodeur rejette `q = -8`. Le TNS est absent
des trames courtes.

### B.9 Empreinte mémoire

Environ `8*8` (zéro) + `8*8*16` (exposant) + `8` (signe) + `8*2` (actif)
+ `8*9` (sf) + `8*2` (drapeau PNS) + `8*8` (énergie PNS) + `8*2` (drapeau
intensité) + `8*6` (échelle d'intensité) + `3` (stéréo) + `1` (mode PNS)
+ `1` (mode TNS) ≈ 1,2 k probabilités par canal, soit moins de 5 Ko pour deux
canaux. Négligeable.

### B.10 Cas de test de bout en bout

Les vecteurs C.5 verrouillent le range coder et le modèle. Les cas suivants
servent aux tests de bout en bout (annexe D) :

1. une trame mono long, silence ;
2. une trame mono long, sinus pur à une fréquence connue ;
3. une trame stéréo long, bruit décorrélé ;
4. une trame `EIGHT_SHORT` précédée d'une `LONG_START` et suivie d'une
   `LONG_STOP`.

Pour chacune : la séquence de symboles décodés, les octets encodés attendus,
et le PCM de référence avec tolérance.

## Annexe C — Range coder normatif et vecteurs de test

Cette annexe est normative. Toute implémentation conforme doit produire
exactement les octets des vecteurs C.5 pour les opérations décrites. Ces
vecteurs sont reproduits par les tests de `src/entropy` (`cargo test`).

### C.1 État et constantes

- `range` : entier 32 bits non signé, initialisé à `0xFFFFFFFF`.
- `low` : entier 64 bits non signé, initialisé à 0 (encodeur).
- `cache` : octet, initialisé à 0 (encodeur).
- `cache_size` : entier, initialisé à 1 (encodeur).
- `code` : entier 32 bits non signé, initialisé à 0 (décodeur).
- Probabilités : entiers sur 11 bits dans `[1, 2047]`, initialisés à 1024.
  La valeur 2048 est interdite (elle rendrait `range` nul sur un bit 1).
- `TOP = 2^24`, `PROB_BITS = 11`, `PROB_TOTAL = 2048`, `MOVE_BITS = 5`.

Les décalages `>>` sont logiques (les valeurs sont non négatives). Les
additions sur `code` et `range` sont modulo `2^32`. `low` n'est pas réduit
modulo `2^32` avant `shift_low`.

### C.2 Encodeur

    shift_low():
        if low < 0xFF000000 or low > 0xFFFFFFFF:
            carry = low >> 32              # 0 ou 1
            temp = cache
            repeat:
                emit((temp + carry) & 0xFF)
                temp = 0xFF
                cache_size -= 1
            until cache_size == 0
            cache = (low >> 24) & 0xFF
        cache_size += 1
        low = (low & 0xFFFFFF) << 8

    encode_bit(p, bit):                    # p : index de probabilité, mis à jour
        bound = (range >> 11) * prob[p]
        if bit == 0:
            range = bound
            prob[p] += (2048 - prob[p]) >> 5
        else:
            low += bound
            range -= bound
            prob[p] -= prob[p] >> 5
        while range < (1 << 24):
            range <<= 8
            shift_low()

    encode_bypass(bit):
        bound = (range >> 11) * 1024
        if bit == 0:
            range = bound
        else:
            low += bound
            range -= bound
        while range < (1 << 24):
            range <<= 8
            shift_low()

    flush():
        repeat 5 times: shift_low()
        return emitted bytes

Le premier octet émis provient du cache initial (et d'une éventuelle retenue).
Le décodeur le décale hors de `code` lors de l'initialisation : sa valeur n'a
pas d'effet sur le décodage.

### C.3 Décodeur

    init(input):
        range = 0xFFFFFFFF
        code = 0
        repeat 5 times:
            code = ((code << 8) | next_byte()) & 0xFFFFFFFF

`next_byte()` renvoie l'octet suivant de la charge utile, ou `0` si la charge
utile est épuisée (padding). Le premier octet lu est décalé hors de `code`
après les 5 lectures : sa valeur n'a pas d'effet.

    decode_bit(p):
        bound = (range >> 11) * prob[p]
        if code < bound:
            range = bound
            prob[p] += (2048 - prob[p]) >> 5
            bit = 0
        else:
            code -= bound
            range -= bound
            prob[p] -= prob[p] >> 5
            bit = 1
        while range < (1 << 24):
            range <<= 8
            code = ((code << 8) | next_byte()) & 0xFFFFFFFF
        return bit

    decode_bypass():
        bound = (range >> 11) * 1024
        if code < bound:
            range = bound
            bit = 0
        else:
            code -= bound
            range -= bound
            bit = 1
        while range < (1 << 24):
            range <<= 8
            code = ((code << 8) | next_byte()) & 0xFFFFFFFF
        return bit

### C.4 Octets, padding et lectures en avant

- La charge utile d'une trame commence à l'octet qui suit l'en-tête (et le
  CRC s'il est présent).
- L'encodeur écrit la sortie du range coder, puis complète la charge utile
  jusqu'à la taille de trame avec des zéros.
- Le décodeur connaît le nombre exact de symboles à décoder (déterminé par
  `nch`, `block_type` et les tables de bandes). Il peut lire jusqu'à 4 octets
  au-delà du dernier octet encodé ; ces octets sont le padding zéro.
- Les octets de padding restants sont ignorés.
- Si la sortie du range coder dépasse la charge utile disponible, le flux est
  invalide ; c'est à l'encodeur de réduire le débit (boucle de débit).

### C.5 Vecteurs de test

Les vecteurs donnent les bits d'entrée (MSB d'abord), les octets de sortie
(hexadécimal) et le résultat du décodage.

#### V1 — bits bypass

- Opération : 16 bits avec `encode_bypass` (p = 1024, sans mise à jour).
- Bits : `1 0 1 0 0 1 0 1  0 0 1 1 1 1 0 0` (= `A5 3C`).
- Octets : `00 A5 3B FC 00 00`.
- Décodage : les 16 bits d'entrée sont retrouvés à l'identique.

#### V2 — bits adaptatifs

- Opération : 64 bits avec `encode_bit` sur une seule probabilité initialisée
  à 1024.
- Bits (8 octets, MSB d'abord) : `B2 E5 4B 99 74 AC 36 CA`.
- Octets : `00 B0 A6 96 0B 7B D1 F7 C2 42 91 A0 00` (13 octets).
- Probabilité finale : 1021.
- Décodage : les 64 bits d'entrée sont retrouvés à l'identique.

#### V3 — trace de modèle

- Scénario : mono, 44,1 kHz, bloc long, table A.1 (49 bandes).
- `global_gain = 200`, aucun drapeau stéréo.
- `scalefactor[b] = min(b, 5)` pour `b = 0..48`.
- Drapeaux de bande : bande 0 active, bandes 1..48 inactives.
- Coefficients de la bande 0 (largeur 3) : `q = [5, 0, -2]`.
- 125 symboles au total, selon l'annexe B (le bit `pns_mode` mono vaut 0).
- Octets : `00 C8 27 96 24 63 8E 2D 0D 5E 92 40 00 00 00 00 00 00 00`
  (19 octets).
- Décodage : `global_gain = 200`, `pns_mode = 0`,
  `scalefactor = [0, 1, 2, 3, 4, 5, 5, ...]`, `q[0..2] = [5, 0, -2]`, toutes
  les autres bandes à zéro.

Ces trois vecteurs verrouillent le range coder et le modèle de l'annexe B. Un
implémenteur qui les reproduit au bit près a une base conforme.

## Annexe D — Vecteurs de test de bout en bout (à produire)

À produire : flux `.taa` de référence et PCM attendu, avec tolérances, pour
les cas listés en B.10 et pour chaque débit et chaque fréquence
d'échantillonnage.
