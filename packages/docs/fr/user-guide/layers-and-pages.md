---
title: Calques et pages
description: Gérer les calques, les pages et le panneau des propriétés dans Pairdraw.
---

# Calques et pages

Le canevas remplit la fenêtre, avec des éléments flottant au-dessus. Le panneau de gauche a les onglets **Calques**, **Ressources**, **Variables** et **Agents**, le panneau des propriétés est à droite et les outils se trouvent dans un dock en bas. Les deux panneaux peuvent être repliés et redimensionnés en largeur par glissement. Voir [Panneaux latéraux](./canvas-navigation#side-panels).

## Panneau des calques

L’onglet **Calques** affiche la hiérarchie du document sous forme d’arbre.

### Vue en arbre

Les nœuds sont affichés dans un arbre repliable. Cliquez sur le chevron à côté d’un cadre, d’un groupe ou d’un composant pour déplier ou replier ses enfants.

### Réordonner par glisser-déposer

Faites glisser les calques pour les réordonner. Les nœuds placés plus haut dans la liste sont dessinés au-dessus.

### Afficher ou masquer

Cliquez sur l’icône en forme d’œil d’un calque pour le masquer ou l’afficher sur le canevas. Les nœuds masqués restent dans l’arbre. Le bouton cadenas voisin verrouille ou déverrouille le calque.

### Renommer

Double-cliquez sur le nom d’un calque pour le renommer sur place. Appuyez sur <kbd>Enter</kbd> ou cliquez ailleurs pour valider, sur <kbd>Escape</kbd> pour annuler.

### Synchronisation de la sélection

Cliquer sur un calque du panneau sélectionne le nœud correspondant sur le canevas, et inversement. <kbd>Shift</kbd> + clic sélectionne une plage.

### Rechercher des calques

Appuyez sur <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), choisissez **Édition → Rechercher des calques…** ou cliquez sur le bouton **Rechercher des calques** pour chercher les calques de la page affichée par leur nom. Choisir un résultat sélectionne ce calque et l’amène dans la vue.

## Panneau Pages

La liste **Pages** de l’onglet **Calques** montre toutes les pages du document. Elle peut être repliée, et vous pouvez faire glisser son bord pour la redimensionner.

- **Changer de page :** cliquez sur une page pour l’afficher sur le canevas
- **Ajouter une page :** cliquez sur le bouton **+**
- **Supprimer une page :** faites un clic droit sur une page et choisissez **Supprimer** ; un document garde au moins une page
- **Renommer une page :** double-cliquez sur son nom, ou faites un clic droit dessus et choisissez **Renommer**
- **Réordonner les pages :** faites glisser une page vers le haut ou vers le bas

Une page dont le nom est fait de tirets est dessinée comme une ligne de séparation.

## Documents et récupération {#documents-and-recovery}

Voir [Accueil](/user-guide/home) pour ouvrir, créer et gérer les fichiers.

Un nouveau design est conservé comme brouillon sur cet ordinateur tant qu’il n’a pas de fichier : fermer son onglet ne demande donc rien. L’Accueil liste les brouillons ; ouvrez-en un pour le continuer, ou choisissez **Supprimer le brouillon** pour le retirer.

Dans **Paramètres → Fichiers et récupération**, **Garder une copie de secours du travail non enregistré** contrôle les brouillons et les copies de secours. Quand Pairdraw propose **Récupérer le travail non enregistré**, vous pouvez restaurer un document ou abandonner sa copie de secours.

Un fichier que vous avez ouvert garde aussi une sauvegarde des modifications qui n’y ont pas encore été enregistrées. À la prochaine ouverture de ce fichier, **Modifications récupérées** propose **Enregistrer** pour les écrire dans le fichier, **Enregistrer sous…** pour les enregistrer dans un nouveau fichier, ou **Ne pas enregistrer** pour garder le fichier tel quel et abandonner la sauvegarde. Fermer la boîte de dialogue conserve la sauvegarde pour la prochaine fois.

La récupération reste sur cet ordinateur ; elle ne remplace pas l’enregistrement d’un fichier ni une sauvegarde.

## Panneau des propriétés

Le panneau des propriétés, à droite, affiche les propriétés de la sélection. Double-cliquez sur le nom en haut du panneau pour renommer le calque. Le dock en bas bascule entre **Design**, **Prototype** et **Code**.

### Onglet Design

Affiche les propriétés des nœuds sélectionnés, organisées en sections telles que :

- **Taille** et **Place** — dimensions, position et rotation
- **Disposition** — réglages de l’[auto-layout](./auto-layout)
- **Police** — famille, taille, graisse et espacement (visible pour du texte)
- **Remplissage** — couleur unie, dégradés, maillage, remplissages image, liaisons de variables
- **Contour** — couleur, largeur, extrémité, jointure, tirets
- **Effets** — ombre portée, ombre interne, flou de calque, flou d’arrière-plan, flou de premier plan
- **Apparence** — opacité et mode de fusion
- **Export** — voir [Exporter](./exporting)

Les sections inutilisées restent masquées jusqu’à ce que vous les ajoutiez depuis le menu **…** du panneau.

Quand aucun nœud n’est sélectionné, le panneau affiche les propriétés de la page, dont la couleur de fond du canevas.

Pour la vérification du design, voir [Vérifier un design](/user-guide/checking-designs).

### Onglet Code

Affiche la sélection sous forme de code. Basculez entre **CSS**, **Tailwind**, **JSX** et **HTML** ; **Vue** et **React** sont dans le menu **…**.

## Raccourcis clavier

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Rechercher des calques | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Panneau des calques | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Panneau des propriétés | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Conseils

- Utilisez le panneau des calques pour trouver des nœuds qui se chevauchent et sont difficiles à cliquer sur le canevas.
- Le [menu contextuel](./context-menu) propose d’autres actions sur les nœuds sélectionnés.
- Voir [Sélection et manipulation](./selection-and-manipulation) pour les raccourcis d’ordre d’empilement (]/[) et la visibilité et le verrouillage.
