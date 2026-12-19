# Averse

Manic shooter vertical en Rust/Bevy, dans un monde de papier plié. Un
avion de papier, des vagues d'ennemis,
deux boss par niveau, et des projectiles par centaines : seul le point blanc
au centre de l'avion est touchable.

## Lancer

```sh
cargo run --release
```

Aucun paquet système n'est nécessaire : ni son, ni manette, ni Wayland natif
(le jeu passe par X11, y compris via XWayland).

## Commandes

| Action      | Touches                                           |
|-------------|---------------------------------------------------|
| Bouger      | flèches                                           |
| Tirer       | Z (QWERTY), W (AZERTY) ou Espace                  |
| Mode lent   | Maj : tir concentré, point touchable, visée auto  |
| Bombe       | X : efface ou renvoie les tirs, protège           |
| Pause       | P                                                 |
| Musique     | M (coupe ou remet la musique)                     |
| Plein écran | F11 ou Alt+Entrée                                 |
| Quitter     | Échap                                             |

Sur l'écran titre, **← →** choisit la difficulté :

| Difficulté | Vies | Projectiles          | `$rank` BulletML        |
|------------|------|----------------------|-------------------------|
| Facile     | 5    | 20 % plus lents      | 0,1 de moins (min. 0)   |
| Normal     | 3    | vitesse normale      | celui du niveau         |
| Difficile  | 3    | 15 % plus rapides    | 0,25 de plus (max. 1)   |

**↑ ↓** choisit les niveaux : **aléatoires** (par défaut, chaque partie a
les siens) ou **fixes** (le même numéro donne toujours le même niveau).

**Visée automatique**, comme le mode « lock » de Parsec47 : en mode lent,
l'avion verrouille jusqu'à quatre cibles devant lui (un viseur se resserre
sur chacune) et, en tirant, leur envoie des lasers à tête chercheuse, en
plus de son tir concentré.

**Deux avions**, au choix sur l'écran titre :

- le **classique** a trois bombes, rendues à chaque vie perdue, qui
  effacent l'écran et frappent tout ce qui s'y trouve ;
- le **miroir**, une aile argentée, n'a qu'une bombe, qui se charge en
  frôlant les projectiles (un arc autour de l'avion montre la charge, il
  bat quand elle est pleine ; 15 frôlements la remplissent). Son onde part
  de l'avion et couvre l'écran en une demi-seconde : tant qu'elle dure,
  l'avion est invulnérable, et chaque projectile qu'elle atteint est
  renvoyé à qui l'a tiré, le boss ou l'ennemi le plus proche, en perle
  argentée à tête chercheuse. Les lasers, eux, se brisent. Une vie perdue
  laisse au moins une demi-charge.

Frôler un projectile sans le toucher rapporte des points.

**Continues.** La dernière vie perdue, « CONTINUER ? » compte de 9 à 0 :
le tir repart à l'endroit même avec toutes ses vies, X passe au chiffre
suivant. Comme dans Touhou, le score repart de zéro et son dernier chiffre
compte les continues utilisés ; le record garde le score d'avant.

**Plein écran.** L'écran de jeu s'agrandit autant que la fenêtre le
permet, en gardant ses proportions, avec des bords noirs autour ; la scène
est dessinée à la résolution de l'écran, les traits restent fins et nets.
Les textes sont dans la police DejaVu Sans Mono (`assets/fonts`, licence
Bitstream Vera), qui a les lettres accentuées.

## Comment les niveaux sont faits

**Le déroulement, à la Parsec47.** Un niveau compte dix sections d'environ
dix secondes : une introduction, des vagues, un **boss intermédiaire à la
section 4**, encore des vagues (dont une ruée d'ennemis moyens), puis le
**grand boss à la section 9**. Chaque vague est un flot d'ennemis identiques
(petits, moyens ou gros) qui partagent une trajectoire et un tir ; il y a de
plus en plus d'ennemis lourds au fil du niveau.

**De tous les côtés.** Les volants n'entrent pas tous par le haut : à
partir de la troisième section, des groupes arrivent par la gauche ou par
la droite (un sur dix au niveau 1, un sur trois à partir du niveau 6), et,
dès le niveau 2, des petits surgissent d'en bas, près des bords. Un chevron
rouge clignote sur le bord, un peu moins d'une seconde, avant qu'ils
n'entrent. Leurs trajectoires et leurs tirs sont les mêmes motifs, tournés
vers l'intérieur de l'écran : venus de la gauche, ils tirent vers la
droite ; venus d'en bas, vers le haut. Les gros entrent toujours par le
haut, et les moyens ne viennent des côtés qu'à partir du niveau 3.

**En bas, dix décors.** Chaque niveau tire son décor de sa graine :
**rivière** (sapins sur les rives), **forêt** traversée d'un chemin,
**village** aux maisons de papier le long d'une route, **canyon** aux
plateaux en terrasses, **banquise** où dérivent des plaques de glace,
**plage** de sable (palmiers, parasols, vagues d'écume) au bord de la mer,
**château** aux remparts crénelés et aux tours pointues, **Japon** (une
allée de gravier ratissé entre les mousses, des toriis qui l'enjambent,
des cerisiers, des lanternes, un mont enneigé), **jungle** mexicaine
(une rivière verte, une forêt serrée, des pyramides à degrés) et **Égypte**
(le Nil entre deux bandes vertes, le sable, les pyramides, les obélisques).
Sur l'eau (rivière, banquise, plage, jungle, Égypte), des **bateaux de papier** suivent le courant
(petits bateaux à un canon, barges à canon de proue et de poupe) et des
**tanks** longent les rives ; sur la route, ce sont des convois de tanks.
Des **tourelles** sont plantées sur les rives. Tous tirent vers l'avion et
leurs canons pivotent pour le suivre. Une fois dans le bas de l'écran,
dépassés, ils se taisent : pas de tir dans le dos. On les survole sans
risque : seuls les ennemis volants percutent l'avion.

**Tout en papier.** L'avion du joueur est un avion de papier ; les petits
ennemis sont des grues qui battent des ailes, les moyens des moulinets qui
tournent, les gros des étoiles à huit branches ; des **hélicoptères**
viennent se poster et tournent leur nez vers l'avion pour le viser ; le
corps des boss est en papier plié. Seuls les projectiles, les explosions et les tourelles des
boss brillent.

**Le mode sniper.** Sur l'écran titre, « Tirs ennemis : SNIPER » remplace
les couronnes et les spirales des ennemis par un fusil à rayon : une cible
rouge se dessine là où il vise et se resserre trois quarts de seconde, puis
clignote, et le coup part, si vite qu'une fois lâché on ne l'esquive plus.
Il faut quitter la cible avant. Les petits tirent un coup, les moyens deux à
la suite (le second sur le refuge), les gros trois en éventail. Les boss
gardent leurs attaques et y ajoutent des salves de rayons, sauf pendant les
spell cards.

**Les tirs de vengeance.** Une option de l'écran titre (« Tirs de
vengeance : OUI ») : un ennemi abattu tire un dernier coup, droit sur
l'avion (un kunai blanc et rapide, un rayon en mode sniper, trois en éventail
pour un gros), ce qui oblige à bouger sans cesse. Pas de vengeance pour un
ennemi abattu trop près de l'avion, ni pour ceux que la bombe emporte.

**Le temps qui se distend.** Quand l'avion est dans le pétrin (une dizaine
de projectiles tout près de lui, ou plus de 500 à l'écran), tout le jeu
plonge un moment au ralenti, l'avion compris : le cadre bleuit, un anneau se
referme sur l'avion, un souffle s'étouffe. Un peu plus de 2 secondes, puis
le temps revient en douceur, et il faut 4 secondes avant le prochain. La
musique garde son tempo, et les spell cards, écrites pour être apprises, se
jouent toujours à pleine vitesse.

**Les boss, à la rRootage.** Le plus souvent une **machine** assemblée au
hasard (un noyau polygonal qui tourne, une quille, des ailes et un bras
jusqu'à chaque tourelle, symétriques ; aucune n'est pareille) ; de temps en
temps un **grand navire** qui remonte la rivière (on le survole) ; et
parfois, pour le grand boss, un **train** : le décor s'arrête sur un pont,
chaque phase est un wagon, la locomotive vient en dernier, et les wagons
vaincus restent attelés, en épaves. Certains décors ont leur monstre en
grand boss : sur la **plage**, un **crabe géant** qui marche de côté le
long de l'eau, une tourelle au bout de chaque pince ; au **château**, un
**dragon** qui vole en traînant son long corps, ou une **araignée géante**
aux huit pattes articulées ; au-dessus du **canyon**, parfois un **aigle**
qui plane en huit, les tourelles au bout des ailes ; dans la **forêt**,
parfois un **serpent** dressé, capuchon ouvert, dont le corps suit le
chemin de la tête. Pendant ses phases d'attaque, le serpent se ramasse
(il tremble, ses yeux rougissent, un trait rouge montre où il vise), puis
**fonce sur l'avion** et revient à sa place : il faut quitter le point
visé avant la ruée. Au **Japon**, une **grue en papier** qui plane en
larges courbes, ou un grand **éventail** plié qui se balance ; dans la
**jungle**, une **chauve-souris** géante au vol heurté ; en **Égypte**, un
**sphinx** couché sur son socle, dont les yeux lancent des rayons. Un corps qui grandit avec le niveau,
des groupes de tourelles échelonnés de haut en bas et symétriques : la
tourelle de gauche tire en miroir de celle de droite. Le grand boss a trois
phases, chacune avec ses propres attaques ; une phase non vaincue à temps
s'achève sans prime.

**Les assistants.** À partir de sa deuxième phase d'attaque (dès le
niveau 2, et dès la première à partir du niveau 6), le grand boss lâche
deux assistants : des hexagones blindés, indestructibles, que les tirs de
l'avion traversent. Ils gagnent un poste sur les deux bords de l'écran,
dans les coins du bas ou à mi-hauteur, et tirent de là vers l'intérieur :
les tirs du boss ne viennent plus seulement du haut. Ils se taisent quand
l'avion est tout près d'eux, et rentrent à chaque spell card. Le boss
intermédiaire en a aussi pour sa dernière phase, à partir du niveau 4.

**Une graine par niveau.** Tout le plan d'un niveau (vagues et boss) est
tiré d'une graine. En mode fixe, elle ne dépend que du numéro : le niveau 3
est toujours le même et s'apprend, comme dans rRootage. En mode aléatoire
(par défaut), une graine tirée au début de la partie s'y mêle. Dans les deux
cas, seuls de petits écarts dans les tirs (`$rand`) varient d'une fois à
l'autre.

**Le son, synthétisé.** Aucun fichier audio : un petit synthétiseur
(`src/audio/`) fabrique musique et bruitages à la volée. Chaque niveau a son
morceau, tiré de la même graine que le niveau (tempo, tonalité, grille
d'accords, arpège, basse, mélodie) ; le boss a le sien, plus rapide, dans une
gamme plus tendue. Les échantillons partent vers `pw-cat` (PipeWire) ou
`aplay` (ALSA) par un tube : rien à installer pour compiler. Sans l'un ni
l'autre, le jeu est muet.

**Les explosions.** Étincelles, onde de choc lumineuse et tremblement de
l'écran, proportionnés à ce qui explose ; un boss vaincu se disloque en une
chaîne d'explosions.

**La lumière.** La caméra a un halo (bloom) qui ne prend que les couleurs
poussées au-delà de 1 : le liseré et le cœur du boss, ses tourelles, le
centre des projectiles. Le décor reste net.

**La difficulté** (`$rank` de BulletML) part de 0 au niveau 1 et monte de
0,1 par niveau jusqu'au niveau 11 ; au-delà, les projectiles continuent d'accélérer. Les niveaux
s'enchaînent sans fin.

## BulletML

Tous les tirs et toutes les trajectoires d'ennemis sont décrits en
[BulletML](https://www.asahi-net.or.jp/~cs8k-cyu/bulletml/), le langage XML
de motifs de tir créé par Kenta Cho (ABA Games), l'auteur de rRootage et de
Parsec47. Ce dépôt en contient un interpréteur écrit de zéro (`src/bulletml/`)
et sa propre bibliothèque de motifs (`patterns/`) ; aucun code ni motif de
ces jeux n'est repris.

La bibliothèque compte 94 motifs : 8 trajectoires (dont un looping, une
traversée en biais, une ondulation et une orbite), 30 attaques de boss
(éventail, rosace, pluie, éclat, fouet, croix, rideau, tourbillon, pli qui
se fige puis se replie sur le joueur, graines qui se fendent, aiguilles,
serpents, ailes rabattues par la pesanteur, treillis, éventail de lasers,
balayage de lasers, hélice, chevrotine, moulinet, couronnes à brèche,
boules qui s'arrêtent puis repartent sur le joueur, spirale qui se fend,
grain rabattu par le vent, anneaux contrariés, salve puis rideau, houle de
bulles et de plombs, étoiles qui déroulent des lignes, kunaïs en crochet,
filets qui serpentent, fleurs qui s'ouvrent en gerbes), les
attaques signatures des monstres (marée de bulles du crabe, toile de
l'araignée, souffle du dragon, chevrons de plumes de l'aigle, crachats de
venin du serpent, battements d'ailes de la grue, coup d'éventail,
écholocation de la chauve-souris, regard du sphinx), les 33 spell cards, les
rayons du mode sniper, et les tirs des ennemis, tourelles
et bateaux ; les petits ennemis tirent aussi de grosses boules lentes.

**Les hybrides, à la Bulletsmorph.** Kenta Cho a aussi écrit
[Bulletsmorph](https://www.asahi-net.or.jp/~cs8k-cyu/bulletml/bulletsmorph/index_e.html),
qui crée des motifs en croisant des motifs existants, comme en
programmation génétique. Averse reprend l'idée (pas le code,
`src/bulletml/morph.rs`) : environ une attaque de tourelle de boss sur
trois est un hybride né de deux attaques de la bibliothèque, l'une
recevant un sous-arbre de l'autre (le plus souvent ses projectiles, sinon
une de ses actions ou un de ses tirs). Bulletsmorph ne trie pas ses
enfants, et des motifs impossibles finissent par y apparaître ; ici,
chaque hybride est d'abord joué à blanc six secondes
(`src/sim/hybrid.rs`) et n'est gardé que s'il tire encore à la fin, sans
dépasser la densité de ses parents. Les lasers ne se croisent pas.

Les **trajectoires** des volants se croisent aussi, autrement : elles
n'ont pas de sous-arbres, seulement une suite de pas (accélérer, virer,
attendre). Un groupe sur trois a une trajectoire née du début de l'une et
de la fin de l'autre, coupées au hasard (croisement en un point). Chacune
est essayée à blanc : elle doit traverser l'écran au moins une seconde et
demie, en repartir dans les 25 secondes, ne pas s'attarder dans le bas de
l'écran où vole l'avion, ni filer trop vite pour qu'on la voie venir.

**Formes de projectiles.** Une extension, que les autres interpréteurs
ignorent : l'attribut `shape` d'un `<bullet>` choisit son allure et ce qui
touche : `orb` (la boule, par défaut), `big` (grosse boule), `rice` (grain
allongé dans le sens de sa course), `arrow` (flèche), `bubble` (grosse
bulle), `pellet` (plomb, tout petit), `star` (étoile qui tourne sur
elle-même), `kunai` (longue lame) et `laser`. Un laser, comme dans Touhou, ne bouge pas : un trait fin
l'annonce pendant un peu moins d'une seconde, puis le rayon s'allume sur
toute sa longueur, dans sa direction, que des `<changeDirection>` peuvent
faire tourner. Il ne blesse qu'allumé, sur une largeur plus étroite que
celle qu'on voit. Une phase de boss n'a jamais plus d'une attaque à lasers.

Pour ajouter un motif : écrire le fichier XML dans `patterns/`, l'ajouter à
l'énumération `Pattern` (`src/sim/patterns.rs`), et éventuellement à la liste
des attaques de boss (`Pattern::BOSS`). Le test `every_pattern_parses`
vérifie qu'il se lit, `fire_patterns_fire_and_move_patterns_move` qu'il tire.

## Architecture

- `src/bulletml/` : l'interpréteur (lecture XML, expressions, exécution image
  par image), testé seul.
- `src/sim/` : la simulation, en Rust pur et déterministe : joueur, ennemis,
  plan de niveau, boss générés, collisions, score (`cargo test`).
- `src/sim/terrain.rs` : les dix décors et leurs rives, un bruit lisse tiré
  de la graine du niveau ; le chenal est de l'eau ou une route.
- `src/main.rs` et `src/render.rs` : la couche Bevy (fenêtre, clavier,
  panneau d'informations, dessin aux gizmos).
- `src/paper.rs` : tout ce qui est en papier plié (décors, bateaux, tanks,
  hélicoptères, tourelles, monstres),
  un maillage de facettes pleines reconstruit à chaque image, éclairé par
  une lumière fixe, sous les traits lumineux des gizmos.
