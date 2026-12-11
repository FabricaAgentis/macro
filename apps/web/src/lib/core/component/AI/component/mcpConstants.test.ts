import { expect, it } from 'vitest';
import { CLI_COMMANDS, MACRO_MCP_CONFIG, MACRO_MCP_URL } from './mcpConstants';

const HANDBOOK_MCP_URL = 'https://handbook-mcp.constitor.ai/api/mcp';

it('points the connect modal at the Constitor handbook MCP as constitor', () => {
  expect(MACRO_MCP_URL).toBe(HANDBOOK_MCP_URL);
  expect(CLI_COMMANDS.map((item) => item.command)).toEqual([
    `claude mcp add --transport http constitor ${HANDBOOK_MCP_URL}`,
    `codex mcp add constitor --url ${HANDBOOK_MCP_URL}`,
  ]);
  expect(JSON.parse(MACRO_MCP_CONFIG)).toEqual({
    mcpServers: {
      constitor: {
        type: 'http',
        url: HANDBOOK_MCP_URL,
      },
    },
  });
});
