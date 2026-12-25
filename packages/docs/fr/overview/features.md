# Fonctionnalités

## Fichiers Figma .fig

Pairdraw ouvre et enregistre directement les fichiers Figma natifs. L’import et l’export utilisent le même codec binaire Kiwi que Figma : 605 définitions de schéma et environ 590 champs par objet. Enregistrer : <kbd>⌘</kbd><kbd>S</kbd>. Enregistrer sous : <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copier et coller avec Figma :** sélectionnez des objets dans Figma, appuyez sur <kbd>⌘</kbd><kbd>C</kbd>, passez à Pairdraw puis utilisez <kbd>⌘</kbd><kbd>V</kbd>. Remplissages, contours, disposition automatique, texte, effets, rayons des coins et réseaux vectoriels sont conservés, dans les deux sens.

## Dessin et édition

- **Formes :** rectangle (<kbd>R</kbd>), ellipse (<kbd>O</kbd>), ligne (<kbd>L</kbd>), polygone et étoile.
- **Plume :** réseaux vectoriels (et non de simples tracés), courbes de Bézier avec poignées tangentes.
- **Crayon** (<kbd>⇧</kbd><kbd>P</kbd>) : traits à main levée lissés en courbes modifiables.
- **Texte :** édition directe sur la zone de travail avec prise en charge des IME ; double-cliquez pour passer en mode édition.
- **Texte enrichi :** gras (<kbd>⌘</kbd><kbd>B</kbd>), italique (<kbd>⌘</kbd><kbd>I</kbd>), souligné (<kbd>⌘</kbd><kbd>U</kbd>) et barré, caractère par caractère.
- **Disposition automatique :** Flexbox et CSS Grid via Yoga WASM, avec direction, espacement, marges internes, distribution, alignement, dimensionnement des enfants et pistes de grille. <kbd>⇧</kbd><kbd>A</kbd> l’active ou la désactive.
- **Composants :** création (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), ensembles de composants, instances avec substitutions, slots et synchronisation en direct.
- **Comportements et aperçu :** faites fonctionner des composants comme des contrôles Reka UI (interrupteur, curseur, onglets, champ de texte, accordéon…) et essayez-les en direct au-dessus de la zone de travail avec <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Composants](/fr/user-guide/components#behaviours-and-preview)).
- **Calques de script :** le contenu d’un calque est dessiné par un programme JavaScript enregistré dans le document. Les contrôles `@input` se lient à des variables ; un changement du code, des entrées ou de la taille relance l’exécution, et le résultat se convertit en calques ordinaires en une étape ([Calques de script](/user-guide/script-layers)).
- **Prototypes :** des interactions au clic, au survol, à l’appui, à l’entrée ou à la sortie de la souris ou après un délai mènent à un cadre, ouvrent ou ferment une superposition, reviennent en arrière, changent la variante d’un composant ou font défiler jusqu’à un calque, avec des cadres qui défilent ; elles se lisent sur la zone de travail avec une transition instantanée, en fondu ou en animation intelligente ([Lire un prototype](/user-guide/playing-a-prototype)).
- **Variables :** jetons de design organisés en collections et modes (Light/Dark), avec les types Color, Float, String et Boolean et des liaisons de variables.
- **Sections :** conteneurs d’organisation qui intègrent automatiquement les objets superposés et affichent leur titre dans une pastille.

## Disposition de l’éditeur

L’éditeur s’ouvre sur la zone de travail seule. Les outils se trouvent à gauche de la zone de travail, avec au-dessus le bouton du panneau des calques, et le zoom se trouve dans le coin inférieur droit. Le panneau de propriétés apparaît quand un calque est sélectionné et disparaît avec la sélection ; un panneau ouvert depuis son bouton reste ouvert. L’application démarre avec le thème sombre ; **Paramètres → Général → Thème** propose aussi Clair et Automatique.

- **Rechercher des calques :** <kbd>⌘</kbd><kbd>F</kbd> cherche les calques de la page affichée par leur nom, sélectionne celui que vous choisissez et l’amène dans la vue.
- **Bonus :** le bouton cadeau de la barre supérieure rassemble des points de départ : des systèmes de design à activer, des scripts placés comme calques de code et des shaders prêts à l’emploi.

## Panneau de propriétés

Les onglets Design et Code s’adaptent à la sélection, avec l’onglet Vérifier à côté :

- **Apparence :** opacité, rayon des coins (uniforme ou par coin) et visibilité.
- **Remplissage :** couleur unie, dégradé (linéaire, radial, angulaire, diamant, maillé) et image.
- **Contour :** couleur, épaisseur, alignement (intérieur, centré, extérieur), épaisseur par côté, extrémités, jointures et tirets.
- **Effets :** ombre portée, ombre intérieure, flou de calque, flou d’arrière-plan et flou de premier plan.
- **Typographie :** choix de police avec défilement virtuel et recherche, graisse, taille, alignement et boutons de style.
- **Disposition :** réglages de la disposition automatique lorsqu’elle est activée.
- **Export :** échelle, format (PNG, JPG, WEBP, SVG, PDF, HTML), qualité et aperçu en direct.
- **Code :** Design JSX, HTML et composants Vue et React pour la sélection, stylés en CSS ou avec Tailwind, avec édition bidirectionnelle en direct du Design JSX qui met à jour votre code à mesure que les calques changent ; l’élément situé sous le curseur met en évidence son calque sur la zone de travail, et les problèmes de design sont soulignés sur la propriété qui les cause.
- **Vérifier :** analyse de design en direct pour la page ou la sélection : contraste insuffisant, cibles tactiles trop petites, couleurs non liées, espacements hors échelle, vérifiée tant que l’onglet est ouvert, avec une liaison à une variable en un clic ([Checking Designs](/user-guide/checking-designs)).

## Rendu

Pairdraw utilise Skia via CanvasKit WASM, le même moteur graphique que Figma :

- dégradés linéaires, radiaux, angulaires et diamant ;
- remplissages d’image avec modes d’échelle et réglages (exposition, contraste, saturation, température, teinte, hautes lumières, ombres) ;
- effets avec cache par objet ;
- données d’arc (ellipses partielles, anneaux) ;
- exclusion des objets hors champ et réutilisation des peintures ;
- guides d’accrochage avec alignement tenant compte de la rotation ;
- règles avec badges de sélection ;
- surbrillance au survol qui suit la géométrie réelle.

## Annuler et rétablir

Toutes les opérations peuvent être annulées : création, suppression, déplacements, redimensionnements, changements de propriétés, changements de parent, changements de disposition et opérations sur les variables. Pairdraw utilise un modèle de commandes inverses. Raccourcis : <kbd>⌘</kbd><kbd>Z</kbd> et <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Documents multipages

Vous pouvez ajouter, supprimer et renommer des pages ; chacune conserve son propre état d’affichage. Double-cliquez sur une page pour la renommer sur place.

## Onglets multifichiers

Plusieurs documents peuvent être ouverts dans des onglets. <kbd>⌘</kbd><kbd>T</kbd> ouvre un nouvel onglet, <kbd>⌘</kbd><kbd>W</kbd> le ferme et <kbd>⌘</kbd><kbd>O</kbd> ouvre un fichier.

## Export

- **Images :** PNG, JPG et WEBP à une échelle réglable (0,5× à 4×), depuis le panneau, le menu contextuel ou avec <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG :** formes, texte avec plages de style, dégradés, effets et modes de fusion.
- **PDF :** un calque par page, ou **Fichier → Exporter les cadres en PDF…** pour les cadres de la page.
- **HTML :** une page ou un fragment avec du CSS simple ou des classes Tailwind.
- **React et JSX :** le code source d’un composant avec des classes Tailwind ou des styles en ligne, lu sans l’exécuter.
- **Tailwind JSX :** HTML avec classes utilitaires Tailwind v4, prêt pour React ou Vue.
- **Copier comme :** texte, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>) ou JSX depuis le menu contextuel.

CLI :

```sh
pairdraw export design.fig -f jsx --style tailwind
```

## Travailler avec votre agent de code

Pairdraw n’a pas de chat intégré. L’agent de code que vous utilisez déjà, comme Claude Code, Codex, Gemini, Cursor ou omp, dessine dans le document ouvert par le serveur MCP décrit plus bas. Chacune de ses modifications peut être annulée, et ses calques apparaissent sur le canevas à mesure qu’il les ajoute. Les agents apportent leur propre modèle et leur propre clé.

## Navigateur intégré

Les pages `http` et `https` s’ouvrent dans une fenêtre propre à l’application de bureau, qui ne partage rien avec l’éditeur, et peuvent être amenées sur la zone de travail : importez la page entière ou un élément choisi sous forme de calques, ou placez une capture de la vue, de la page ou d’un élément.

## Serveur MCP

Claude Code, Cursor, Windsurf et tout autre client MCP peuvent lire et modifier des fichiers `.fig` sans interface ou le document ouvert dans l’éditeur en cours d’exécution grâce à 142 outils. Deux transports sont disponibles : stdio et HTTP.

```sh
npm install -g @pairdraw/mcp
```

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "pairdraw-mcp"
    }
  }
}
```

Voir la [référence des outils MCP](/programmable/mcp-server) pour la liste complète.

## CLI

La CLI examine, exporte et analyse les fichiers `.fig` depuis le terminal :

```sh
pairdraw tree design.fig              # Arbre du document
pairdraw find design.fig --type TEXT  # Recherche
pairdraw export design.fig -f png     # Export
pairdraw analyze colors design.fig    # Analyse des couleurs
pairdraw analyze clusters design.fig  # Structures répétées
pairdraw eval design.fig -c "..."     # Figma Plugin API
```

Lorsque l’application de bureau est lancée, omettez le fichier pour piloter l’éditeur en direct via RPC :

```sh
pairdraw tree                     # Document ouvert
pairdraw export -f png            # Capture de la zone de travail
```

Toutes les commandes acceptent `--json`. Installation : `npm install -g @pairdraw/cli` ou `bun add -g @pairdraw/cli`.

## Suivre un agent

Chaque agent a son propre pointeur sur le canevas, avec sa couleur et son nom. Cliquez sur un agent pour suivre sa vue. Les documents restent sur votre ordinateur : pas de salles partagées ni de comptes.

## Bureau

Une app pour macOS 13 ou ultérieur, Windows 10 ou ultérieur et Linux avec WebKitGTK 2.40 ou ultérieur. Elle fonctionne hors ligne, enregistre automatiquement et utilise les menus du système. Tous les installateurs sont sur la [page de téléchargement](/fr/download).

## Extensions

Dans **Paramètres → Application → Extensions**, installez des manifestes d’extension ; la commande d’une extension s’exécute depuis la palette de commandes sur le document ouvert, après avoir demandé ce qu’elle peut faire. Une seule extension s’exécute à la fois et l’accès réseau est refusé ([Extensions](/user-guide/plugins)).

## Chargement de secours depuis Google Fonts

Si une police n’est pas disponible localement, Pairdraw la télécharge automatiquement depuis Google Fonts. Aucune installation manuelle n’est nécessaire pour ouvrir des fichiers `.fig` qui utilisent des polices inconnues.
