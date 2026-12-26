---
title: Menu contextuel
description: Actions du menu contextuel de Pairdraw — presse-papiers, ordre d’empilement, groupes, composants et autres.
---

# Menu contextuel

Faites un clic droit sur le canevas ou sur un calque dans la liste Calques pour ouvrir le menu contextuel. Si vous faites un clic droit sur un nœud, il est d’abord sélectionné. Les actions qui exigent une sélection sont désactivées quand rien n’est sélectionné.

## Copier/Coller en tant que

Le sous-menu **Copier/Coller en tant que** propose d’autres formats de presse-papiers et d’autres façons de coller :

| Action | Raccourci (Mac) | Raccourci (Win/Linux) |
|--------|-----------------|-----------------------|
| Copier en texte | — | — |
| Copier en SVG | — | — |
| Copier en PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Copier en JSX | — | — |
| Copier en HTML | — | — |
| Copier l’ID du nœud | — | — |
| Copier le XPath | — | — |
| Copier les propriétés | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Coller les propriétés | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>V</kbd> |
| Coller pour remplacer | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>R</kbd> |
| Coller en code | — | — |
| Coller en texte | — | — |

- **Copier en PNG** effectue un rendu à 2× et place l’image dans le presse-papiers du système

## Actions du presse-papiers

| Action | Raccourci (Mac) | Raccourci (Win/Linux) |
|--------|-----------------|-----------------------|
| Copier | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Couper | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Coller ici | — | — |
| Dupliquer | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Supprimer | ⌫ | <kbd>Backspace</kbd> / Delete |

**Coller ici** colle à l’emplacement du pointeur, centré sur lui.

## Copier et coller les propriétés

Les deux se trouvent dans le sous-menu **Copier/Coller en tant que**.

- **Copier les propriétés** place le calque sélectionné dans le presse-papiers du système.
- **Coller les propriétés** applique l’apparence du calque copié à chaque calque sélectionné.

## Note pour l’agent

**Note pour l’agent** (<kbd>C</kbd>) commence une note sur la sélection. Voir [Commentaires](/user-guide/comments).

## Ordre d’empilement

Le sous-menu **Ordre** déplace les nœuds sélectionnés au sein de leur parent.

| Action | Raccourci (Mac) | Raccourci (Win/Linux) |
|--------|-----------------|-----------------------|
| Avancer | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd> + <kbd>]</kbd> |
| Mettre au premier plan | ] | ] |
| Reculer | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Ctrl</kbd> + <kbd>[</kbd> |
| Mettre en arrière-plan | [ | [ |

## Groupement

| Action | Raccourci (Mac) | Raccourci (Win/Linux) |
|--------|-----------------|-----------------------|
| Grouper la sélection | <kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Mettre la sélection dans un cadre | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> |
| Dégrouper | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Ajouter un auto-layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

- **Dégrouper** apparaît quand un seul groupe est sélectionné
- **Ajouter un auto-layout** enveloppe la sélection dans un nouveau cadre en [auto-layout](./auto-layout)

## Actions sur les composants

Les actions sur les composants s’affichent en violet, assorties à la couleur des composants.

| Action | Raccourci (Mac) | Raccourci (Win/Linux) | Disponible sur |
|--------|-----------------|-----------------------|----------------|
| Créer un composant | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Une sélection autre qu’un composant seul |
| Combiner en variantes | — | — | Composants sélectionnés |
| Créer une instance | — | — | Un composant seul |
| Aller au composant principal | — | — | Instances |
| Envoyer les modifications au composant principal | — | — | Instances modifiées |
| Réinitialiser toutes les modifications | — | — | Instances modifiées |
| Détacher l’instance | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>B</kbd> | Instances |

Voir [Composants](./components) pour le détail du flux de travail avec les composants.

## Visibilité et verrouillage

| Action | Raccourci (Mac) | Raccourci (Win/Linux) |
|--------|-----------------|-----------------------|
| Masquer / Afficher | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Verrouiller / Déverrouiller | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

Le libellé change selon l’état du nœud (par exemple **Masquer** pour un nœud visible, **Afficher** pour un nœud masqué).

## Déplacer vers la page

Le sous-menu **Déplacer vers la page** liste toutes les pages sauf la page actuelle. Il apparaît quand le document a plus d’une page. Choisissez une page pour y déplacer les nœuds sélectionnés.

## Autres éléments

Ils apparaissent quand ils conviennent à la sélection :

- **Recadrer l’image** — sur un calque dont l’image peut être recadrée
- **Organiser automatiquement** — Écarter, Écarter et compacter, Regrouper en lignes, et des dispositions en flux, en arbre, radiales et en réseau
- **Ajouter un lien**, **Modifier le lien**, **Ouvrir le lien**, **Supprimer le lien** — sur du texte
- **Convertir en vecteur** — sur un remplissage image
- **Image IA** — **Supprimer l’arrière-plan**, **Remplacer l’arrière-plan**, **Générer un remplissage d’image**
- **Plus d’actions** — **Utiliser comme masque**, **Aplatir**, **Vectoriser le texte**, **Vectoriser le contour**, **Retourner horizontalement**, **Retourner verticalement**

Un clic droit sur un repère sélectionné propose **Supprimer le repère**.

## Conseils

- Un clic droit sur une zone vide du canevas donne accès à **Coller ici**, pratique pour placer du contenu à un endroit précis.
- Les actions sur les composants n’apparaissent que lorsqu’elles s’appliquent (par exemple **Créer une instance** uniquement pour les composants).
- Le menu contextuel affiche les touches de ses commandes : c’est un bon moyen de découvrir des raccourcis que vous ne connaissez pas encore.
