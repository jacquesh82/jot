use crate::{auth::AuthContext, ops::JotOps, tools};
use jot_protocol::mcp::{
    AppendBlockArgs, DeleteBoardArgs, DeleteNoteArgs, DownloadAudioArgs, GetBoardArgs, GetDekArgs,
    GetNoteArgs, LinkInfoArgs, LinkStatusArgs, ListBlocksArgs, SearchArgs, UploadAudioArgs,
};
use jot_protocol::notes::NotesQuery;
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResult, Content, ErrorData, Implementation,
        ListResourcesResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion,
        ReadResourceRequestParams, ReadResourceResult, ServerCapabilities, ServerInfo, Tool,
    },
    service::{RequestContext, RoleServer},
    ServerHandler,
};
use schemars::schema_for;
use serde_json::Value;
use std::sync::Arc;

pub struct McpServer<O: JotOps> {
    pub ops: Arc<O>,
    pub auth: Arc<dyn Fn() -> AuthContext + Send + Sync>,
}

impl<O: JotOps> McpServer<O> {
    pub fn new(ops: Arc<O>, auth: impl Fn() -> AuthContext + Send + Sync + 'static) -> Self {
        Self {
            ops,
            auth: Arc::new(auth),
        }
    }

    fn build_tools() -> Vec<Tool> {
        vec![
            tool::<SearchArgs>(
                "jot.search",
                "Search jot notes by keyword or semantic query.",
            ),
            tool::<GetNoteArgs>("jot.get_note", "Retrieve a single note by UUID."),
            tool::<DeleteNoteArgs>("jot.delete_note", "Delete a note by UUID."),
            tool::<ListBlocksArgs>("jot.list_blocks", "List all blocks in a note."),
            tool::<AppendBlockArgs>("jot.append_block", "Append a new block to a note."),
            tool::<GetBoardArgs>("jot.get_board", "Retrieve a single board by UUID."),
            tool::<DeleteBoardArgs>("jot.delete_board", "Delete a board by UUID."),
            tool::<DownloadAudioArgs>(
                "jot.download_audio",
                "Download the encrypted audio blob for a note.",
            ),
            tool::<UploadAudioArgs>(
                "jot.upload_audio",
                "Upload an encrypted audio blob for a note.",
            ),
            tool::<LinkStatusArgs>(
                "jot.link_status",
                "Poll the status of a device-linking flow by PIN code.",
            ),
            tool::<LinkInfoArgs>(
                "jot.link_info",
                "Get full info for a device-linking session by PIN code.",
            ),
            tool::<GetDekArgs>(
                "jot.get_dek",
                "Retrieve the encrypted DEK for a note (shares flow).",
            ),
            // Zero-argument tools use empty object schema
            Tool::new("jot.list_notes", "List all notes.", json_object_schema()),
            Tool::new("jot.list_boards", "List all boards.", json_object_schema()),
            Tool::new(
                "jot.open_today_journal",
                "Open or create today's journal entry.",
                json_object_schema(),
            ),
            Tool::new(
                "jot.list_journal",
                "List recent journal entries.",
                json_object_schema(),
            ),
            Tool::new(
                "jot.link_init",
                "Initiate a device-linking flow and get a PIN code.",
                json_object_schema(),
            ),
        ]
    }

    async fn dispatch(
        &self,
        ctx: AuthContext,
        name: &str,
        args: Option<serde_json::Map<String, Value>>,
    ) -> Result<CallToolResult, ErrorData> {
        let args_value = Value::Object(args.unwrap_or_default());

        let result: Result<Value, crate::error::McpError> = match name {
            "jot.search" => {
                let a: SearchArgs = deser(args_value)?;
                self.ops
                    .search(&ctx, a.query, a.limit)
                    .await
                    .and_then(ok_json)
            }
            "jot.list_notes" => {
                let q: NotesQuery = deser(args_value)?;
                self.ops.list_notes(&ctx, q).await.and_then(ok_json)
            }
            "jot.get_note" => {
                let a: GetNoteArgs = deser(args_value)?;
                self.ops.get_note(&ctx, a.id).await.and_then(ok_json)
            }
            "jot.delete_note" => {
                let a: DeleteNoteArgs = deser(args_value)?;
                self.ops.delete_note(&ctx, a.id).await.map(|_| Value::Null)
            }
            "jot.list_blocks" => {
                let a: ListBlocksArgs = deser(args_value)?;
                self.ops
                    .list_blocks(&ctx, a.note_id)
                    .await
                    .and_then(ok_json)
            }
            "jot.append_block" => {
                let a: AppendBlockArgs = deser(args_value)?;
                tools::blocks::append_block(&*self.ops, &ctx, a)
                    .await
                    .and_then(ok_json)
            }
            "jot.list_boards" => self.ops.list_boards(&ctx).await.and_then(ok_json),
            "jot.get_board" => {
                let a: GetBoardArgs = deser(args_value)?;
                self.ops.get_board(&ctx, a.id).await.and_then(ok_json)
            }
            "jot.delete_board" => {
                let a: DeleteBoardArgs = deser(args_value)?;
                self.ops.delete_board(&ctx, a.id).await.map(|_| Value::Null)
            }
            "jot.open_today_journal" => self.ops.open_today_journal(&ctx).await.and_then(ok_json),
            "jot.list_journal" => self
                .ops
                .list_journal(&ctx, chrono::Utc::now())
                .await
                .and_then(ok_json),
            "jot.download_audio" => {
                let a: DownloadAudioArgs = deser(args_value)?;
                self.ops
                    .download_blob(&ctx, a.note_id)
                    .await
                    .and_then(ok_json)
            }
            "jot.upload_audio" => {
                let a: UploadAudioArgs = deser(args_value)?;
                match base64_decode(&a.bytes_b64) {
                    Ok(bytes) => self
                        .ops
                        .upload_blob(&ctx, a.note_id, bytes)
                        .await
                        .map(|_| Value::Null),
                    Err(e) => Err(crate::error::McpError::InvalidArgument(e)),
                }
            }
            "jot.link_init" => self.ops.link_init(&ctx).await.and_then(ok_json),
            "jot.link_status" => {
                let a: LinkStatusArgs = deser(args_value)?;
                self.ops.link_status(&ctx, a.code).await.and_then(ok_json)
            }
            "jot.link_info" => {
                let a: LinkInfoArgs = deser(args_value)?;
                self.ops.link_info(&ctx, a.code).await.and_then(ok_json)
            }
            "jot.get_dek" => {
                let a: GetDekArgs = deser(args_value)?;
                self.ops.get_dek(&ctx, a.note_id).await.and_then(ok_json)
            }
            _ => {
                return Err(ErrorData::invalid_params(
                    format!("unknown tool: {name}"),
                    None,
                ));
            }
        };

        match result {
            Ok(value) => {
                let text = if value.is_null() {
                    "ok".to_string()
                } else {
                    serde_json::to_string_pretty(&value).unwrap_or_default()
                };
                Ok(CallToolResult::success(vec![Content::text(text)]))
            }
            Err(e) => Ok(CallToolResult::error(vec![Content::text(e.to_string())])),
        }
    }
}

fn deser<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, ErrorData> {
    serde_json::from_value(v).map_err(|e| ErrorData::invalid_params(e.to_string(), None))
}

fn ok_json<T: serde::Serialize>(v: T) -> Result<Value, crate::error::McpError> {
    Ok(serde_json::to_value(v).unwrap_or(Value::Null))
}

fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    fn char_val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            b'=' => Some(0),
            _ => None,
        }
    }
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let bytes = s.as_bytes();
    for chunk in bytes.chunks(4) {
        let a = char_val(chunk[0]).ok_or("invalid base64 char")?;
        let b = char_val(chunk[1]).ok_or("invalid base64 char")?;
        out.push((a << 2) | (b >> 4));
        if chunk.len() >= 3 {
            let c = char_val(chunk[2]).ok_or("invalid base64 char")?;
            out.push((b << 4) | (c >> 2));
            if chunk.len() == 4 {
                let d = char_val(chunk[3]).ok_or("invalid base64 char")?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn tool<T: schemars::JsonSchema>(name: &'static str, description: &'static str) -> Tool {
    let schema = schema_for!(T);
    let schema_value = serde_json::to_value(&schema).unwrap_or_default();
    let schema_obj = match schema_value {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    Tool::new(name, description, Arc::new(schema_obj))
}

fn json_object_schema() -> Arc<serde_json::Map<String, Value>> {
    let mut m = serde_json::Map::new();
    m.insert("type".into(), Value::String("object".into()));
    m.insert("properties".into(), Value::Object(serde_json::Map::new()));
    Arc::new(m)
}

impl<O: JotOps> ServerHandler for McpServer<O> {
    fn get_info(&self) -> ServerInfo {
        let caps = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .build();
        ServerInfo::new(caps)
            .with_server_info(Implementation::new(
                "jot".to_string(),
                env!("CARGO_PKG_VERSION").to_string(),
            ))
            .with_protocol_version(ProtocolVersion::LATEST)
            .with_instructions(
                "jot — personal end-to-end-encrypted notes. Use tools to read, search, and edit \
                 notes, boards, blocks, journal entries, and audio attachments.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(Self::build_tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let ctx = (self.auth)();
        self.dispatch(ctx, &request.name, request.arguments).await
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(
            crate::resources::catalog(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResult, ErrorData> {
        let ctx = (self.auth)();
        crate::resources::read(&*self.ops, &ctx, &request.uri)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))
    }
}
