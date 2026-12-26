---
layout: doc
title: Automatisation
description: Agents de code, CLI, moteur JSX, serveur MCP et le Vue SDK.
---

# Automatisation

Pairdraw traite les fichiers de design comme des données. Créer des formes, définir des remplissages, gérer l’auto-layout et exporter des ressources fonctionne aussi depuis le terminal, depuis des agents de code et depuis du code.

## L’idée d’ensemble

Pairdraw n’est pas seulement censé être une application de design.

C’est aussi une boîte à outils : quelque chose que vous pouvez intégrer dans d’autres produits, habiller de votre propre interface et utiliser pour construire des workflows d’édition adaptés à votre domaine.

C’est pourquoi les interfaces d’automatisation comptent. La CLI, le moteur JSX, le serveur MCP et le SDK permettent de travailler sur les mêmes fichiers de design que l’application.

## Agents de code

L’agent de code que vous utilisez déjà, comme Claude Code, Codex, Gemini ou Cursor, dessine dans le document que vous avez ouvert. Vous voyez son pointeur sur le canevas, vous le suivez, répondez à ses questions et pouvez annuler n’importe quelle étape.

[Agents de code →](/programmable/coding-agents)

## Vue SDK

Construisez vos propres éditeurs sur le web avec le Vue SDK. Le SDK expose le contexte de l’éditeur, le branchement du canevas, l’état de sélection, les modèles de commandes, les composables des panneaux de propriétés et des primitives headless.

[Vue SDK →](./sdk/)

## Moteur JSX

Décrivez une interface en JSX, la syntaxe que les LLM connaissent déjà grâce à React. Un seul appel peut créer un arbre complet de composants avec cadres, textes, auto-layout, remplissages et contours. Compact, déclaratif et comparable par diff.

Dans l’autre sens, exportez n’importe quelle sélection en JSX avec des classes Tailwind : utile pour la passation aux développeurs ou pour redonner des designs à un LLM.

[Moteur JSX →](./jsx-renderer)

## CLI

Examinez, contrôlez, exportez et analysez des documents de design sans ouvrir l’éditeur. Listez les pages, recherchez des objets, extrayez des design tokens, repérez les problèmes de disposition ou d’accessibilité et générez des PNG, le tout depuis le terminal avec une sortie JSON lisible par machine.

La CLI atteint aussi l’application en cours d’exécution : vous pouvez ouvrir, enregistrer et changer de document, annuler et modifier les réglages pendant que vous l’utilisez.

[Examiner des fichiers](./cli/inspecting) · [Exporter](./cli/exporting) · [Analyser des designs](./cli/analyzing) · [Scripting](./cli/scripting) · [Contrôler l’application](/programmable/cli/app-control)

## Serveur MCP

Connectez Claude Code, Cursor, Windsurf ou tout client compatible MCP à Pairdraw. Le serveur fonctionne dans l’application et propose 39 outils pour lire, créer et modifier des designs, en stdio ou HTTP.

[Serveur MCP →](/programmable/mcp-server)

## Pourquoi ouvert ?

Figma est une plateforme fermée. Son serveur MCP ne propose pour l’instant qu’une bêta qui écrit sur le canevas via `use_figma` ; l’accès au navigateur par CDP a été supprimé dans la version 126. Les fichiers de design vivent dans un format propriétaire, sur les serveurs de quelqu’un d’autre. Développer un plugin exige un environnement d’exécution spécifique aux API limitées.

Pairdraw est l’alternative : open source, sous licence MIT, local, sans facturation par siège ni à l’usage, compatible avec tout client MCP, et il lit et écrit des fichiers `.fig` qui vous appartiennent. Vos fichiers de design sont à vous : examinez-les, transformez-les, faites-les passer dans votre CI, donnez-les à un LLM. Aucune permission requise.
