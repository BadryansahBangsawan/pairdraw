import { expect, test } from "bun:test";

import { effectScope, ref } from "vue";

import {
  createMCPConnectionDraft,
  mcpConnectionSettings,
  type MCPConnection,
} from "@/app/integrations/mcp";
import {
  useMCPConnectionSettings,
  type MCPConnectionServices,
} from "@/app/integrations/mcp/settings/use";

const files: MCPConnection = {
  id: "mcp-files",
  name: "Files",
  enabled: true,
  transport: {
    type: "stdio",
    command: "npx",
    args: ["server"],
    envNames: ["API_KEY"],
  },
  authentication: { type: "none" },
};

test("a variables box holding only a comment keeps the saved variables", async () => {
  const previous = mcpConnectionSettings.value.connections;
  mcpConnectionSettings.value.connections = [structuredClone(files)];
  const written: Record<string, string>[] = [];
  const options: unknown[] = [];
  const services: Partial<MCPConnectionServices> = {
    status: async () => "missing",
    envStatus: async () => "configured",
    setCredential: async () => undefined,
    save: (draft, saveOptions = {}) => {
      options.push(saveOptions);
      return { ...files, id: draft.id ?? files.id };
    },
    setEnv: async (_id, env) => {
      written.push(env);
    },
    signOut: async () => undefined,
  };
  const scope = effectScope();
  try {
    const state = scope.run(() =>
      useMCPConnectionSettings(
        ref(createMCPConnectionDraft(files)),
        ref(""),
        ref({ bearerTokenRequired: "Required" }),
        services,
      ),
    );
    if (!state) throw new Error("Missing scope");
    expect(await state.startEdit(files.id)).toBe(true);
    // The person notes something in the box but types no NAME=value line.
    state.envDraft.value = "# rotate the key next month";
    expect(await state.save()).toBe("saved");
    // Nothing was typed to replace API_KEY, so its saved value and name must stay.
    expect(written).toEqual([]);
    expect(options).not.toContainEqual({ envNames: [] });
  } finally {
    scope.stop();
    mcpConnectionSettings.value.connections = previous;
  }
});
