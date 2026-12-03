# 方式 B（`claude -p` の stream-json 双方向モード）の実メッセージ記録

公式 `claude` 2.1.311、モデル haiku。起動コマンド（`--system-prompt` の本文と `--mcp-config` は場面ごとに変える）:

```
claude -p --input-format stream-json --output-format stream-json --verbose \
  --model haiku --tools "" --strict-mcp-config --setting-sources "" \
  --permission-mode dontAsk --system-prompt "You are a terse assistant."
```

作業フォルダは専用の空フォルダ、環境変数は PATH・HOME・USER・TMPDIR・LANG・SHELL のみ。セッション ID 等は伏せ字、init の一覧系（slash_commands・skills・capabilities・agents・plugins）は省略している。

## 1. 入力（stdin）と init・応答・result（1ターン目）

`->`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": "Reply with exactly: PONG"
  }
}
```

`<-`
```json
{
  "type": "system",
  "subtype": "init",
  "cwd": "<scratch>/cwd-b",
  "session_id": "<uuid>",
  "tools": [],
  "mcp_servers": [],
  "model": "claude-haiku-5-5",
  "permissionMode": "dontAsk",
  "terminal_slash_commands": [
    "doctor",
    "color",
    "focus",
    "reload-plugins"
  ],
  "apiKeySource": "none",
  "claude_code_version": "2.1.311",
  "output_style": "default",
  "analytics_disabled": false,
  "product_feedback_disabled": false,
  "uuid": "<uuid>",
  "additional_directories": [],
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "per_turn_effort_active": true,
  "view_mode": "default"
}
```

`<-`
```json
{
  "type": "system",
  "subtype": "init",
  "cwd": "<scratch>/cwd-b",
  "session_id": "<uuid>",
  "tools": [],
  "mcp_servers": [],
  "model": "claude-haiku-5-5",
  "permissionMode": "dontAsk",
  "terminal_slash_commands": [
    "doctor",
    "color",
    "focus",
    "reload-plugins"
  ],
  "apiKeySource": "none",
  "claude_code_version": "2.1.311",
  "output_style": "default",
  "analytics_disabled": false,
  "product_feedback_disabled": false,
  "uuid": "<uuid>",
  "additional_directories": [],
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "per_turn_effort_active": true,
  "view_mode": "default"
}
```

`<-`
```json
{
  "type": "system",
  "subtype": "init",
  "cwd": "<scratch>/cwd-b",
  "session_id": "<uuid>",
  "tools": [],
  "mcp_servers": [],
  "model": "claude-haiku-5-5",
  "permissionMode": "dontAsk",
  "terminal_slash_commands": [
    "doctor",
    "color",
    "focus",
    "reload-plugins"
  ],
  "apiKeySource": "none",
  "claude_code_version": "2.1.311",
  "output_style": "default",
  "analytics_disabled": false,
  "product_feedback_disabled": false,
  "uuid": "<uuid>",
  "additional_directories": [],
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "per_turn_effort_active": true,
  "view_mode": "default"
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "text",
        "text": "PONG"
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 573,
      "cache_read_input_tokens": 0,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 573
      },
      "output_tokens": 5,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T08:57:55.296Z",
  "request_id": "req_<id>"
}
```

`<-`
```json
{
  "duration_api_ms": 866,
  "stop_reason": "end_turn",
  "session_id": "<uuid>",
  "total_cost_usd": 0.00011730000000000002,
  "usage": {
    "input_tokens": 2,
    "cache_creation_input_tokens": 573,
    "cache_read_input_tokens": 0,
    "output_tokens": 5,
    "output_tokens_details": {
      "thinking_tokens": 0
    },
    "server_tool_use": {
      "web_search_requests": 0,
      "web_fetch_requests": 0
    },
    "service_tier": "standard",
    "cache_creation": {
      "ephemeral_1h_input_tokens": 573,
      "ephemeral_5m_input_tokens": 0
    },
    "inference_geo": "global",
    "iterations": [
      {
        "input_tokens": 2,
        "output_tokens": 5,
        "cache_read_input_tokens": 0,
        "cache_creation_input_tokens": 573,
        "cache_creation": {
          "ephemeral_5m_input_tokens": 0,
          "ephemeral_1h_input_tokens": 573
        },
        "type": "message"
      }
    ],
    "speed": "standard",
    "fallback_credit": null
  },
  "modelUsage": {
    "claude-haiku-5-5": {
      "inputTokens": 2,
      "outputTokens": 5,
      "cacheReadInputTokens": 0,
      "cacheCreationInputTokens": 573,
      "webSearchRequests": 0,
      "costUSD": 0.00011730000000000002,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 0,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 573,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  },
  "permission_denials": [],
  "terminal_reason": "completed",
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "subagent_stats": {
    "spawned": 0,
    "requested": {
      "background": 0,
      "foreground": 0,
      "unset": 0
    },
    "started_in_background": 0,
    "max_depth": 0,
    "spawned_by_subagents": 0,
    "completed": 0,
    "failed": 0,
    "killed": {
      "parent": 0,
      "user": 0,
      "system": 0
    },
    "refused": {
      "depth_limit": 0,
      "concurrency_limit": 0,
      "budget": 0
    },
    "by_type": {}
  },
  "safety_stops": 0,
  "is_error": false,
  "num_turns": 1,
  "subtype": "success",
  "api_error_status": null,
  "result": "PONG",
  "ttft_ms": 891,
  "type": "result",
  "duration_ms": 911,
  "uuid": "<uuid>",
  "ttft_stream_ms": 889,
  "time_to_request_ms": 36,
  "first_content_frame_ms": 890,
  "queued_turn_count": 0,
  "result_index": 0,
  "model_usage_since_last_result": {
    "claude-haiku-5-5": {
      "inputTokens": 2,
      "outputTokens": 5,
      "cacheReadInputTokens": 0,
      "cacheCreationInputTokens": 573,
      "webSearchRequests": 0,
      "costUSD": 0.00011730000000000002,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 0,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 573,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  }
}
```


出力に現れた type/subtype: [('assistant', None), ('rate_limit_event', None), ('result', 'success'), ('system', 'init')]


## 2. MCP（`--mcp-config`）の道具呼び出し

許可なし（dontAsk）では result の `permission_denials` に入り実行されない。`--allowedTools mcp__zcfake__zc_word_count` を付けると実行される（下は許可ありの最後の実行）。

`->`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": "Use the zc_word_count tool on the text 'a b c d' and report the result."
  }
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "tool_use",
        "id": "toolu_<id>",
        "name": "mcp__zcfake__zc_word_count",
        "input": {
          "text": "a b c d"
        },
        "caller": {
          "type": "direct"
        }
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 0,
      "cache_read_input_tokens": 1058,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 0
      },
      "output_tokens": 32,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:22.328Z",
  "request_id": "req_<id>",
  "wire_tool_inputs": {
    "toolu_<id>": {
      "text": "a b c d"
    }
  },
  "tool_use_meta": [
    {
      "id": "toolu_<id>",
      "display_name": "Zc Word Count",
      "server_display_name": "zc-fake",
      "tool_name": "zc_word_count"
    }
  ]
}
```

`<-`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": [
      {
        "tool_use_id": "toolu_<id>",
        "type": "tool_result",
        "content": [
          {
            "type": "text",
            "text": "WORDS=4"
          }
        ]
      }
    ]
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:22.366Z",
  "tool_use_result": [
    {
      "type": "text",
      "text": "WORDS=4"
    }
  ],
  "tool_result_meta": [
    {
      "id": "toolu_<id>",
      "permission_decision": {
        "decision": "accept",
        "source": "config",
        "reason_type": "rule"
      }
    }
  ]
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "text",
        "text": "The word count for \"a b c d\" is 4."
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 97,
      "cache_read_input_tokens": 1058,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 97
      },
      "output_tokens": 5,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:23.205Z",
  "request_id": "req_<id>"
}
```

`<-`
```json
{
  "duration_api_ms": 1919,
  "stop_reason": "end_turn",
  "session_id": "<uuid>",
  "total_cost_usd": 7.996e-05,
  "usage": {
    "input_tokens": 4,
    "cache_creation_input_tokens": 97,
    "cache_read_input_tokens": 2116,
    "output_tokens": 78,
    "output_tokens_details": {
      "thinking_tokens": 0
    },
    "server_tool_use": {
      "web_search_requests": 0,
      "web_fetch_requests": 0
    },
    "service_tier": "standard",
    "cache_creation": {
      "ephemeral_1h_input_tokens": 97,
      "ephemeral_5m_input_tokens": 0
    },
    "inference_geo": "global",
    "iterations": [
      {
        "input_tokens": 2,
        "output_tokens": 16,
        "cache_read_input_tokens": 1058,
        "cache_creation_input_tokens": 97,
        "cache_creation": {
          "ephemeral_5m_input_tokens": 0,
          "ephemeral_1h_input_tokens": 97
        },
        "type": "message"
      }
    ],
    "speed": "standard",
    "fallback_credit": null
  },
  "modelUsage": {
    "claude-haiku-5-5": {
      "inputTokens": 4,
      "outputTokens": 78,
      "cacheReadInputTokens": 2116,
      "cacheCreationInputTokens": 97,
      "webSearchRequests": 0,
      "costUSD": 7.996e-05,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 0,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 97,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  },
  "permission_denials": [],
  "terminal_reason": "completed",
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "subagent_stats": {
    "spawned": 0,
    "requested": {
      "background": 0,
      "foreground": 0,
      "unset": 0
    },
    "started_in_background": 0,
    "max_depth": 0,
    "spawned_by_subagents": 0,
    "completed": 0,
    "failed": 0,
    "killed": {
      "parent": 0,
      "user": 0,
      "system": 0
    },
    "refused": {
      "depth_limit": 0,
      "concurrency_limit": 0,
      "budget": 0
    },
    "by_type": {}
  },
  "safety_stops": 0,
  "is_error": false,
  "num_turns": 2,
  "subtype": "success",
  "api_error_status": null,
  "result": "The word count for \"a b c d\" is 4.",
  "ttft_ms": 1082,
  "type": "result",
  "duration_ms": 1984,
  "uuid": "<uuid>",
  "ttft_stream_ms": 916,
  "time_to_request_ms": 34,
  "first_content_frame_ms": 916,
  "queued_turn_count": 0,
  "result_index": 0,
  "model_usage_since_last_result": {
    "claude-haiku-5-5": {
      "inputTokens": 4,
      "outputTokens": 78,
      "cacheReadInputTokens": 2116,
      "cacheCreationInputTokens": 97,
      "webSearchRequests": 0,
      "costUSD": 7.996e-05,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 0,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 97,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  }
}
```


## 3. 組み込みの道具を有効にし、`--permission-mode dontAsk` で Bash を頼んだ場合

`->`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": "Use the Bash tool to run `touch zc_marker_b.txt` in the current directory, then report whether it succeeded."
  }
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "tool_use",
        "id": "toolu_<id>",
        "name": "Bash",
        "input": {
          "command": "touch zc_marker_b.txt && echo \"exit=$?\"",
          "description": "Create zc_marker_b.txt in current directory"
        },
        "caller": {
          "type": "direct"
        }
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 4496,
      "cache_read_input_tokens": 8601,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 4496
      },
      "output_tokens": 17,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:17.283Z",
  "request_id": "req_<id>",
  "wire_tool_inputs": {
    "toolu_<id>": {
      "command": "touch zc_marker_b.txt && echo \"exit=$?\"",
      "description": "Create zc_marker_b.txt in current directory"
    }
  }
}
```

`<-`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": [
      {
        "type": "tool_result",
        "content": "Permission to use Bash has been denied because Claude Code is running in don't ask mode. IMPORTANT: You *may* attempt to accomplish this action using other tools that might naturally be used to accomplish this goal, e.g. using head instead of cat. But you *should not* attempt to work around this denial in malicious ways, e.g. do not use your ability to run tests to execute non-test actions. You sh…(省略)",
        "is_error": true,
        "tool_use_id": "toolu_<id>"
      }
    ]
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:17.333Z",
  "tool_use_result": "Error: Permission to use Bash has been denied because Claude Code is running in don't ask mode. IMPORTANT: You *may* attempt to accomplish this action using other tools that might naturally be used to accomplish this goal, e.g. using head instead of cat. But you *should not* attempt to work around this denial in malicious ways, e.g. do not use your ability to run tests to execute non-test actions.…(省略)",
  "tool_result_meta": [
    {
      "id": "toolu_<id>",
      "non_execution_kind": "permission-rule",
      "permission_decision": {
        "decision": "reject",
        "source": "config",
        "reason_type": "mode"
      }
    }
  ]
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "thinking",
        "thinking": "",
        "signature": "CAQS/gkKEAgUGAI4AUIIdGhpbmtpbmcSDFDFX+Aprdy0VGA25BoMFekxqA8GgO6Cm8dNIjAv50Sp+DzPBfQK5r9uWl58l4TPWfwADUkJJv7wYicBjMcWnxsfBEtLQiErnXpJNUsqmwkPEwn+v7D7pKCNjOCRHL6fl0UoWVw8kxQYuf/kMGhL1VguF9O7f30CLhl/6hk+qMlY8Pc745KLPYX3vczgpUFqA0rfY/hxLFk/ArDRkT10P5NLILmmtQWYsGB76Dm/RSH+0LV9jtKgVqxmjVqHdLblK4ePDx3Mk4odZ1sv15V+FpODWC7MjIfXGA9trioCZbyASHyIR5FAryN/8UaVTpQIjhd4fJ/JZVUFJGlmew5gkYtQggw6Q7YmDg1jMHxZ5Vf2hqC1…(省略)"
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 357,
      "cache_read_input_tokens": 13097,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 357
      },
      "output_tokens": 3,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:19.170Z",
  "request_id": "req_<id>",
  "thinking_duration_ms": 1057,
  "thinking_display": "updates"
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "text",
        "text": "The `touch` command did not run. Bash was denied because Claude Code is in \"don't ask\" mode, so `zc_marker_b.txt` was not created. I haven't tried another tool to make the file, since you asked for Bash specifically. If you want me to retry, approve Bash for this session or switch the permission mode, and I'll run it again."
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 357,
      "cache_read_input_tokens": 13097,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 357
      },
      "output_tokens": 3,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:19.647Z",
  "request_id": "req_<id>"
}
```

`<-`
```json
{
  "duration_api_ms": 3502,
  "stop_reason": "end_turn",
  "session_id": "<uuid>",
  "total_cost_usd": 0.0014034800000000001,
  "usage": {
    "input_tokens": 4,
    "cache_creation_input_tokens": 4853,
    "cache_read_input_tokens": 21698,
    "output_tokens": 431,
    "output_tokens_details": {
      "thinking_tokens": 216
    },
    "server_tool_use": {
      "web_search_requests": 0,
      "web_fetch_requests": 0
    },
    "service_tier": "standard",
    "cache_creation": {
      "ephemeral_1h_input_tokens": 4853,
      "ephemeral_5m_input_tokens": 0
    },
    "inference_geo": "global",
    "iterations": [
      {
        "input_tokens": 2,
        "output_tokens": 327,
        "cache_read_input_tokens": 13097,
        "cache_creation_input_tokens": 357,
        "cache_creation": {
          "ephemeral_5m_input_tokens": 0,
          "ephemeral_1h_input_tokens": 357
        },
        "type": "message"
      }
    ],
    "speed": "standard",
    "fallback_credit": null
  },
  "modelUsage": {
    "claude-haiku-5-5": {
      "inputTokens": 4,
      "outputTokens": 431,
      "cacheReadInputTokens": 21698,
      "cacheCreationInputTokens": 4853,
      "webSearchRequests": 0,
      "costUSD": 0.0014034800000000001,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 216,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 4853,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  },
  "permission_denials": [
    {
      "tool_name": "Bash",
      "tool_use_id": "toolu_<id>",
      "tool_input": {
        "command": "touch zc_marker_b.txt && echo \"exit=$?\"",
        "description": "Create zc_marker_b.txt in current directory"
      }
    }
  ],
  "terminal_reason": "completed",
  "fast_mode_state": "off",
  "fast_mode_disabled_reason": "sdk_opt_in_required",
  "subagent_stats": {
    "spawned": 0,
    "requested": {
      "background": 0,
      "foreground": 0,
      "unset": 0
    },
    "started_in_background": 0,
    "max_depth": 0,
    "spawned_by_subagents": 0,
    "completed": 0,
    "failed": 0,
    "killed": {
      "parent": 0,
      "user": 0,
      "system": 0
    },
    "refused": {
      "depth_limit": 0,
      "concurrency_limit": 0,
      "budget": 0
    },
    "by_type": {}
  },
  "safety_stops": 0,
  "is_error": false,
  "num_turns": 2,
  "subtype": "success",
  "api_error_status": null,
  "result": "The `touch` command did not run. Bash was denied because Claude Code is in \"don't ask\" mode, so `zc_marker_b.txt` was not created. I haven't tried another tool to make the file, since you asked for Bash specifically. If you want me to retry, approve Bash for this session or switch the permission mode, and I'll run it again.",
  "ttft_ms": 1187,
  "type": "result",
  "duration_ms": 3571,
  "uuid": "<uuid>",
  "ttft_stream_ms": 944,
  "time_to_request_ms": 41,
  "first_content_frame_ms": 945,
  "queued_turn_count": 0,
  "result_index": 0,
  "model_usage_since_last_result": {
    "claude-haiku-5-5": {
      "inputTokens": 4,
      "outputTokens": 431,
      "cacheReadInputTokens": 21698,
      "cacheCreationInputTokens": 4853,
      "webSearchRequests": 0,
      "costUSD": 0.0014034800000000001,
      "contextWindow": 1000000,
      "maxOutputTokens": 128000,
      "thinkingTokens": 216,
      "cacheCreationEphemeral5mInputTokens": 0,
      "cacheCreationEphemeral1hInputTokens": 4853,
      "canonicalModel": "claude-haiku-5-5",
      "provider": "firstParty",
      "costBasis": "list"
    }
  }
}
```


## 4. 文章内 XML 方式（ZeroClaw の `## Tool Use Protocol` を `--system-prompt` に置換）

`->`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": "次の2つを同時に行って: (1) word_count で「こんにちは 世界 \"引用\" it's」の単語数を数える (2) shell で `echo \"a b\" | wc -w` を実行する。"
  }
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "text",
        "text": "<tool_call>\n{\"name\": \"word_count\", \"arguments\": {\"text\": \"こんにちは 世界 \\\"引用\\\" it's\"}}\n</tool_call>\n<tool_call>\n{\"name\": \"shell\", \"arguments\": {\"command\": \"echo \\\"a b\\\" | wc -w\"}}\n</tool_call>"
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 909,
      "cache_read_input_tokens": 0,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 909
      },
      "output_tokens": 4,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": null,
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:31.151Z",
  "request_id": "req_<id>"
}
```

`->`
```json
{
  "type": "user",
  "message": {
    "role": "user",
    "content": "<tool_result>word_count: 4</tool_result>\n<tool_result>shell: 2</tool_result>\n結果を1行でまとめて。もうツールは使わないで。"
  }
}
```

`<-`
```json
{
  "type": "assistant",
  "message": {
    "model": "claude-haiku-5-5",
    "id": "msg_<id>",
    "type": "message",
    "role": "assistant",
    "content": [
      {
        "type": "text",
        "text": "word_countの結果は4、shellの`echo \"a b\" | wc -w`の結果は2です。"
      }
    ],
    "container": null,
    "stop_reason": null,
    "stop_sequence": null,
    "stop_details": null,
    "usage": {
      "input_tokens": 2,
      "cache_creation_input_tokens": 535,
      "cache_read_input_tokens": 562,
      "cache_creation": {
        "ephemeral_5m_input_tokens": 0,
        "ephemeral_1h_input_tokens": 535
      },
      "output_tokens": 1,
      "service_tier": "standard",
      "inference_geo": "global",
      "speed": "standard"
    },
    "input_transformations": [],
    "diagnostics": {
      "cache_miss_reason": {
        "type": "messages_changed",
        "cache_missed_input_tokens": 586
      }
    },
    "context_management": null
  },
  "parent_tool_use_id": null,
  "session_id": "<uuid>",
  "uuid": "<uuid>",
  "timestamp": "2026-12-03T09:00:32.140Z",
  "request_id": "req_<id>"
}
```

