# Fonctionnalités

## Fichiers Figma .fig

Ouvrez et enregistrez directement les fichiers Figma natifs. L’import et l’export utilisent le même codec binaire Kiwi que Figma. Enregistrer avec <kbd>⌘</kbd><kbd>S</kbd>, Enregistrer sous avec <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copier et coller avec Figma :** sélectionnez des objets dans Figma, <kbd>⌘</kbd><kbd>C</kbd>, passez à Pairdraw, <kbd>⌘</kbd><kbd>V</kbd>. Remplissages, contours, auto-layout, texte, effets, rayons des coins et réseaux vectoriels sont conservés. Cela fonctionne dans les deux sens.

## Dessin et édition

- **Formes :** rectangle (<kbd>R</kbd>), ellipse (<kbd>O</kbd>), ligne (<kbd>L</kbd>), polygone, étoile
- **Plume :** réseaux vectoriels (et non de simples tracés), courbes de Bézier avec poignées tangentes
- **Crayon** (<kbd>⇧</kbd><kbd>P</kbd>) : traits à main levée lissés en courbes modifiables
- **Texte :** édition directe sur le canevas avec prise en charge des IME ; double-cliquez pour passer en mode édition
- **Texte enrichi :** gras (<kbd>⌘</kbd><kbd>B</kbd>), italique (<kbd>⌘</kbd><kbd>I</kbd>), souligné (<kbd>⌘</kbd><kbd>U</kbd>) et barré, caractère par caractère
- **Auto-layout :** flexbox et CSS Grid avec direction, espacement, marges internes, distribution, alignement, dimensionnement des enfants et pistes de grille. <kbd>⇧</kbd><kbd>A</kbd> enveloppe dans un auto-layout, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> le retire
- **Composants :** création (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), ensembles de composants, instances avec substitutions, slots, synchronisation en direct
- **Comportements et aperçu :** faites fonctionner des composants comme des contrôles (interrupteur, curseur, onglets…) et essayez-les en Aperçu avec <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Composants](/fr/user-guide/components#behaviours-and-preview))
- **Prototypes :** des interactions au clic, au survol, à l’appui, à l’entrée ou à la sortie de la souris, ou après un délai, posées sur un calque, qui mènent à un cadre, ouvrent une superposition, changent la variante d’un composant, font défiler jusqu’à un calque ou définissent une variable, avec des cadres qui défilent et des transitions instantanées, en fondu ou en animation intelligente ([Lire un prototype](/user-guide/playing-a-prototype))
- **Variables :** jetons de design avec collections, modes (Light/Dark), types color/float/string/boolean et liaisons de variables
- **Sections :** conteneurs d’organisation qui adoptent automatiquement les enfants et affichent leur titre dans une pastille

## Disposition de l’éditeur

Le canevas remplit la fenêtre et tout le reste flotte au-dessus. Le panneau de gauche a les onglets Calques, Ressources, Variables et Agents ; le panneau de propriétés est à droite ; le dock d’outils, en bas, bascule entre Design, Prototype et Code ; le zoom se trouve dans le coin inférieur droit. Une barre près de la sélection rassemble ses actions les plus utilisées. L’application démarre avec le thème sombre ; **Paramètres → Apparence et langue → Thème** propose aussi le thème clair et celui du système.

- **Rechercher ou lancer :** <kbd>⌘</kbd><kbd>K</kbd> trouve les commandes, les calques et les notes au même endroit
- **Rechercher des calques :** <kbd>⌘</kbd><kbd>F</kbd> cherche les calques par leur nom

## Panneau de propriétés

Le panneau suit la sélection :

- **Apparence :** opacité, rayon des coins (uniforme ou par coin), visibilité
- **Remplissage :** uni, dégradé (linéaire, radial, angulaire, diamant), maillé, image
- **Contour :** couleur, épaisseur, alignement, épaisseurs par côté, extrémité, jointure, tirets
- **Effets :** ombre portée, ombre intérieure, flou de calque, flou d’arrière-plan, flou de premier plan
- **Typographie :** choix de police avec recherche, graisse, taille, alignement, boutons de style
- **Disposition :** réglages de l’auto-layout lorsqu’il est activé
- **Export :** échelle, format (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), qualité, aperçu
- **Code :** la sélection en HTML, JSX, Vue ou React, stylée en CSS ou avec Tailwind
- **Vérification du design :** contraste faible, cibles tactiles trop petites, couleurs non liées, espacements hors échelle, chacun avec sa propre correction ([Vérifier un design](/user-guide/checking-designs))

## Rendu

Skia natif :

- Remplissages dégradés (linéaire, radial, angulaire, diamant)
- Remplissages d’image avec modes d’échelle et réglages
- Données d’arc (ellipses partielles, anneaux)
- Repères d’accrochage
- Règles du canevas
- Surbrillance au survol qui suit la géométrie réelle

## Annuler et rétablir

Toutes les opérations peuvent être annulées : création, suppression, déplacements, redimensionnements, changements de propriétés, changements de parent, changements de disposition, opérations sur les variables. <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Documents multipages

Ajoutez, supprimez et renommez des pages. Chaque page a son propre état d’affichage. Double-cliquez pour renommer sur place.

## Onglets multifichiers

Ouvrez plusieurs documents dans des onglets. <kbd>⌘</kbd><kbd>T</kbd> nouvel onglet, <kbd>⌘</kbd><kbd>W</kbd> fermer, <kbd>⌘</kbd><kbd>O</kbd> ouvrir un fichier.

## Export

- **Image :** PNG, JPG, WEBP à l’échelle choisie (0,5× à 4×). Depuis le panneau, le menu contextuel ou avec <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>
- **SVG :** formes, texte avec plages de style, dégradés, effets, modes de fusion
- **PDF :** un calque par page, ou **Fichier → Exporter les cadres en PDF…** pour les cadres de la page
- **HTML :** un calque ou une page avec du CSS simple ou des classes Tailwind
- **React et JSX :** le code de la sélection, avec des classes CSS ou Tailwind
- **Copier comme :** texte, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX ou HTML

CLI : `pairdraw export design.fig -f jsx --style tailwind`

## Travailler avec votre agent de code

Pairdraw n’a pas de chat intégré. L’agent de code que vous utilisez déjà, comme Claude Code, Codex, Gemini, Cursor ou omp, dessine dans le document ouvert par le serveur MCP décrit plus bas. Ses modifications peuvent être annulées, et ses calques apparaissent sur le canevas à mesure qu’il les ajoute. Les agents apportent leur propre modèle et leur propre clé.

## Navigateur intégré

Ouvrez des pages web dans leur propre fenêtre et amenez-les sur le canevas : importez la page entière ou un élément choisi sous forme de calques, ou placez une capture de la vue, de la page ou d’un élément.

## Serveur MCP

Connectez Claude Code, Codex, Cursor ou tout client MCP aux documents ouverts dans l’application. Il propose 40 outils, en stdio et HTTP.

Le serveur est livré avec l’application. Activez votre client dans **Settings → AI assistants**, ou écrivez l’entrée vous-même avec le [chemin complet du programme](/programmable/mcp-server#program) :

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Voir la [référence des outils MCP](/programmable/mcp-server) pour la liste complète.

## CLI

Examinez, exportez et analysez des fichiers `.fig` depuis le terminal :

```sh
pairdraw tree design.fig              # Arbre des nœuds
pairdraw find design.fig --type TEXT  # Recherche
pairdraw export design.fig -f png     # Rendu
pairdraw analyze colors design.fig    # Audit des couleurs
pairdraw analyze clusters design.fig  # Motifs répétés
```

`pairdraw documents`, `undo`, `redo` et `settings` agissent sur l’application en cours d’exécution ([Contrôler l’application](/programmable/cli/app-control)). Voir la [référence CLI](/reference/cli).

## Suivre un agent

Chaque agent a son propre pointeur sur le canevas, avec sa couleur et son nom. Choisissez **Suivre** pour que la vue se déplace avec lui. Les documents restent sur votre ordinateur : pas de salles partagées ni de comptes.

## Bureau

Une application pour macOS 13 ou ultérieur, Windows 10 ou ultérieur et Linux ([configuration requise](/fr/getting-started#system-requirements)). Elle fonctionne hors ligne, enregistre automatiquement et utilise les menus du système sous macOS et Windows. Tous les installateurs sont sur la [page de téléchargement](/fr/download).

## Polices en ligne

Lorsqu’une police utilisée par un document n’est pas installée, Pairdraw la télécharge depuis les services de polices en ligne laissés activés dans **Paramètres → Polices**, dont Google Fonts.
