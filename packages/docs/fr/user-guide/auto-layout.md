---
title: Disposition automatique
description: Disposition flex et en grille dans Pairdraw — direction, espacement, marges intérieures, alignement, dimensionnement des enfants et pistes CSS Grid.
play: auto-layout
---

# Disposition automatique

La disposition automatique place les objets enfants automatiquement dans un cadre. Elle propose deux modes : **flex** (flux horizontal ou vertical) et **grille** (lignes et colonnes avec dimensionnement des pistes).

<PlayCanvas />

## Activer la disposition automatique

- Sélectionnez un cadre et appuyez sur <kbd>⇧</kbd><kbd>A</kbd> (<kbd>Shift</kbd> + <kbd>A</kbd>) pour activer ou désactiver la disposition automatique.
- Sélectionnez des objets libres (sans cadre parent) et appuyez sur <kbd>⇧</kbd><kbd>A</kbd> pour les envelopper dans un nouveau cadre en disposition automatique.

Lors de l’enveloppement d’une sélection, les objets sont triés selon leur position visuelle : de gauche à droite pour une disposition horizontale, de haut en bas pour une disposition verticale.

## Direction

Choisissez comment les enfants s’enchaînent avec **Flux**, dans la section Disposition, et activez le retour à la ligne avec **Retour à la ligne** dans **Détails de la disposition** :

- **Horizontale :** les enfants s’enchaînent de gauche à droite.
- **Verticale :** les enfants s’enchaînent de haut en bas.
- **Retour à la ligne :** les enfants passent à la ligne ou à la colonne suivante quand la place manque.

## Espacement

### Espacement entre les enfants

L’espace entre deux enfants voisins. Une seule valeur s’applique entre tous les enfants.

### Marges intérieures

L’espace entre le bord du cadre et ses enfants. Réglez une valeur commune à tous les côtés, ou dépliez le réglage pour définir chaque côté séparément (haut, droite, bas, gauche).

## Alignement

### Distribution (axe principal)

Détermine la répartition des enfants dans le sens de la disposition. Réglez-la avec la grille **Alignement** dans **Détails de la disposition** :

- **Début :** les enfants se regroupent au début.
- **Centre :** les enfants sont centrés.
- **Fin :** les enfants se regroupent à la fin.
- **Espace entre :** les enfants se répartissent avec un espace égal entre eux ; choisissez **Auto** dans le menu du champ d’espacement.
- **Espace autour :** chaque enfant reçoit une part égale de l’espace libre, moitié de chaque côté, en plus de l’espacement ; choisissez-le dans le menu du champ d’espacement.

### Alignement (axe transversal)

La même grille détermine la position des enfants perpendiculairement au sens de la disposition :

- **Début :** les enfants s’alignent au début.
- **Centre :** les enfants sont centrés.
- **Fin :** les enfants s’alignent à la fin.

Pour étirer un enfant sur l’axe transversal, réglez sa dimension sur cet axe sur **Remplir**.

## Dimensionnement des enfants

Chaque enfant d’un cadre en disposition automatique peut avoir son propre mode de dimensionnement :

- **Fixe :** utilise la largeur ou la hauteur explicite de l’enfant.
- **Remplir :** s’étire pour occuper l’espace disponible dans le parent.
- **Ajuster au contenu :** se réduit à la taille du contenu de l’enfant.

## Inclure les contours dans la disposition

Par défaut, un cadre en disposition automatique dispose son contenu comme si aucun calque n’avait de contour, comme le fait Figma. Activez **Inclure les contours dans la mise en page** dans **Détails de la disposition** pour faire de la place aux contours : le contour du cadre lui-même repousse son contenu vers l’intérieur, et les contours extérieurs de ses enfants occupent de l’espace entre eux.

Un cadre en disposition automatique fixe n’est jamais plus petit que la place occupée par ses marges intérieures, plus les contours intérieurs qu’il compte lorsque **Inclure les contours dans la mise en page** est activé. Le définir plus petit le fait grandir jusqu’à cette place, comme dans Figma. Un cadre enregistré plus petit que ses marges intérieures avant ce changement conserve sa taille enregistrée à l’ouverture du fichier, et grandit jusqu’à ses marges intérieures à la prochaine modification.

## Réordonner par glisser-déposer

Dans un cadre en disposition automatique, faites glisser un enfant pour le réordonner parmi ses frères. Un indicateur d’insertion montre où l’enfant sera déposé. Un objet amené depuis ailleurs dans un cadre en disposition automatique est inséré de la même façon ; dans un cadre avec retour à la ligne, il va dans la ligne située sous le pointeur. Dessiner dans un cadre en disposition automatique ajoute le nouvel objet à la fin de son flux.

Maintenez <kbd>⌃</kbd> (<kbd>Ctrl</kbd> sous Windows et Linux) pendant le glissement pour ignorer la disposition automatique : l’objet est déposé là où vous le relâchez, comme enfant positionné en absolu.

## Panneau des propriétés

Quand un cadre en disposition automatique est sélectionné, la section Disposition du panneau des propriétés affiche le flux et une image des marges intérieures et de l’espacement. **Détails de la disposition** contient les limites de taille, l’alignement, l’espacement, les marges intérieures, le retour à la ligne et les pistes de grille ; activez-le dans le menu **⋯** du panneau s’il n’est pas affiché.

## Poignées sur le canevas

Sélectionnez un seul cadre flex et le canevas affiche ses poignées de marges intérieures et d’espacement, comme Figma. Survolez une zone de marge intérieure ou l’espace entre deux enfants pour la teinter ; double-cliquez sur une valeur teintée pour la modifier.

- Faites glisser une zone de marge intérieure pour changer ce côté. Maintenez <kbd>⇧</kbd> (<kbd>Shift</kbd>) pour déplacer la valeur par pas de 10. Maintenez <kbd>⌥</kbd> (<kbd>Alt</kbd>) pour changer le côté opposé sur le même axe, ou <kbd>⌥</kbd><kbd>⇧</kbd> (<kbd>Alt</kbd> + <kbd>Shift</kbd>) pour changer les quatre.
- Faites glisser l’espace entre les enfants pour changer **Item spacing**. Avec **Renvoi** activé, l’espace entre les lignes renvoyées modifie **Counter axis spacing**.
- Maintenez <kbd>⇧</kbd> en faisant glisser un espacement pour le déplacer par les mêmes pas.
- Les poignées se masquent quand une valeur est nulle, quand l’espacement est **Espace entre** et sur les cadres générés. Une instance peut modifier ses propres marges intérieures et son espacement, enregistrés comme surcharge d’instance. Un glissement s’affiche en aperçu sur le canevas et est validé en une seule étape d’annulation.

## Raccourcis clavier

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Activer ou désactiver la disposition automatique | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

## CSS Grid

La disposition en grille répartit les enfants en lignes et en colonnes avec un dimensionnement explicite des pistes.

### Activer la grille

Sélectionnez un cadre et choisissez **Disposition en grille** dans le contrôle **Flux** de la section Disposition pour passer de flex à grille.

### Dimensionnement des pistes

Définissez les pistes de colonnes et de lignes avec trois modes de dimensionnement :

- **Remplir (fr) :** unité fractionnaire, répartit l’espace disponible proportionnellement ;
- **Fixe (px) :** taille fixe en pixels ;
- **Auto :** s’adapte au contenu.

Exemple : trois colonnes `1fr 200px 1fr` créent une mise en page avec une colonne centrale fixe et des côtés flexibles.

Réglez un cadre en grille sur **Ajuster au contenu** pour le dimensionner selon ses pistes et ses espacements. Sur un axe ajusté, une piste fractionnaire (`fr`) prend la taille de son contenu au lieu de partager l’espace, et le minimum et le maximum du cadre s’appliquent toujours.

### Espacements de la grille

Réglez séparément l’espacement horizontal (entre colonnes) et vertical (entre lignes) des cellules.

### Placement des enfants

Les enfants sont placés automatiquement dans les cellules, ligne par ligne. Vous pouvez modifier ce placement avec les valeurs de début et d’étendue de colonne et de ligne dans les propriétés de disposition de l’enfant.

### Export JSX et Tailwind

Les dispositions en grille s’exportent en JSX avec des classes Tailwind : `grid grid-cols-3`, `gap-x-4 gap-y-2`, `col-start-2 row-span-2`.

## Conseils

- La disposition automatique est recalculée dès sa création : les limites de la sélection se mettent à jour immédiatement.
- Imbriquez des cadres en disposition automatique pour des mises en page adaptatives complexes (par exemple un cadre vertical contenant des rangées horizontales).
- Utilisez le dimensionnement « Remplir » pour qu’un enfant occupe l’espace restant, comme `flex-grow: 1` en CSS.
- Utilisez la grille pour les tableaux de bord, les galeries et les formulaires, tout ce qui a une structure à deux dimensions.
- Voir [Dessiner des formes](./drawing-shapes) pour créer les cadres auxquels s’applique la disposition automatique.
- Voir [Composants](./components) pour utiliser la disposition automatique dans des composants réutilisables.
