---
title: Dessiner des formes
description: Créer des rectangles, ellipses, lignes, cadres, sections, polygones et étoiles dans Pairdraw.
play: shapes
---

# Dessiner des formes

Le dock d’outils en bas du canevas contient les outils de création de formes, de cadres et de sections. Sélectionnez un outil, puis cliquez et faites glisser sur le canevas pour dessiner.

<PlayCanvas />

## Outils de la barre d’outils

| Outil | Raccourci | Description |
|-------|-----------|-------------|
| Rectangle | <kbd>R</kbd> | Dessine un rectangle |
| Ellipse | <kbd>O</kbd> | Dessine une ellipse |
| Ligne | <kbd>L</kbd> | Dessine une ligne |
| Cadre | <kbd>F</kbd> ou <kbd>A</kbd> | Dessine un cadre (conteneur d’autres nœuds) |
| Section | <kbd>Shift</kbd> + <kbd>S</kbd> | Dessine une section (qui intègre les frères qu’elle recouvre entièrement) |

## Placer des images

Choisissez **Fichier → Placer une image…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd>, ou <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>K</kbd> sous Windows et Linux) ou cliquez sur le bouton image du dock, puis sélectionnez des fichiers PNG, JPEG, WebP, GIF, AVIF ou SVG. Ils sont placés côte à côte, en une seule étape annulable. Vous pouvez aussi déposer des fichiers image sur le canevas.

L’outil **Note autocollante** est avec Texte dans le dock. Il n’a pas de touche dans un fichier de design.

## Menu des formes {#shapes-flyout}

Le menu de l’outil Rectangle, dans le dock, propose d’autres formes :

- **Polygone** — crée par défaut un polygone à 3 côtés (triangle)
- **Étoile** — crée une étoile à 5 branches avec un rayon intérieur de 0,38

Polygone et Étoile n’ont pas de raccourci clavier : choisissez-les dans ce menu.

## Personnaliser la barre d’outils

Faites un clic droit sur le dock et choisissez **Personnaliser la barre d’outils…**, ou ouvrez **Paramètres → Canevas → Barre d’outils**, pour la modifier :

- Désactivez l’interrupteur d’un outil pour le masquer. Les outils masqués gardent leurs raccourcis clavier. **Déplacer** est toujours affiché.
- Faites glisser un outil pour le réordonner. Déposé dans une case, il rejoint ce menu ; déposé entre deux cases, il devient un bouton à part entière ; déposé sur un autre outil, les deux partagent un menu.
- Le menu **⋯** d’un outil le déplace vers le haut ou vers le bas, le groupe ou le dégroupe.

**Réinitialiser** restaure la disposition d’origine.

## Dessin contraint

Maintenez <kbd>Shift</kbd> pendant le glissement pour contraindre la forme :

- Rectangle → carré (largeur et hauteur égales)
- Ellipse → cercle
- Ligne → s’aligne par pas de 45°

## Propriétés des formes

Après avoir dessiné une forme, sélectionnez-la pour modifier ses propriétés dans le panneau des propriétés.

### Remplissage

Toute forme peut avoir un remplissage. La section Remplissage prend en charge :

- **Couleur unie** — choisissez-la avec le sélecteur de couleur HSV ou saisissez une valeur hexadécimale. Le sélecteur liste aussi les couleurs du document.
- **Dégradé** — linéaire, radial, angulaire ou diamant, avec des arrêts de dégradé modifiables. Tant que le sélecteur du dégradé est ouvert, le canevas affiche ses poignées : faites glisser une extrémité ou un point de rayon pour le déplacer, maintenez <kbd>Shift</kbd> pour le faire tourner par pas de 15°, et faites glisser le carré d’un arrêt pour le faire coulisser le long de la ligne
- **Maille** — une grille de points colorés qui se mélangent sur le calque. L’onglet Maille affiche chaque point : sélectionnez-en un pour changer sa couleur, ou modifiez **Colonnes** et **Lignes** (jusqu’à 4 dans chaque sens)
- **Image** — choisissez un fichier image comme remplissage, ou collez une adresse dans **URL de l'image** et choisissez **Charger** pour récupérer depuis le web une image de 64 Mo au maximum

Un remplissage image se place selon l’un de cinq modes : **Remplir** couvre le calque et recadre l’image, **Ajuster** montre l’image entière dans le calque, **Étirer** étire l’image entière aux proportions du calque, **Recadrer** permet de choisir la partie de l’image à afficher, et **Mosaïque** répète l’image.

Pour recadrer ou recentrer une image sur le canevas, double-cliquez sur le calque, appuyez sur <kbd>Enter</kbd> quand il est sélectionné ou choisissez **Recadrer l'image** dans son menu contextuel ou son remplissage image. L’image apparaît en entier, estompée hors du calque. Faites glisser les poignées du calque pour recadrer, faites glisser l’image pour la déplacer derrière le calque, et faites glisser les points d’angle de l’image pour la mettre à l’échelle. <kbd>Enter</kbd> ou <kbd>Esc</kbd> termine.

### Contour

Ajoutez un contour à n’importe quelle forme. Les propriétés du contour comprennent :

- **Largeur** — uniforme, ou par côté avec **Côtés du contour**
- **Couleur** — couleur unie avec opacité
- **Alignement** — à l’intérieur, centré ou à l’extérieur du bord de la forme
- **Extrémités** — aucune, arrondie, carrée, flèche en lignes, flèche triangulaire
- **Jointures** — en onglet, biseautée, arrondie
- **Trait en pointillés** — tiret et espace

### Rayon des coins

Disponible pour les rectangles, cadres, composants, instances, polygones et étoiles. Cliquez sur le bouton des coins indépendants pour régler chaque coin (haut gauche, haut droit, bas gauche, bas droit) séparément ; les coins d’un polygone ou d’une étoile partagent un seul rayon, qui arrondit aussi ses coins intérieurs.

Sur le canevas, survolez un rectangle sélectionné pour afficher une poignée dans chaque coin et faites-en glisser une pour arrondir les coins. Les coins égaux changent ensemble et les coins différents un par un ; maintenez <kbd>⌥</kbd> pour inverser ces deux comportements et <kbd>⇧</kbd> pour arrondir à la dizaine. Un polygone ou une étoile a une seule poignée de rayon, sous son sommet, qui arrondit tous ses coins ; faites glisser la poignée de son sommet suivant autour du centre pour changer le nombre de sommets, et la poignée du premier point intérieur d’une étoile vers le centre ou à l’opposé pour changer son rapport. Les poignées se masquent tant que la forme mesure moins de 108 pixels de large à l’écran ; zoomez pour les atteindre.

### Arcs d’ellipse

Sélectionnez une ellipse pour voir son arc dans le panneau des propriétés : **Départ** est l’angle de départ de l’arc, en degrés ; **Balayage** est la part du tour complet qu’il couvre, en pourcentage ; et **Rapport** est la taille du trou central, en pourcentage de l’ellipse, pour les anneaux et les graphiques en anneau. Saisissez une valeur, ou utilisez les poignées de l’ellipse sur le canevas.

### Effets

Ajoutez des effets visuels depuis la section Effets :

- **Ombre portée** — décalage, rayon de flou, étendue, couleur
- **Ombre interne** — mêmes réglages, rendue à l’intérieur de la forme
- **Flou de calque** — floute tout le nœud
- **Flou d'arrière-plan** — floute le contenu situé derrière le nœud
- **Flou de premier plan** — floute le contenu situé devant

Cliquez sur **+** pour ajouter un effet. Cliquez sur l’icône en forme d’œil pour activer ou désactiver un effet.

## Cadres et sections

Les **cadres** sont des conteneurs. Faites glisser des formes dans un cadre pour en faire ses enfants, ou commencez à dessiner à l’intérieur : une nouvelle forme va dans le cadre situé sous le point de départ. Dessiner un cadre par-dessus des nœuds existants place à l’intérieur ceux, non verrouillés, qu’il recouvre entièrement. Les nouveaux cadres rognent leur contenu (désactivez **Rogner le contenu** pour laisser les enfants dépasser), et les cadres prennent en charge l’[auto-layout](./auto-layout).

Sélectionnez l’outil Cadre pour parcourir dans le panneau des propriétés des préréglages repliables pour téléphones, tablettes, ordinateurs, présentations, montres, papier, réseaux sociaux, ressources de la communauté Figma et appareils archivés. Choisir un préréglage crée un cadre de cette taille et revient à l’outil Déplacer.

Les **sections** sont des conteneurs qui intègrent les nœuds frères qu’elles recouvrent entièrement quand elles sont dessinées, déplacées ou redimensionnées. Elles servent à organiser de grands canevas en zones logiques.

## Raccourcis clavier

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Outil Rectangle | <kbd>R</kbd> | <kbd>R</kbd> |
| Outil Ellipse | <kbd>O</kbd> | <kbd>O</kbd> |
| Outil Ligne | <kbd>L</kbd> | <kbd>L</kbd> |
| Outil Cadre | <kbd>F</kbd> ou <kbd>A</kbd> | <kbd>F</kbd> ou <kbd>A</kbd> |
| Outil Section | <kbd>⇧</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>S</kbd> |
| Contraindre en carré ou en cercle | <kbd>Shift</kbd> + glissement | <kbd>Shift</kbd> + glissement |

## Conseils

- Les sections peuvent se placer sur la page ou dans une autre section, pas dans des cadres.
- Utilisez des cadres avec [auto-layout](./auto-layout) pour construire des mises en page adaptatives.
- [Exportez](./exporting) des formes ou des groupes en images depuis le panneau des propriétés.
