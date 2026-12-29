//! `guides.ts`: canvas guides on pages and frames, with their undo.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    CanvasGuide, CanvasGuideAxis, Field, JsString, NodeField, Shared, Slot, SourceMetadata,
};

use super::Act as E5Act;
use crate::{Act, Editor, R, kind, patch};

fn run(act: E5Act) -> Program<Act> {
    Program::Run(Act::E5(act))
}

type Sources = Vec<(JsString, Shared<SourceMetadata>)>;

impl Editor {
    /// `owner(ctx, ownerId)`: a page, frame or component, with its guides.
    fn guide_owner(g: &Graph, id: &JsString) -> Option<Vec<CanvasGuide>> {
        let node = g.node(id)?;
        matches!(kind(node), "CANVAS" | "FRAME" | "COMPONENT")
            .then(|| node.guides.value().cloned().unwrap_or_default())
    }

    /// `replaceGuides(ctx, ownerId, guides)` (guides.ts:14).
    pub(super) fn replace_guides(
        &mut self,
        g: &mut Graph,
        owner: &JsString,
        guides: &[CanvasGuide],
    ) -> R<()> {
        if g.node(owner).is_none() {
            return Ok(());
        }
        g.update_node(
            owner,
            patch(vec![NodeField::Guides(Slot::Value(guides.to_vec()))]),
        )?;
        g.add_source_marks(owner, &["guides".to_owned()])?;
        self.request_render();
        Ok(())
    }

    /// `captureSources(graph, ids)`.
    fn capture_sources(g: &Graph, ids: &[&JsString]) -> Sources {
        ids.iter()
            .filter_map(|id| {
                let source = g.node(id)?.source.value()?.clone();
                Some(((*id).clone(), source))
            })
            .collect()
    }

    /// `restoreSources(graph, sources)`: the marks put back without touching values.
    pub(super) fn restore_sources(g: &mut Graph, sources: &Sources) -> R<()> {
        g.preserve_source_metadata_during(|g| {
            for (id, source) in sources {
                g.restore_node_properties(
                    id,
                    patch(vec![NodeField::Source(Slot::Value(source.clone()))]),
                    &[],
                )?;
            }
            Ok(())
        })
    }

    /// `commitGuides(ctx, ownerId, label, before, after)` (guides.ts:30).
    fn commit_guides(
        &mut self,
        g: &mut Graph,
        owner: &JsString,
        label: &str,
        before: Vec<CanvasGuide>,
        after: Vec<CanvasGuide>,
    ) -> R<()> {
        let sources_before = Self::capture_sources(g, &[owner]);
        self.replace_guides(g, owner, &after)?;
        let sources_after = Self::capture_sources(g, &[owner]);
        let forward = Program::Seq(vec![
            run(E5Act::Guides(owner.clone(), Rc::new(after))),
            run(E5Act::Sources(Rc::new(sources_after))),
        ]);
        let inverse = Program::Seq(vec![
            run(E5Act::Guides(owner.clone(), Rc::new(before))),
            run(E5Act::Sources(Rc::new(sources_before))),
        ]);
        self.push(g, &JsString::from(label), forward, inverse);
        Ok(())
    }

    /// `newGuideId()`: `guide:` and the driver's counted UUID.
    fn new_guide_id(&mut self) -> JsString {
        self.e5.uuids += 1;
        let id = scene_graph::scene::uuid::random_uuid()
            .unwrap_or_else(|| format!("00000000-0000-4000-8000-{:012}", self.e5.uuids));
        JsString::from(format!("guide:{id}").as_str())
    }

    /// `addGuide(ownerId, axis, position)`.
    pub fn add_guide(
        &mut self,
        g: &mut Graph,
        owner: &JsString,
        axis: &str,
        position: f64,
    ) -> R<Option<JsString>> {
        let Some(before) = Self::guide_owner(g, owner) else {
            return Ok(None);
        };
        if !position.is_finite() {
            return Ok(None);
        }
        let id = self.new_guide_id();
        let guide = CanvasGuide {
            axis: if axis == "x" {
                CanvasGuideAxis::X
            } else {
                CanvasGuideAxis::Y
            },
            fig_guid: Field::Absent,
            id: id.clone(),
            position,
        };
        let mut after = before.clone();
        after.push(guide);
        self.commit_guides(g, owner, "Add guide", before, after)?;
        Ok(Some(id))
    }

    /// `moveGuide(ownerId, guideId, position)`.
    pub fn move_guide(
        &mut self,
        g: &mut Graph,
        owner: &JsString,
        guide: &JsString,
        position: f64,
    ) -> R<bool> {
        let Some(before) = Self::guide_owner(g, owner) else {
            return Ok(false);
        };
        if !position.is_finite() {
            return Ok(false);
        }
        let Some(index) = before.iter().position(|c| c.id == *guide) else {
            return Ok(false);
        };
        if before[index].position == position {
            return Ok(false);
        }
        let mut after = before.clone();
        after[index].position = position;
        self.commit_guides(g, owner, "Move guide", before, after)?;
        Ok(true)
    }

    /// `removeGuide(ownerId, guideId)`.
    pub fn remove_guide(&mut self, g: &mut Graph, owner: &JsString, guide: &JsString) -> R<bool> {
        let Some(before) = Self::guide_owner(g, owner) else {
            return Ok(false);
        };
        let after: Vec<CanvasGuide> = before.iter().filter(|c| c.id != *guide).cloned().collect();
        if after.len() == before.len() {
            return Ok(false);
        }
        self.replace_guides(g, owner, &after)?;
        self.push(
            g,
            &JsString::from("Remove guide"),
            run(E5Act::Guides(owner.clone(), Rc::new(after))),
            run(E5Act::Guides(owner.clone(), Rc::new(before))),
        );
        Ok(true)
    }

    /// `transferGuide(fromOwnerId, toOwnerId, guideId, position)`.
    pub fn transfer_guide(
        &mut self,
        g: &mut Graph,
        from: &JsString,
        to: &JsString,
        guide: &JsString,
        position: f64,
    ) -> R<bool> {
        let (Some(from_before), Some(to_before)) =
            (Self::guide_owner(g, from), Self::guide_owner(g, to))
        else {
            return Ok(false);
        };
        let Some(found) = from_before.iter().find(|c| c.id == *guide).cloned() else {
            return Ok(false);
        };
        if !position.is_finite() {
            return Ok(false);
        }
        let from_after: Vec<CanvasGuide> = from_before
            .iter()
            .filter(|c| c.id != *guide)
            .cloned()
            .collect();
        let mut to_after = to_before.clone();
        to_after.push(CanvasGuide { position, ..found });
        self.replace_guides(g, from, &from_after)?;
        self.replace_guides(g, to, &to_after)?;
        let apply = |a: Vec<CanvasGuide>, b: Vec<CanvasGuide>| {
            Program::Seq(vec![
                run(E5Act::Guides(from.clone(), Rc::new(a))),
                run(E5Act::Guides(to.clone(), Rc::new(b))),
            ])
        };
        self.push(
            g,
            &JsString::from("Move guide to frame"),
            apply(from_after, to_after),
            apply(from_before, to_before),
        );
        Ok(true)
    }
}
