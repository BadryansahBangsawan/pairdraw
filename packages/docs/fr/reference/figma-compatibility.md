# Compatibilité avec Figma

Comparaison, fonction par fonction, entre les capacités de Figma Design et l’état actuel de leur implémentation dans Pairdraw.

::: tip Légende
✅ Pris en charge — fonctionne de bout en bout · 🟡 Partiel — le comportement principal existe, mais certaines sous-fonctions manquent · 🔲 Pas encore implémenté
:::

**Couverture :** 142 fonctions Figma traitées sur 158 — 122 ✅ entièrement prises en charge, 20 🟡 partielles et 16 🔲 pas encore. Dernière mise à jour : 2026-12-26.

## Interface et navigation

| Fonction                                   | État | Notes                                                                                                                                                                                                                                                                                                           |
| -------------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Barre d’outils de design | ✅ | Dock d’outils en bas : Déplacer, Cadre/Section, formes, Plume/Crayon, Texte, Main, Commentaire ; personnalisable, avec un sélecteur d’icônes |
| Panneau Calques (barre latérale gauche) | ✅ | Onglet **Calques** du panneau de gauche : arbre dépliable et repliable, réordonnancement par glissement, bascule de visibilité ; largeur réglable |
| Panneau Pages                              | ✅   | Ajouter, supprimer et renommer des pages ; état de vue propre à chaque page                                                                                                                                                                                                                                     |
| Panneau Propriétés (barre latérale droite) | ✅ | Apparence, Remplissage, Contour, Effets, Typographie, Disposition, Repères de mise en page, Contraintes, Position, Masque, Propriétés de composant, Couleurs de la sélection, Export ; largeur réglable |
| Zoom et déplacement                        | ✅   | <kbd>Ctrl</kbd> + molette, pincement, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100 %) / <kbd>⌘</kbd><kbd>1</kbd> (tout afficher) / <kbd>⌘</kbd><kbd>2</kbd> (sélection), <kbd>Space</kbd> + glissement, bouton central de la souris, outil Main (<kbd>H</kbd>)          |
| Règles du canevas                          | ✅   | Règles supérieure et gauche avec bandes de mise en évidence de la sélection et badges de coordonnées                                                                                                                                                                                                            |
| Couleur de fond du canevas                 | ✅   | Fond propre à chaque page, depuis le panneau Propriétés                                                                                                                                                                                                                                                         |
| Repères du canevas | ✅ | Glissez des repères depuis les règles sur le canevas ou les cadres ; sélection, déplacement, duplication, suppression et annulation ; enregistrés dans le `.fig` |
| Menu des actions / palette de commandes | ✅ | <kbd>⌘</kbd><kbd>K</kbd> ouvre **Rechercher ou lancer**, avec les actions de l’éditeur et de l’application |
| Menu contextuel                            | ✅   | Clic droit avec presse-papiers, ordre de superposition, groupes, composants, visibilité, verrouillage et déplacement vers une page                                                                                                                                                                              |
| Raccourcis clavier | 🟡 | Outils, outil de zoom, édition, booléens, aplatissement, masques, composants, alignement, ordre d’empilement, navigation, mise en forme du texte ; modifiables dans **Paramètres → Raccourcis** |
| Rechercher et remplacer                    | 🟡   | Rechercher des calques (<kbd>⌘</kbd><kbd>F</kbd>) cherche par nom parmi les calques de la page affichée ; pas de recherche dans le texte ni de remplacement                                                                                                                                                     |
| Vue des contours des calques               | 🔲   | Vue filaire de tous les calques                                                                                                                                                                                                                                                                                 |
| Miniatures de fichier personnalisées       | 🔲   | Les fichiers enregistrés montrent un aperçu de leur première page, comme ceux de Figma sans page de couverture ; pas de choix de miniature                                                                                                                                                                      |
| Réglage des pas de déplacement | ✅ | Petit et grand pas de déplacement sous **Touches fléchées** dans **Paramètres → Canevas**, 1 px et 10 px par défaut |
| Menu de l’application | ✅ | Menus Fichier, Édition, Affichage, Objet, Texte et Disposition |
| Outils d’IA | 🟡 | Les agents de code travaillent sur le document ouvert via le serveur MCP intégré ; photos libres, vectorisation d’images, ainsi que génération d’images, suppression et remplacement d’arrière-plan et génération SVG avec vos propres clés de services d’image ; pas de chat ni de recherche IA intégrés |

## Calques et formes

| Fonction                                                      | État | Notes                                                                                                                                                                                                                                                          |
| ----------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Outils de forme (Rectangle, Ellipse, Ligne, Polygone, Étoile) | ✅   | Tous les types de formes de base ; nombre de côtés du polygone et rayon intérieur de l’étoile réglables                                                                                                                                                        |
| Cadres                                                        | ✅   | Masquage du contenu, système de coordonnées indépendant, préréglages de création et de redimensionnement comme dans Figma                                                                                                                                      |
| Groupes                                                       | ✅   | <kbd>⌘</kbd><kbd>G</kbd> pour grouper, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> pour dégrouper                                                                                                                                                                     |
| Sections                                                      | ✅   | Pastilles de titre, adoption automatique des objets qui les chevauchent, texte adapté à la luminance                                                                                                                                                           |
| Outil Arc (arcs, demi-cercles, anneaux)                       | ✅   | arcData avec angles de début et de fin et rayon intérieur                                                                                                                                                                                                      |
| Masques                                                       | ✅   | Utiliser comme masque (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>) ; masques alpha, vectoriels et de luminance dans la section Masque                                                                                                                                |
| Types et hiérarchie des calques | ✅ | Arbre de calques imbriqués avec les types de calques de Figma |
| Sélectionner des calques                                      | ✅   | Clic, Maj-clic, sélection au lasso rectangulaire                                                                                                                                                                                                               |
| Alignement et position                                        | ✅   | Position, rotation et dimensions dans le panneau Propriétés                                                                                                                                                                                                    |
| Copier et coller des objets | ✅ | Presse-papiers standard + format binaire Kiwi de Figma ; Copier comme texte/SVG/PNG/JSX/HTML |
| Mise à l’échelle proportionnelle | 🟡 | Le redimensionnement avec Maj conserve les proportions ; l’outil Échelle (<kbd>K</kbd>) met à l’échelle les contours, les effets et le texte |
| Verrouiller et déverrouiller des calques                      | ✅   | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> bascule le verrouillage ; les objets verrouillés ne peuvent être ni sélectionnés ni déplacés sur le canevas                                                                                                               |
| Afficher ou masquer un calque                                 | ✅   | Icône en forme d’œil dans le panneau Calques et raccourci <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd>                                                                                                                                                                 |
| Renommer des calques                                          | ✅   | Double-clic pour renommer dans le panneau Calques ; <kbd>Enter</kbd>, <kbd>Escape</kbd> ou perte du focus pour valider                                                                                                                                         |
| Premier plan / arrière-plan                                   | ✅   | Raccourcis ] et [ ; aussi dans le menu contextuel                                                                                                                                                                                                              |
| Déplacer vers une page                                        | ✅   | Déplacer les objets sélectionnés d’une page à l’autre depuis le menu contextuel                                                                                                                                                                                |
| Contraintes (redimensionnement adaptatif)                     | ✅   | Gauche, droite, centre, étirement et échelle sur chaque axe dans la section Contraintes ; appliquées quand le parent est redimensionné, y compris dans les instances                                                                                           |
| Sélection intelligente (répartir/aligner)                     | 🟡   | Aligner, répartir et **Ranger** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) depuis le panneau et le menu Disposition ; pas de poignées d’espacement de la sélection intelligente                                                                               |
| Repères de mise en page (colonnes, lignes, grille)            | ✅   | Grilles, colonnes et lignes sur les cadres, avec nombre, type, marge, gouttière et couleur ; styles de grille ; plusieurs cadres à la fois                                                                                                                     |
| Mesurer les distances entre calques                           | ✅   | Maintenez <kbd>⌥</kbd> et survolez pour afficher les distances depuis la sélection                                                                                                                                                                             |
| Modifier des objets en masse                                  | ✅   | Panneau Propriétés en sélection multiple : position, taille, apparence, remplissage, contour et effets modifiables sur plusieurs objets ; les valeurs communes s’affichent normalement, les valeurs différentes indiquent « Mixte »                            |
| Identifier des objets semblables                              | 🔲   | Trouver des calques similaires                                                                                                                                                                                                                                 |
| Copier et coller des propriétés                               | ✅   | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> par le presse-papiers du système, vers et depuis Figma : remplissages, contours, effets, coins, styles, variables, auto layout entre cadres, style de texte entre calques de texte |
| Relations parent-enfant                                       | ✅   | Hiérarchie complète avec parentIndex, changement de parent par glissement                                                                                                                                                                                      |

## Outils vectoriels

| Fonction                                                             | État | Notes                                                                                                                                                                                          |
| -------------------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Réseaux vectoriels                                                   | ✅   | Modèle compatible avec Figma, pas de simples tracés                                                                                                                                            |
| Outil Plume                                                          | ✅   | Points d’angle, courbes de Bézier, tracés ouverts ou fermés                                                                                                                                    |
| Outil Crayon                                                         | ✅   | Traits à main levée lissés en courbes, <kbd>⇧</kbd> pour des lignes droites                                                                                                                    |
| Modifier des calques vectoriels                                      | 🟡   | Sélection et glissement des points, poignées, segments et régions ; <kbd>⌘</kbd> courbe ; Suppr scinde les tracés ; la plume les prolonge ; pas de symétrie par point ni de réglage des angles |
| Opérations booléennes (Union, Soustraction, Intersection, Exclusion) | ✅   | Menu Objet (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) et commande du panneau ; les résultats restent des calques booléens modifiables                 |
| Aplatir des calques                                                  | ✅   | Aplatir (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) depuis le menu Objet et le menu du canevas                                                                                                      |
| Convertir les contours en tracés                                     | ✅   | Vectoriser le contour remplace chaque calque à contour par son remplissage et un vecteur de contour, en conservant rotation, opacité et effets                                                 |
| Convertir le texte en tracés                                         | ✅   | Vectoriser le texte transforme le texte en vecteurs de glyphes issus des contours de la police                                                                                                 |
| Outil Shape builder                                                  | 🔲   | Outil booléen interactif                                                                                                                                                                       |
| Décaler un tracé                                                     | 🔲   | Rétrécir ou élargir un tracé vectoriel                                                                                                                                                         |
| Simplifier un tracé                                                  | 🔲   | Réduire le nombre de points d’un vecteur                                                                                                                                                       |

## Texte et typographie

| Fonction                                                 | État | Notes                                                                                                                                                                                                                                                   |
| -------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Outil Texte et édition directe | ✅ | Édition sur le canevas, curseur, sélection et sélection de mots, sélection par glissement, double et triple clic, plages de style en texte enrichi (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, bouton **S**) |
| Texte sur un tracé                                       | 🟡   | Importe, affiche, sélectionne, redimensionne, modifie et exporte le `TEXT_PATH` de Figma ; modifier les caractères demande que les contours de la police utilisée soient disponibles en local                                                           |
| Rendu du texte (API Paragraph) | ✅ | Disposition de paragraphes de Skia pour la mise en forme, les retours à la ligne et les métriques |
| Chargement des polices (polices système) | ✅ | Inter par défaut, polices système installées et polices web téléchargées |
| Famille et graisse | ✅ | Choix de police avec recherche et aperçus ; sélection de la graisse dans le panneau de propriétés |
| Taille de police et interligne                           | ✅   | Modifiables dans la section Typographie                                                                                                                                                                                                                 |
| Alignement du texte                                      | ✅   | Gauche, centre, droite et justifié ; alignement vertical en haut, au milieu et en bas                                                                                                                                                                   |
| Styles de texte | 🟡 | Style caractère par caractère pendant l’édition ; applique les styles de texte nommés venant des `.fig`, des bibliothèques et des jetons de design, et en crée un à partir de la sélection ; pas d’interface pour modifier un style |
| Modes de redimensionnement du texte (auto, fixe, ajusté) | ✅   | Largeur automatique, Hauteur automatique et Fixe dans Disposition                                                                                                                                                                                       |
| Listes à puces et numérotées                             | ✅   | Listes à puces et numérotées imbriquées, avec espacement des listes et des paragraphes et marqueurs en retrait ; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd>                                                                                    |
| Liens dans le texte | ✅ | Ajoutez, modifiez ou retirez un lien web ou e-mail sur un texte entier ou une plage, depuis le panneau Typographie ou le menu du canevas ; les liens survivent aux allers-retours via `.fig`, le presse-papiers et HTML |
| Emoji et symboles                                        | ✅   | Les emoji en couleur s’affichent avec la police emoji du système, se modifient comme un seul caractère et survivent au `.fig` et au presse-papiers                                                                                                      |
| Fonctions OpenType                                       | 🟡   | Toutes les fonctions définies par un fichier s’affichent et font l’aller-retour ; le panneau ne bascule que les ligatures, les alternatives contextuelles et le crénage                                                                                 |
| Polices variables | ✅ | Les styles nommés sont dessinés avec leurs valeurs d’axes et la taille optique suit la taille de police, comme dans Figma ; la section Typographie règle n’importe quel axe, et la taille optique peut être fixée à la main |
| Texte CJK                                                | ✅   | Polices de repli CJK adaptées à la langue chargées avant le premier affichage, y compris le chinois traditionnel et les polices web découpées                                                                                                           |
| Texte RTL                                                | ✅   | Sens du texte Auto, LTR ou RTL avec mise en forme de l’arabe ; l’auto layout s’écoule de droite à gauche                                                                                                                                                |
| Polices d’icônes | ✅ | Material Symbols est dessiné à partir des polices variables de Google avec n’importe quels graisse, remplissage et grade ; le sélecteur d’icônes ajoute les jeux Iconify |

## Couleurs, dégradés et images

| Fonction                                        | État | Notes                                                                                                                            |
| --------------------------------- | ------ | ------------------------------------------------------------------------------------ |
| Sélecteur de couleur (HSV)                      | ✅   | Zone de couleur, curseurs de teinte et d’opacité, hexadécimal, et champs RGB, HSL, HSB et OkHCL                                  |
| Remplissages unis                               | ✅   | Couleur hexadécimale avec opacité                                                                                                |
| Dégradé linéaire                                | ✅   | Points du dégradé, poignées de transformation                                                                                    |
| Dégradé radial | ✅ | Rendu avec des shaders Skia |
| Dégradé angulaire                               | ✅   | Dégradé conique (sweep)                                                                                                          |
| Dégradé diamant                                 | ✅   | Dégradé diamant à quatre points                                                                                                  |
| Remplissages d’image                            | ✅   | Remplir, Ajuster, Recadrer et Mosaïque, avec échelle de la mosaïque et rotation de 90°                                           |
| Remplissages de motif                           | 🟡   | Les motifs Figma importés s’affichent et font l’aller-retour ; pas de sélecteur pour les créer ou les modifier                   |
| Modes de fusion                                 | ✅   | Modes de fusion des calques, des remplissages et des effets, avec transfert direct (pass-through) pour les groupes et les cadres |
| Ajouter des images et des vidéos                | 🟡   | Déposer ou coller du PNG, JPEG, GIF, WebP, AVIF et SVG sur le canevas ; pas de vidéo                                             |
| Réglage des propriétés d’image | ✅ | Exposition, contraste, saturation, température, teinte, hautes lumières et ombres |
| Recadrer une image | ✅ | **Recadrer l’image** dans le sélecteur de remplissage image recadre sur le canevas |
| Pipette                                         | ✅   | <kbd>I</kbd> ou le bouton du sélecteur de couleur ; prélève le canevas rendu avec une loupe des pixels sous le pointeur, <kbd>Alt</kbd> cible le contour |
| Modifier les couleurs d’une sélection mixte     | ✅   | Couleurs de la sélection change une couleur partout dans une sélection multiple                                                  |
| Modèles de couleur (RGB, HSL, HSB, hexadécimal) | ✅   | Champs hexadécimal, RGB, HSL, HSB et OkHCL avec avertissements de gamut                                                          |

## Effets et propriétés

| Fonction                                         | État | Notes                                                                                                                                               |
| ---------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------------------------- |
| Ombre portée | ✅ | Décalage, rayon de flou et couleur |
| Ombre intérieure                                 | ✅   | Effet d’ombre intérieure                                                                                                                            |
| Flou de calque                                   | ✅   | Flou gaussien sur le calque                                                                                                                         |
| Flou d’arrière-plan                              | ✅   | Floute le contenu derrière le calque                                                                                                                |
| Flou de premier plan                             | ✅   | Flou au premier plan                                                                                                                                |
| Épaisseur du contour                             | ✅   | Réglable dans le panneau Propriétés                                                                                                                 |
| Extrémités du contour (arrondie, carrée, flèche) | ✅   | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL`                                                                                       |
| Jointures du contour (onglet, biseau, arrondie)  | ✅   | Les trois types de jointures                                                                                                                        |
| Motifs de tirets                                 | ✅   | Motif de contour en tirets (trait et espace)                                                                                                        |
| Alignement du contour                            | ✅   | Intérieur, centre ou extérieur, avec un rendu par masquage conforme au comportement de Figma                                                        |
| Épaisseur de contour par côté | ✅ | Champs haut, droite, bas et gauche sous **Côtés du contour** |
| Rayon des coins                                  | ✅   | Rayon uniforme ou par coin avec bascule indépendante dans le panneau Propriétés ; poignées sur le canevas pour les rectangles, polygones et étoiles |
| Lissage des coins (style iOS)                    | ✅   | Curseur Lissage des coins dans Apparence ; les coins lissés s’affichent, prennent des tirets et font l’aller-retour comme dans Figma                |
| Plusieurs remplissages et contours par calque    | ✅   | Ajoutez, retirez, masquez et fusionnez autant de remplissages et de contours que vous voulez ; les contours acceptent dégradés et images            |

## Auto layout

| Fonction                                           | État | Notes                                                                                                            |
| --------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------- |
| Flux horizontal et vertical | ✅ | Disposition Flexbox |
| Activer l’auto layout (<kbd>⇧</kbd><kbd>A</kbd>)   | ✅   | Bascule sur un cadre ou enveloppe la sélection                                                                   |
| Espacement entre les enfants                       | ✅   | Réglable dans le panneau Propriétés                                                                              |
| Marges intérieures (uniformes et par côté)         | ✅   | Les quatre côtés indépendamment                                                                                  |
| Justification du contenu                           | ✅   | Début, centre, fin, espace entre ; l’espace autour n’existe que dans Pairdraw et Figma le lit comme espace entre |
| Alignement des éléments                            | ✅   | Début, centre, fin, étirement                                                                                    |
| Dimensions des enfants (fixe, remplir, ajuster)    | ✅   | Modes de dimensionnement propres à chaque enfant                                                                 |
| Retour à la ligne                                  | ✅   | Flex wrap pour une disposition sur plusieurs lignes                                                              |
| Flux de grille de l’auto layout | ✅ | Disposition en grille avec pistes de colonnes et de lignes, espacements et étendues |
| Flux combinés (imbriqués)                          | ✅   | Cadres en auto layout imbriqués avec des directions différentes                                                  |
| Réordonnancement par glissement dans l’auto layout | ✅   | Indicateur visuel d’insertion                                                                                    |
| Largeur et hauteur minimales et maximales          | ✅   | Largeur et hauteur minimales et maximales dans Disposition, liables à des variables numériques                   |

## Composants et design systems

| Fonction                                         | État | Notes                                                                                                                                                                                                                                    |
| ------------------------------------------ | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Créer des composants                             | ✅   | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> crée un composant à partir d’un cadre ou d’un groupe, ou enveloppe la sélection ; l’interface des propriétés de composant gère le texte, la visibilité, le remplacement d’instance et les variantes |
| Ensembles de composants                          | ✅   | **Créer un jeu de composants** combine des composants ; création de variantes clairsemées multidimensionnelles avec validation des doublons et variante par défaut en haut à gauche                                                      |
| Instances de composants                          | ✅   | Parcours et insertion des ressources, propriétés de composant et remplacements modifiables, changement de variante, synchronisation en direct et revue des mises à jour                                                                  |
| Variantes                                        | ✅   | Combinaisons clairsemées multidimensionnelles, création, changement de variante d’une instance, validation des doublons et repli sur la variante en haut à gauche                                                                        |
| Propriétés de composant                          | ✅   | Propriétés booléennes, texte, remplacement d’instance et emplacement ; exposition des instances imbriquées et réordonnancement depuis le panneau                                                                                         |
| Propagation des remplacements                    | ✅   | Les modifications du composant principal se propagent à toutes les instances ; les remplacements sont conservés                                                                                                                          |
| Variables (couleur, nombre, chaîne, booléen) | ✅ | Les quatre types dans l’éditeur de variables, avec alias, formules et valeurs par mode ; liables aux peintures, dimensions, espacements, typographie, visibilité et texte |
| Collections et modes de variables                | ✅   | Collections avec modes ; appliquer un mode, ou Auto, aux calques et aux pages depuis Apparence                                                                                                                                           |
| Styles (couleur, texte, effet, disposition) | 🟡 | Appliquez, détachez et créez des styles de remplissage, de contour, de texte, d’effet et de grille ; les styles venant des `.fig`, des bibliothèques et des jetons de design s’appliquent aussi ; pas d’interface pour modifier un style |
| Bibliothèques (publier, partager, mettre à jour) | ✅ | Révisions immuables, publication sélective, activation, revue des mises à jour par portée, réassociation et persistance dans le `.fig` |
| Envoyer les modifications au composant principal | ✅ | Applique les substitutions d’une instance à son composant principal et les retire de l’instance |
| Détacher une instance                            | ✅   | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> reconvertit l’instance en cadre                                                                                                                                                                     |
| Aller au composant principal                     | ✅   | Navigue jusqu’au composant source, y compris sur une autre page                                                                                                                                                                          |

## Prototypage

| Fonction                                            | État | Notes                                                                                                                                                                                      |
| ----------------------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Connexions de prototype                             | ✅   | La section Prototype ajoute des interactions ; le canevas dessine les connexions du calque sélectionné sous forme de flèches pointillées ; enregistrées comme réactions de prototype Figma |
| Déclencheurs (clic, survol, glissement, etc.)       | 🟡   | Au clic, Pendant le survol, Pendant l’appui, Entrée de la souris, Sortie de la souris et Après un délai ; pas de déclencheur de glissement ni de touche                                    |
| Actions (naviguer, superposition, défilement, etc.) | 🟡 | Naviguer vers, ouvrir une superposition, fermer la superposition, retour, changer pour, faire défiler jusqu’à, définir une variable, changer de mode et conditionnelle ; pas d’échange de superposition ni d’action de lien |
| Animations et transitions | 🟡 | Instantané, fondu et animation intelligente, avec préréglages d’accélération, courbe de Bézier et ressort personnalisés ; pas de déplacement, de poussée ni de glissement |
| Smart animate | 🟡 | Déplace la position, la taille, la rotation, l’opacité, le rayon des coins et les remplissages unis des calques correspondants, et fait un fondu pour le reste |
| Superpositions                                      | 🟡   | Ouvrir et fermer une superposition au-dessus du cadre ; toujours ajustée à la fenêtre, sans position                                                                                       |
| Défilement et débordement | ✅ | Le défilement du débordement se joue à la molette et au glissement ; les calques peuvent défiler avec leur parent, rester fixes ou coller |
| Composants interactifs                              | ✅   | Changer en entre variantes, défini une fois sur le composant principal ; Pendant le survol et Pendant l’appui reviennent en arrière                                                        |
| Parcours de prototype                               | 🔲   | Points de départ nommés                                                                                                                                                                    |
| Variables dans les prototypes | ✅ | Actions définir une variable, changer de mode et conditionnelle |
| Courbes d’accélération et animations à ressort | ✅ | Préréglages d’accélération, courbe de Bézier et ressort personnalisés |
| Présenter et lire des prototypes | 🟡 | L’Aperçu joue un prototype dans la fenêtre, avec plein écran et écran précédent et suivant ; pas de présentation à d’autres personnes |

## Importation et exportation

| Fonction                           | État | Notes                                                                                                                                                                        |
| ------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Importer un fichier `.fig`         | ✅   | Codec Kiwi complet : 605 définitions de schéma, environ 590 champs par `NodeChange`                                                                                          |
| Exporter un fichier `.fig` | ✅ | Encodage Kiwi + compression Zstd + génération de miniature ; `COMPONENT`/COMPONENT_SET convertis en `SYMBOL` pour l’aller-retour |
| Enregistrer / Enregistrer sous | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> ; boîtes de dialogue natives |
| Presse-papiers Figma (coller)      | ✅   | Décode le binaire Kiwi du presse-papiers de Figma                                                                                                                            |
| Presse-papiers Figma (copier)      | ✅   | Encode un binaire Kiwi lisible par Figma                                                                                                                                     |
| Importer un fichier Sketch         | 🔲   | Analyse des fichiers `.sketch`                                                                                                                                               |
| Export image, SVG et PDF | ✅ | PNG, JPG, WEBP, SVG, PDF avec les polices incorporées quand leurs fichiers peuvent l’être, et HTML |
| Historique des versions | 🔲 | Aucune version enregistrée |
| Copier des ressources entre outils | ✅ | Presse-papiers Figma (binaire Kiwi), Copier comme texte/SVG/PNG/JSX/HTML |

## API de plugins et scripts

| Fonction                                 | État | Notes                                                                                                         |
| ---------------------------------- | ------ | -------------------------------------------------------------------------------------- |
| Commande `eval` avec la Figma Plugin API | ✅ | `pairdraw eval` dans la CLI, sur des fichiers ; l’application n’exécute ni plugins ni scripts |

## Collaboration et Dev Mode

| Fonction                               | État | Notes                                                                                                                                                                                                                 |
| ------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Commentaires (épingler, fil, résoudre) | ✅   | L’outil Commentaire (<kbd>C</kbd>) épingle des fils aux calques, avec réponses, résolution et liste filtrable ; enregistrés dans le `.fig`                                                                            |
| Multijoueur en temps réel | 🔲 | Pas d’édition en direct à plusieurs |
| Chat de curseur                        | 🔲   | Bulles de discussion au niveau du curseur                                                                                                                                                                             |
| Branches et fusions                    | 🔲   | Branches de versions pour les fichiers de design                                                                                                                                                                      |
| Dev Mode (inspection) | 🟡 | **Code** dans le dock d’outils affiche la sélection en Design JSX, HTML, Vue ou React avec CSS ou Tailwind ; pas de mode d’inspection avec annotations de mesures |
| Code Connect                           | 🔲   | Relier les composants de design au code                                                                                                                                                                               |
| Extraits de code                       | 🟡   | Design JSX, HTML, Vue et React avec CSS ou Tailwind et valeurs tenant compte des tokens ; pas de Swift, Kotlin ni Compose                                                                                             |
| Export Tailwind CSS v4                 | ✅   | Export en HTML avec classes utilitaires Tailwind depuis le panneau Code, la CLI ou par programmation                                                                                                                  |
| Figma pour VS Code                     | 🔲   | Intégration sous forme d’extension d’éditeur                                                                                                                                                                          |
| Serveur MCP | ✅ | Intégré à l’application, en stdio et HTTP ; outils pour les documents, les calques, les variables, l’export, le navigateur et les services d’image |
| Outils CLI | ✅ | Commandes dont info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool et shell |

## Figma Draw

| Fonction                  | État | Notes                                             |
| ------------------ | ------ | ----------------------------------------- |
| Outils d’illustration     | 🔲   | Les outils de dessin spécialisés de Figma Draw    |
| Transformations de motifs | 🔲   | Créer des motifs répétés avec des transformations |
