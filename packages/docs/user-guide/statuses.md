---
title: Statuses
description: Give layers a status, and shape the workflow a document's statuses follow.
---

# Statuses

A status is a named state a layer can carry, shown as a coloured mark in the Design panel's **Status** section.
Select a layer (or several) and choose a status; a mixed selection shows **Mixed**, and a status hidden by an
enclosing layer says so.

## Edit the workflow

Open **Edit statuses…** from the Status section. The dialog lists the document's statuses with their names and
colours; add, rename, recolour, and remove them there. A preset starts a useful set:

- **Figma handoff**, **Simple**, and **Design review**.

A status has a Figma counterpart where one exists (for example **Ready for dev** shows in Figma as its
handoff status); the dialog names that mapping when it edits a status. Removing a status that is in use asks
where its layers move first; **No status** is one of the choices.

Statuses are saved in the document — in `.fig` and in `.pen` — so a handoff keeps its workflow. **Apply** commits the draft as one undo step; closing
the dialog with unsaved changes offers **Discard** first.
