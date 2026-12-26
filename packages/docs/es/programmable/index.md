---
layout: doc
title: Automatización
description: Agentes de programación, CLI, renderizador JSX, servidor MCP y SDK de Vue.
---

# Automatización

Pairdraw trata los archivos de diseño como datos. Crear formas, modificar rellenos, gestionar el diseño automático y exportar recursos también se puede hacer desde la terminal, desde agentes de programación y desde código.

## La idea de fondo

Pairdraw no pretende ser solo una aplicación de diseño.

También quiere ser un kit de herramientas: algo que puedas integrar en otros productos, envolver con tu propia interfaz y usar para crear flujos de edición adaptados a tu propio dominio.

Por eso importa la superficie de automatización. La CLI, el renderizador JSX, el servidor MCP y el SDK te permiten construir sobre los mismos archivos de diseño que la aplicación.

## Agentes de programación

El agente de programación que ya usas, como Claude Code, Codex, Gemini o Cursor, dibuja en el documento que tienes abierto. Ves su puntero en el lienzo, lo sigues, respondes a sus preguntas y deshaces cualquier paso.

[Agentes de programación →](/programmable/coding-agents)

## SDK de Vue

Crea tus propios editores web con el SDK de Vue. El SDK expone el contexto del editor, la conexión con el lienzo, el estado de la selección, los modelos de comandos, composables para paneles de propiedades y primitivas sin estilos.

[SDK de Vue →](./sdk/)

## Renderizador JSX

Describe la interfaz como JSX, la misma sintaxis que los LLM ya conocen por React. Una sola llamada puede crear un árbol de componentes completo con marcos, texto, diseño automático, rellenos y trazos. Compacto, declarativo y fácil de comparar.

En sentido inverso, exporta cualquier selección de vuelta a JSX con clases de Tailwind, útil para entregarla a desarrollo o para devolver diseños a un LLM.

[Renderizador JSX →](./jsx-renderer)

## CLI

Examina, revisa con lint, exporta y analiza documentos de diseño sin abrir el editor. Enumera páginas, busca nodos, extrae tokens de diseño, detecta problemas de disposición o accesibilidad y renderiza a PNG, todo desde la terminal y con salida JSON legible por máquinas.

La CLI también llega a la aplicación en ejecución, así que puedes abrir, guardar y cambiar de documento, deshacer y modificar ajustes mientras la usas.

[Examinar archivos](./cli/inspecting) · [Exportar](./cli/exporting) · [Analizar diseños](./cli/analyzing) · [Scripting](./cli/scripting) · [Controlar la aplicación](/programmable/cli/app-control)

## Servidor MCP

Conecta Claude Code, Cursor, Windsurf o cualquier cliente compatible con MCP a Pairdraw. El servidor se ejecuta dentro de la aplicación y ofrece 40 herramientas para leer, crear y modificar diseños, por stdio o HTTP.

[Servidor MCP →](/programmable/mcp-server)

## ¿Por qué abierto?

Figma es una plataforma cerrada. Su servidor MCP solo ofrece por ahora una beta que escribe en el lienzo mediante `use_figma`; el acceso al navegador mediante CDP se eliminó en la versión 126. Los archivos de diseño viven en un formato propietario en los servidores de otro. El desarrollo de plugins exige un runtime propio con API limitadas.

Pairdraw es la alternativa: código abierto con licencia MIT, local, sin facturación por puesto ni por uso, funciona con cualquier cliente MCP y lee y escribe archivos `.fig` que son tuyos. Tus archivos de diseño son tuyos: examínalos, transfórmalos, procésalos en CI o dáselos a un LLM. Sin pedir permiso.
