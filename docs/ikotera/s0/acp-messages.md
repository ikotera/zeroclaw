# 方式 A（ACP）の実メッセージ記録

`@agentclientprotocol/claude-agent-acp` 0.114.0、公式 `claude` 2.1.311（`CLAUDE_CODE_EXECUTABLE` で指定）、モデル haiku。stdio の改行区切り JSON-RPC。セッション ID・メッセージ ID・ツール呼び出し ID は `<uuid>`・`<id>` に伏せ、長い値は省略している。

## 1. initialize

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "initialize",
  "params": {
    "protocolVersion": 1,
    "clientCapabilities": {
      "fs": {
        "readTextFile": false,
        "writeTextFile": false
      },
      "terminal": false
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "protocolVersion": 1,
    "agentCapabilities": {
      "_meta": {
        "claudeCode": {
          "promptQueueing": true
        },
        "authStatus": {}
      },
      "promptCapabilities": {
        "image": true,
        "embeddedContext": true
      },
      "mcpCapabilities": {
        "http": true,
        "sse": true,
        "acp": true
      },
      "auth": {
        "logout": {},
        "status": {}
      },
      "providers": {},
      "loadSession": true,
      "sessionCapabilities": {
        "additionalDirectories": {},
        "close": {},
        "delete": {},
        "fork": {},
        "list": {},
        "options": {},
        "resume": {},
        "status": {},
        "systemPrompt": {
          "mode": {
            "override": {}
          }
        },
        "title": {}
      }
    },
    "agentInfo": {
      "name": "@agentclientprotocol/claude-agent-acp",
      "title": "Claude Agent",
      "version": "0.114.0"
    },
    "authMethods": [],
    "_meta": {
      "sessionRead": {
        "supported": true
      },
      "steering": {
        "supported": true
      }
    }
  }
}
```


## 2. session/new（組み込みの道具の無効化・設定源の遮断・システムプロンプトの置き換え・MCP サーバー）

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "session/new",
  "params": {
    "cwd": "<scratch>/cwd-a",
    "mcpServers": [],
    "_meta": {
      "claudeCode": {
        "options": {
          "model": "haiku",
          "settings": {
            "remoteControlAtStartup": false
          },
          "extraArgs": {
            "no-session-persistence": null
          },
          "settingsDelivery": "argv",
          "mcpServersDelivery": "argv",
          "tools": [],
          "settingSources": []
        }
      }
    },
    "systemPrompt": {
      "mode": "override",
      "content": [
        {
          "type": "text",
          "text": "You are a terse assistant."
        }
      ]
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "sessionId": "<uuid>",
    "modes": {
      "currentModeId": "auto",
      "availableModes": [
        {
          "id": "default",
          "name": "Manual",
          "description": "Always ask before making changes"
        },
        {
          "id": "acceptEdits",
          "name": "Accept edits",
          "description": "Automatically accept all file edits"
        },
        {
          "id": "plan",
          "name": "Plan",
          "description": "Create a plan before making changes"
        },
        {
          "id": "auto",
          "name": "Auto",
          "description": "Claude handles permission decisions"
        },
        {
          "id": "bypassPermissions",
          "name": "Bypass permissions",
          "description": "Accepts all permissions"
        }
      ]
    },
    "configOptions": [
      {
        "id": "model",
        "name": "Model",
        "description": "AI model to use",
        "category": "model",
        "type": "select",
        "currentValue": "default",
        "options": [
          {
            "value": "default",
            "name": "Default (recommended)",
            "description": "Fable 5.2"
          },
          {
            "value": "opus",
            "name": "Opus 5.5",
            "description": "For complex work and everyday tasks"
          },
          {
            "value": "claude-fable-5-2",
            "name": "Fable 5.2",
            "description": "For your toughest challenges"
          },
          {
            "value": "sonnet",
            "name": "Sonnet 5.5",
            "description": "Most efficient for simpler tasks"
          },
          {
            "value": "haiku",
            "name": "Haiku 5.5",
            "description": "Fastest for quick answers"
          },
          "…(他 9 件省略)"
        ]
      },
      {
        "id": "effort",
        "name": "Effort",
        "description": "Available effort levels for this model",
        "category": "thought_level",
        "type": "select",
        "currentValue": "default",
        "options": [
          {
            "value": "default",
            "name": "Default"
          },
          {
            "value": "low",
            "name": "Low"
          },
          {
            "value": "medium",
            "name": "Medium"
          },
          {
            "value": "high",
            "name": "High"
          },
          {
            "value": "xhigh",
            "name": "Xhigh"
          },
          {
            "value": "max",
            "name": "Max"
          }
        ]
      },
      {
        "id": "mode",
        "name": "Mode",
        "description": "Session permission mode",
        "category": "mode",
        "type": "select",
        "currentValue": "auto",
        "options": [
          {
            "value": "default",
            "name": "Manual",
            "description": "Always ask before making changes"
          },
          {
            "value": "acceptEdits",
            "name": "Accept edits",
            "description": "Automatically accept all file edits"
          },
          {
            "value": "plan",
            "name": "Plan",
            "description": "Create a plan before making changes"
          },
          {
            "value": "auto",
            "name": "Auto",
            "description": "Claude handles permission decisions"
          },
          {
            "value": "bypassPermissions",
            "name": "Bypass permissions",
            "description": "Accepts all permissions"
          }
        ]
      }
    ]
  }
}
```


## 3. session/prompt と結果（usage 付き）

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "session/prompt",
  "params": {
    "sessionId": "<uuid>",
    "prompt": [
      {
        "type": "text",
        "text": "Reply with exactly: PONG"
      }
    ]
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "result": {
    "stopReason": "end_turn",
    "usage": {
      "inputTokens": 2,
      "outputTokens": 5,
      "cachedReadTokens": 0,
      "cachedWriteTokens": 573,
      "totalTokens": 580
    },
    "_meta": {
      "quota": {
        "token_count": {
          "totalTokens": 580,
          "inputTokens": 2,
          "cachedInputTokens": 0,
          "cachedWriteTokens": 573,
          "outputTokens": 5,
          "reasoningOutputTokens": 0
        },
        "model_usage": [
          {
            "model": "claude-haiku-5-5",
            "token_count": {
              "totalTokens": 1770,
              "inputTokens": 1177,
              "cachedInputTokens": 0,
              "cachedWriteTokens": 573,
              "outputTokens": 20,
              "reasoningOutputTokens": 0
            }
          }
        ]
      }
    }
  }
}
```

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "method": "session/prompt",
  "params": {
    "sessionId": "<uuid>",
    "prompt": [
      {
        "type": "text",
        "text": "Reply with exactly: PONG2"
      }
    ]
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "result": {
    "stopReason": "end_turn",
    "usage": {
      "inputTokens": 2,
      "outputTokens": 6,
      "cachedReadTokens": 50843,
      "cachedWriteTokens": 1612,
      "totalTokens": 52463
    },
    "_meta": {
      "quota": {
        "token_count": {
          "totalTokens": 52463,
          "inputTokens": 2,
          "cachedInputTokens": 50843,
          "cachedWriteTokens": 1612,
          "outputTokens": 6,
          "reasoningOutputTokens": 0
        },
        "model_usage": [
          {
            "model": "claude-haiku-5-5",
            "token_count": {
              "totalTokens": 52463,
              "inputTokens": 2,
              "cachedInputTokens": 50843,
              "cachedWriteTokens": 1612,
              "outputTokens": 6,
              "reasoningOutputTokens": 0
            }
          }
        ]
      }
    }
  }
}
```


## 4. session/update の種類（各1件）

`available_commands_update`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "sessionUpdate": "available_commands_update",
      "availableCommands": [
        {
          "name": "design",
          "description": "Grant or revoke Claude agent access to your Design projects",
          "input": {
            "hint": "consent | revoke"
          }
        },
        {
          "name": "design-sync",
          "description": "Push a React design system to claude.ai/design. This runs a converter that bundles the real component code (from Storybook or a bare package) and uploads it. Use when the user runs /design-sync or says \"sync my design system to Claude Design\".",
          "input": {
            "hint": "[<project hint, e.g. \"Acme DS\">]"
          }
        },
        {
          "name": "dataviz",
          "description": "Use this skill whenever you are about to create ANY chart, graph, plot, dashboard, or data visualization, in ANY output medium — an HTML or React artifact, inline SVG, plotting code in any library (matplotlib, plotly, d3, Recharts, …), an image/PNG you will render and upload, or a chart shared into Slack. Read it BEFORE writing the first line of chart code, choosing chart colors, building a stat t…(省略)",
          "input": null
        },
        {
          "name": "update-config",
          "description": "Use this skill to configure the Claude Code harness via settings.json. Automated behaviors (\"from now on when X\", \"each time X\", \"whenever X\", \"before/after X\") require hooks configured in settings.json - the harness executes these, not Claude, so memory/preferences cannot fulfill them. Also use for: permissions (\"allow X\", \"add permission\", \"move permission to\"), env vars (\"set X=Y\"), hook troubl…(省略)",
          "input": null
        },
        {
          "name": "verify",
          "description": "Verify that a code change actually does what it's supposed to by exercising it end-to-end and observing behavior — drive the affected flow, not just tests or typecheck. Run before committing nontrivial changes; bootstraps this repo's project verify skill if none exists yet. Don't invoke it on a diff that only touches tests, docs, or other code with no runtime surface to drive (a change to product …(省略)",
          "input": null
        },
        "…(他 49 件省略)"
      ]
    }
  }
}
```

`session_info_update`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "sessionUpdate": "session_info_update",
      "title": "Pong reply test",
      "updatedAt": "2026-12-03T08:58:45.884Z"
    }
  }
}
```

`usage_update`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "sessionUpdate": "usage_update",
      "used": 580,
      "size": 1000000,
      "_meta": {
        "_claude/rateLimit": {
          "status": "allowed",
          "resetsAt": 1796296800,
          "rateLimitType": "five_hour",
          "overageStatus": "rejected",
          "overageDisabledReason": "org_level_disabled",
          "isUsingOverage": false,
          "unifiedWindows": {
            "five_hour": {
              "utilization": 0.08,
              "resetsAt": 1796296800,
              "status": "allowed"
            },
            "seven_day": {
              "utilization": 0.03,
              "resetsAt": 1796821200,
              "status": "allowed"
            }
          }
        },
        "_claude/model": "claude-haiku-5-5"
      }
    }
  }
}
```

`agent_message_chunk`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "sessionUpdate": "agent_message_chunk",
      "content": {
        "type": "text",
        "text": "PONG"
      },
      "messageId": "msg_<id>"
    }
  }
}
```


## 5. 権限要求（組み込みの Bash 有効・default モード）と拒否の応答

`<-`
```json
{
  "jsonrpc": "2.0",
  "id": 0,
  "method": "session/request_permission",
  "params": {
    "toolCall": {
      "toolCallId": "toolu_<id>",
      "name": "Bash",
      "status": "pending",
      "rawInput": {
        "command": "touch zc_marker.txt && echo \"exit=$?\"",
        "description": "Create zc_marker.txt in current directory"
      },
      "title": "touch zc_marker.txt && echo \"exit=$?\"",
      "kind": "execute",
      "content": [
        {
          "type": "content",
          "content": {
            "type": "text",
            "text": "Create zc_marker.txt in current directory"
          }
        }
      ]
    },
    "options": [
      {
        "optionId": "allow-once",
        "name": "Yes",
        "kind": "allow_once"
      },
      {
        "optionId": "allow-with-updates",
        "name": "Yes, and don't ask again for touch zc_marker.txt and echo \"exit=$?\" commands",
        "kind": "allow_always"
      },
      {
        "optionId": "reject",
        "name": "No",
        "kind": "reject_once"
      }
    ],
    "sessionId": "<uuid>"
  }
}
```

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 0,
  "result": {
    "outcome": {
      "outcome": "selected",
      "optionId": "reject"
    }
  }
}
```


## 5a. session/set_mode

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "session/set_mode",
  "params": {
    "sessionId": "<uuid>",
    "modeId": "default"
  }
}
```


## 6. MCP サーバーを渡したときの session/new と道具呼び出しの通知

`->`
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "session/new",
  "params": {
    "cwd": "<scratch>/cwd-a",
    "mcpServers": [
      {
        "name": "zcfake",
        "command": "python3",
        "args": [
          "-I",
          "<scratch>/zc_mcp_server.py"
        ],
        "env": []
      }
    ],
    "_meta": {
      "claudeCode": {
        "options": {
          "model": "haiku",
          "settings": {
            "remoteControlAtStartup": false
          },
          "extraArgs": {
            "no-session-persistence": null
          },
          "settingsDelivery": "argv",
          "mcpServersDelivery": "argv",
          "tools": [],
          "settingSources": [],
          "strictMcpConfig": true
        }
      }
    },
    "systemPrompt": {
      "mode": "override",
      "content": [
        {
          "type": "text",
          "text": "You are a terse assistant."
        }
      ]
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "_meta": {
        "claudeCode": {
          "toolName": "mcp__zcfake__zc_word_count"
        }
      },
      "toolCallId": "toolu_<id>",
      "sessionUpdate": "tool_call",
      "name": "mcp__zcfake__zc_word_count",
      "rawInput": {},
      "status": "pending",
      "title": "zcfake: zc_word_count",
      "kind": "other",
      "content": []
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "_meta": {
        "claudeCode": {
          "toolName": "mcp__zcfake__zc_word_count"
        }
      },
      "toolCallId": "toolu_<id>",
      "sessionUpdate": "tool_call_update",
      "rawInput": {
        "text": "a b c d"
      }
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "_meta": {
        "claudeCode": {
          "toolResponse": [
            {
              "type": "text",
              "text": "WORDS=4"
            }
          ],
          "toolName": "mcp__zcfake__zc_word_count"
        }
      },
      "toolCallId": "toolu_<id>",
      "sessionUpdate": "tool_call_update"
    }
  }
}
```

`<-`
```json
{
  "jsonrpc": "2.0",
  "method": "session/update",
  "params": {
    "sessionId": "<uuid>",
    "update": {
      "_meta": {
        "claudeCode": {
          "toolName": "mcp__zcfake__zc_word_count"
        }
      },
      "toolCallId": "toolu_<id>",
      "sessionUpdate": "tool_call_update",
      "status": "completed",
      "rawOutput": [
        {
          "type": "text",
          "text": "WORDS=4"
        }
      ],
      "content": [
        {
          "type": "content",
          "content": {
            "type": "text",
            "text": "WORDS=4"
          }
        }
      ]
    }
  }
}
```


## 7. 文章内 XML 方式（ZeroClaw の `## Tool Use Protocol` を system prompt に置換で渡す）

応答の文章（チャンクを連結）:
```
<t
----
ool_call>
{"name
----
": "word_count", "ar
----
guments": {"text": "
----
the quick brown fox j
----
umps"}}
</t
----
ool_call>
----
<
----
tool_call>
{"
----
name": "shell", "ar
----
guments": {"command": "
----
echo hi"}}
----

</tool_call>
```
