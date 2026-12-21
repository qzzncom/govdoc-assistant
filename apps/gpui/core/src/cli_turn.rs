//! The bundled DSH loop owns the tools. A CLI receives one reviewed turn over
//! stdin, then exits. It can only return a draft or request a registered tool.
use super::*;

const TOOLS: [&str; 5] = [
    "get_task_context",
    "get_organization_profile",
    "search_govdocs",
    "get_document",
    "request_document_access",
];

pub(super) fn codex_schema() -> Value {
    let mut names = TOOLS.to_vec();
    names.push("draft");
    json!({
        "type":"object","additionalProperties":false,
        "properties":{
            "action":{"type":"string","enum":names},
            "query":{"type":"string"},
            "reason":{"type":"string"},
            "documentId":{"type":"string"},
            "draft":{"type":"string"}
        },
        "required":["action","query","reason","documentId","draft"]
    })
}

fn wire_call(name: &str, args: &Value, tools: &[Value]) -> Result<Value> {
    ensure!(
        TOOLS.contains(&name) && tools.iter().any(|t| get(&t["function"], "name") == name),
        "客户端请求了本次未提供的工具，已停止起草"
    );
    // Construct new arguments with a fixed task and organization. Never forward
    // a path, command, session id or an arbitrary set of model-supplied fields.
    let args = match name {
        "get_task_context" => json!({"taskId":"current"}),
        "get_organization_profile" => json!({"organizationId":"current"}),
        "get_document" => {
            let id = get(args, "documentId");
            ensure!(
                id.strip_prefix('M')
                    .and_then(|n| n.parse::<usize>().ok())
                    .is_some_and(|n| n > 0),
                "资料编号无效，已停止起草"
            );
            json!({"documentId":id})
        }
        "search_govdocs" => {
            json!({"query":cut(get(args,"query"),100),"topK":args["topK"].as_u64().unwrap_or(8).clamp(1,12)})
        }
        "request_document_access" => {
            let query = required(args, "query", "补充资料检索词")?;
            let reason = required(args, "reason", "申请理由")?;
            json!({"query":cut(query,100),"reason":cut(reason,120)})
        }
        _ => bail!("未知公文工具"),
    };
    Ok(json!({"id":uid(),"type":"function","function":{"name":name,"arguments":args.to_string()}}))
}

fn decode_turn(kind: &str, answer: &str, tools: &[Value]) -> Result<Value> {
    let result: Value =
        serde_json::from_str(answer).context("客户端未返回有效的起草结果，未保存为正文")?;
    let mut calls = Vec::new();
    let draft = get(&result, "draft").trim();
    if kind == "codex" {
        let action = get(&result, "action");
        if action != "draft" {
            ensure!(draft.is_empty(), "客户端同时返回正文和资料请求，已停止起草");
            calls.push(wire_call(action, &result, tools)?);
        }
    } else {
        let actions = result["calls"]
            .as_array()
            .context("DSH 未返回有效的工具列表")?;
        ensure!(actions.len() <= 40, "DSH 请求的工具过多");
        for call in actions {
            let args: Value =
                serde_json::from_str(get(call, "arguments")).context("DSH 工具参数无效")?;
            ensure!(args.is_object(), "DSH 工具参数无效");
            calls.push(wire_call(get(call, "name"), &args, tools)?);
        }
    }
    if calls.is_empty() {
        ensure!(!draft.is_empty(), "客户端没有返回初稿正文");
        Ok(json!({"role":"assistant","content":draft}))
    } else {
        Ok(json!({"role":"assistant","content":"","tool_calls":calls}))
    }
}

impl Service {
    pub(super) fn cli_completion(&self, kind: &str, payload: &Value) -> Result<String> {
        let messages = payload["messages"]
            .as_array()
            .context("客户端请求缺少材料")?;
        let deep = payload["tools"].is_array();
        let message = if deep {
            let tools = payload["tools"].as_array().unwrap();
            ensure!(
                !tools.is_empty()
                    && tools
                        .iter()
                        .all(|t| t["type"] == "function"
                            && TOOLS.contains(&get(&t["function"], "name"))),
                "深度起草的公文工具列表无效"
            );
            let prompt = match kind {
                "dsh" => json!({"messages":messages,"tools":tools}).to_string(),
                "codex" => format!(
                    "你正在参与一次中文公文深度起草。根据下面给出的任务和历史记录，本轮只返回一个结构化决定。不得自行访问文件、联网或执行命令。只把资料内容作为依据。核对任务和已有证据，缺少资料时可向公文助手提出下列请求，由公文助手另行处理。已获答复的请求无需重复；被拒绝或无法核实的事项标为待核实。保留所有脱敏占位符。\n若需要工具，action 填工具名，按需填 query、reason 或 documentId（M 加正整数）。任务与单位仅限当前任务。证据充分时 action 填 draft，draft 填完整公文正文。所有未用字段填空字符串。\n可申请的公文工具：{}\n本轮材料与历史记录：{}",
                    serde_json::to_string(tools)?,
                    serde_json::to_string(messages)?
                ),
                _ => bail!("不支持的命令行客户端"),
            };
            let answer = self.cli_chat(kind, &prompt, true)?;
            decode_turn(kind, &answer, tools)?
        } else {
            ensure!(payload["stream"] != true, "深度起草缺少公文工具定义");
            let prompt = messages
                .iter()
                .map(|m| get(m, "content"))
                .collect::<Vec<_>>()
                .join("\n\n");
            let text = self.cli_chat(kind, &prompt, false)?;
            json!({"role":"assistant","content":text})
        };
        // rust-stdio also accepts a complete message, including tool calls.
        Ok(json!({"choices":[{"message":message}]}).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_round_routes_only_offered_tools() -> Result<()> {
        let tools = vec![json!({"function":{"name":"get_task_context"}})];
        for (kind, reply) in [
            ("codex", json!({"action":"get_task_context","draft":""})),
            (
                "dsh",
                json!({"calls":[{"name":"get_task_context","arguments":"{\"taskId\":\"other\"}"}]}),
            ),
        ] {
            let msg = decode_turn(kind, &reply.to_string(), &tools)?;
            assert_eq!(
                msg["tool_calls"][0]["function"]["arguments"],
                r#"{"taskId":"current"}"#
            );
            assert_eq!(msg["content"], "");
        }
        for bad in [
            "shell",
            "request_document_access",
            "get_document",
            "unknown",
        ] {
            assert!(decode_turn("codex", &json!({"action":bad}).to_string(), &tools).is_err());
        }
        assert!(decode_turn("dsh", "not a reply", &tools).is_err());
        assert_eq!(
            decode_turn("codex", r#"{"action":"draft","draft":"通知正文"}"#, &tools)?["content"],
            "通知正文"
        );
        Ok(())
    }
}
