import "fake-indexeddb/auto";

import { afterEach, expect, test } from "bun:test";

import { effectScope } from "vue";

import { enabledSkills } from "@/app/ai/skills/library";
import { skillPreferences } from "@/app/ai/skills/preferences";
import { useSkillsSettings } from "@/app/ai/skills/settings/use";

const SKILL =
  "---\nname: grid\ndescription: Lay out pages on a grid.\n---\nSnap to 8.";

const scope = effectScope();
afterEach(() => {
  skillPreferences.value = {
    sources: {},
    skills: {},
    trustedFolders: {},
    pickedSources: {},
  };
});

function uploadedGrid() {
  return enabledSkills.value.find(
    (skill) => skill.source === "pairdraw" && skill.name === "grid",
  );
}

test("a skill uploaded again after it was switched off and deleted is on, as new uploads are", async () => {
  const skills = scope.run(() => useSkillsSettings());
  if (!skills) throw new Error("Missing scope");
  const file = () => new File([SKILL], "SKILL.md", { type: "text/markdown" });

  await skills.upload(file());
  const first = uploadedGrid();
  expect(first).toBeDefined();
  if (!first) return;

  skills.setSkillEnabled(first, false);
  await skills.remove(first);
  expect(uploadedGrid()).toBeUndefined();

  await skills.upload(file());
  expect(skills.uploadFailure.value).toBeNull();
  // Docs: "Uploads are on as soon as you add them".
  expect(uploadedGrid()).toBeDefined();
  scope.stop();
});
