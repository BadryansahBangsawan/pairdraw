---
title: Modifier du texte
description: Créer et modifier du texte avec mise en forme enrichie, polices et édition directe dans Pairdraw.
play: text
---

# Modifier du texte

Créez des nœuds de texte et modifiez-les directement sur le canevas, avec une prise en charge complète du texte enrichi.

<PlayCanvas />

## Créer du texte

Appuyez sur <kbd>T</kbd> pour activer l’outil Texte, puis cliquez sur le canevas. Un nœud de texte vide apparaît avec un point d’insertion clignotant : commencez à taper tout de suite.

## Édition directe

Double-cliquez sur un nœud de texte existant pour passer en mode d’édition directe, ou sélectionnez-le et appuyez sur <kbd>Enter</kbd>. Cliquez hors du nœud de texte, ou appuyez sur <kbd>Escape</kbd>, pour valider et quitter l’édition.

## Déplacer le point d’insertion

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Gauche / droite | <kbd>←</kbd> / <kbd>→</kbd> | <kbd>←</kbd> / <kbd>→</kbd> |
| Haut / bas | <kbd>↑</kbd> / <kbd>↓</kbd> | <kbd>↑</kbd> / <kbd>↓</kbd> |
| Mot par mot | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>Ctrl</kbd> + <kbd>→</kbd> |
| Début / fin de ligne | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Home</kbd> / <kbd>End</kbd> |

Maintenez <kbd>Shift</kbd> avec n’importe quelle touche de déplacement pour étendre la sélection.

## Sélectionner du texte

- **Cliquez** dans un nœud de texte pour placer le point d’insertion
- **Cliquez et faites glisser** pour sélectionner une plage de texte
- **Double-cliquez** sur un mot pour le sélectionner
- **Triple-cliquez** pour sélectionner tout le texte du nœud

## Mise en forme enrichie

Appliquez une mise en forme au texte sélectionné, ou basculez le style de tout le nœud quand rien n’est sélectionné.

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Gras | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>B</kbd> |
| Italique | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd> + <kbd>I</kbd> |
| Souligné | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Ctrl</kbd> + <kbd>U</kbd> |

Le barré n’a pas de raccourci clavier ; utilisez le bouton **S**.

La mise en forme s’applique caractère par caractère.

Les boutons **B / I / U / S** se trouvent sous **Détails du texte** dans le panneau des propriétés. Ajoutez **Détails du texte** depuis le menu **…** du panneau s’il est masqué.

## Liens

Le texte peut pointer vers une page web ou une adresse de courriel, sur tout le texte ou sur les caractères sélectionnés. Le calque étant sélectionné, choisissez **Ajouter un lien** sous **Détails du texte** dans le panneau des propriétés, ou dans le menu du canevas. L’éditeur de liens s’ouvre sous le texte : tapez une adresse — un domaine seul ou `name@host` reçoit son `https://` ou `mailto:` — et appuyez sur <kbd>Enter</kbd> pour l’appliquer, ou <kbd>Escape</kbd> pour fermer sans rien changer. L’éditeur sert aussi à modifier le lien plus tard et à le retirer.

⌘-clic (Ctrl-clic sous Windows et Linux) sur un lien du canevas l’ouvre.

## Opérations d’édition

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Supprimer le mot avant le point d’insertion | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Supprimer jusqu’au début de la ligne | <kbd>⌘</kbd><kbd>⌫</kbd> | — |
| Couper | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Copier | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Coller | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd> |

## Redimensionnement et troncature

Le contrôle **Redimensionnement** (**Étendre**, **Renvoi**, **Fixe**) définit comment la zone de texte suit son contenu :

- **Largeur automatique** — la zone grandit pour que chaque ligne tienne sur une seule ligne (le redimensionnement automatique en largeur et hauteur de Figma).
- **Hauteur automatique** — la largeur reste fixe et la zone grandit en hauteur quand le texte passe à la ligne.
- **Fixe** — la zone garde la taille que vous lui donnez.

**Troncature**, sous **Détails du texte**, coupe le texte qui dépasse la zone : **Points de suspension finaux** ajoute une ellipse, et **Lignes maximales** limite le nombre de lignes dessinées avant la troncature.

## Sélecteur de police

Ouvrez le sélecteur de police dans la section Police du panneau des propriétés pour changer de famille. Le sélecteur offre :

- **Un filtre de recherche** — tapez pour réduire la liste des polices
- **Un aperçu des polices** — chaque nom de police est affiché dans sa propre fonte
- **Des filtres** — afficher les polices du fichier, de l’ordinateur ou les polices en ligne
- **La police actuelle** — marquée d’une coche

## Variables de famille de police

Une famille de police peut provenir d’une variable de type chaîne. Dans la section Police, choisissez **Appliquer la variable** et choisissez une variable dont la valeur est un nom de famille de police. Le texte suit alors la variable : changer le mode de la variable, ou sa valeur, change la famille, et l’éditeur charge les polices de la nouvelle famille.

## Texte sur un tracé

Les calques de texte sur tracé importés de Figma conservent la disposition courbe de leurs glyphes. Il s’agit de la prise en charge des calques de texte sur tracé déjà importés, et non d’un outil de dessin séparé permettant d’attacher un texte à un nouveau tracé.

## Graisse

Changez la graisse dans la section Police du panneau des propriétés. Les graisses disponibles dépendent de la famille choisie (par exemple Regular, Medium, Bold, Black).

## Polices variables

Quand la police du texte est variable, comme Inter, **Détails du texte** liste ses axes (graisse, taille optique, chasse et tous les autres axes de la police). Tapez ou faites glisser une valeur pour la régler. La taille optique affiche **Auto** tant qu’elle suit la taille de police ; saisissez une valeur, ou choisissez **Fixe**, pour la figer.

## Sources de polices

- **Police par défaut** — Inter est fournie avec l’application
- **Polices du système** — les polices installées sur votre ordinateur
- **Polices en ligne** — Google Fonts, Fontsource, Bunny Fonts et Fontshare

Activez ou désactivez **Télécharger les polices manquantes** et choisissez les fournisseurs dans **Paramètres → Polices**, qu’ouvre la roue dentée de la section Police.

## Polices du document

Déposez un fichier TTF, OTF, WOFF ou WOFF2 sur le canevas pour ajouter sa famille au document lui-même : la famille apparaît dans le sélecteur de polices et voyage dans le fichier `.fig`. Les polices portées par le document n’exigent ni installation ni fournisseur.

## Polices manquantes et substitutions

Quand une famille ou un style demandé ne peut pas être chargé, Pairdraw affiche un avertissement au lieu de dessiner silencieusement une police de secours.

Dépliez l’avertissement pour voir chaque fonte concernée et son substitut actif. Utilisez **Sélectionner les calques** pour repérer tous les nœuds de texte concernés, **Remplacer les polices** pour échanger une fonte contre une fonte disponible, ou **Réessayer les polices** après avoir modifié l’accès réseau ou les réglages des fournisseurs.

## Remplacer des polices

**Remplacer les polices** s’ouvre depuis l’avertissement de polices manquantes et depuis le pied de tout menu de famille de police. La boîte liste toutes les familles et tous les styles utilisés par le document, les fontes manquantes en premier, avec le nombre de calques de texte qui les utilisent. Les fontes manquantes sont sélectionnées par défaut et pointent vers Inter Regular ; n’importe quelle ligne peut être décochée ou dirigée vers une autre famille et un autre style.

Appliquer les remplacements change tous les endroits où la fonte d’origine apparaît (la police propre de chaque calque de texte, chaque plage de caractères qui la remplace et les styles de texte), en une seule étape annulable. Les autres polices gardent leurs plages de caractères.

## Conseils

- La mise en forme enrichie est conservée à l’ouverture et à l’enregistrement des fichiers `.fig`.
- Voir [Composants](./components) pour le fonctionnement des substitutions de texte dans les instances de composants.
