use crate::client::JotClient;
use crate::error::CliError;
use clap::Subcommand;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Subcommand, Debug)]
pub enum BlockCmd {
    /// Add a block to a note
    Add {
        #[arg(long)]
        note: Uuid,
        #[arg(long)]
        parent: Option<Uuid>,
        #[arg(long)]
        position: Option<f64>,
        #[arg(long, default_value = "text")]
        r#type: String,
        #[arg(long)]
        text: String,
    },
    /// List blocks of a note (flat or tree)
    List {
        #[arg(long)]
        note: Uuid,
        #[arg(long, default_value_t = false)]
        tree: bool,
        /// Filter by block_type (e.g. --type todo)
        #[arg(long, value_name = "TYPE")]
        r#type: Option<String>,
    },
    /// Change the block_type of a block
    Type {
        id: Uuid,
        /// New type: text, bullet, h1, h2, h3, todo, todo_done, quote, code, divider
        #[arg(value_name = "TYPE")]
        block_type: String,
    },
    /// Show a single block's content
    Show { id: Uuid },
    /// Open the block content in $EDITOR
    Edit { id: Uuid },
    /// Move a block to a new parent / position
    Move {
        id: Uuid,
        #[arg(long)]
        to: Option<Uuid>,
        #[arg(long)]
        position: f64,
    },
    /// Indent a block under its previous sibling
    Indent { id: Uuid },
    /// Outdent a block (move under its grandparent)
    Outdent { id: Uuid },
    /// Delete a block
    Delete { id: Uuid },
    /// Print the (( )) reference syntax for a block id
    Ref { id: Uuid },
    /// List backlinks pointing at this block
    Backlinks { id: Uuid },
    /// Share a single block with another identity
    Share {
        id: Uuid,
        with: String,
        #[arg(long, default_value = "read")]
        permission: String,
    },
    /// Revoke a block share
    Unshare { id: Uuid, identity: String },
    /// List who a block is shared with
    Shares { id: Uuid },
    /// List blocks shared with me
    Shared,
    /// Migrate legacy notes into block-structured form (Task 14)
    Migrate {
        #[arg(long)]
        all: bool,
        #[arg(long)]
        note: Option<Uuid>,
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
}

pub async fn run(cmd: BlockCmd) -> Result<(), CliError> {
    let client = JotClient::from_config();
    match cmd {
        BlockCmd::Add {
            note,
            parent,
            position,
            r#type,
            text,
        } => {
            let b = client
                .create_block(note, parent, position, &r#type, text.as_bytes(), None)
                .await?;
            println!("{}", b.id);
        }
        BlockCmd::List { note, tree, r#type } => {
            let blocks = client.list_blocks(note).await?;
            let filtered: Vec<_> = blocks
                .iter()
                .filter(|b| r#type.as_deref().map_or(true, |t| b.block_type.as_str() == t))
                .collect();
            if tree {
                print_tree_filtered(&filtered);
            } else {
                for b in &filtered {
                    println!("{} [{}] pos={:.3}", b.id, b.block_type.as_str(), b.position);
                }
            }
        }
        BlockCmd::Type { id, block_type } => {
            client.patch_block(id, Some(&block_type), None).await?;
            println!("Block {} → type={}", id, block_type);
        }
        BlockCmd::Show { id } => {
            let b = client.get_block(id).await?;
            println!("{}", String::from_utf8_lossy(&b.content));
        }
        BlockCmd::Edit { id } => {
            let current = client.get_block(id).await?;
            let edited = edit_in_editor(&String::from_utf8_lossy(&current.content))?;
            client
                .patch_block(id, None, Some(edited.as_bytes()))
                .await?;
            println!("Block updated.");
        }
        BlockCmd::Move { id, to, position } => {
            client.move_block(id, to, position).await?;
        }
        BlockCmd::Indent { id } => {
            client.indent_block(id).await?;
        }
        BlockCmd::Outdent { id } => {
            client.outdent_block(id).await?;
        }
        BlockCmd::Delete { id } => {
            client.delete_block(id).await?;
        }
        BlockCmd::Ref { id } => {
            println!("(({}))", id);
        }
        BlockCmd::Backlinks { id } => {
            let body = client.block_backlinks(id).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(&body).unwrap_or_else(|_| body.to_string())
            );
        }
        BlockCmd::Share {
            id,
            with,
            permission,
        } => {
            if !matches!(permission.as_str(), "read" | "write") {
                return Err(CliError::Config("permission must be read|write".into()));
            }
            client.share_block(id, &with, &permission).await?;
            println!("block shared");
        }
        BlockCmd::Unshare { id, identity } => {
            client
                .delete_path(&format!("/blocks/{}/shares/{}", id, identity))
                .await?;
            println!("block unshared");
        }
        BlockCmd::Shares { id } => {
            let body = client.get_json(&format!("/blocks/{}/shares", id)).await?;
            if let Some(arr) = body.as_array() {
                if arr.is_empty() {
                    println!("(no shares)");
                }
                for s in arr {
                    let name = s["shared_with_name"].as_str().unwrap_or("");
                    let sid = s["shared_with_id"].as_str().unwrap_or("");
                    let perm = s["permission"].as_str().unwrap_or("read");
                    println!("  {name} ({}) [{perm}]", &sid[..sid.len().min(8)]);
                }
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&body).unwrap_or_default()
                );
            }
        }
        BlockCmd::Shared => {
            let body = client.get_json("/shared/blocks").await?;
            if let Some(arr) = body.as_array() {
                if arr.is_empty() {
                    println!("(no blocks shared with you)");
                }
                for s in arr {
                    let bid = s["block_id"].as_str().unwrap_or("");
                    let owner = s["owner_friendly_name"].as_str().unwrap_or("");
                    let perm = s["permission"].as_str().unwrap_or("read");
                    println!("  {bid}  from {owner}  [{perm}]");
                }
            }
        }
        BlockCmd::Migrate { all, note, dry_run } => {
            migrate(&client, all, note, dry_run).await?;
        }
    }
    Ok(())
}

/// Lazy migration of legacy text notes (schema_version=0) into block-structured form.
///
/// For each target note:
///   1. Fetch and decrypt the note's full plaintext (`get_note_text`, which derives
///      DEK = HKDF(BEK=HKDF(privkey, board_id), note_id) and AES-GCM-decrypts).
///   2. Split the markdown into `SplitBlock`s via `jot_core::blocks::split_markdown`.
///   3. For each split block, encrypt its content with the note's DEK (same DEK as
///      the original note blob) via `JotClient::create_block_encrypted`, preserving
///      parent/child relationships derived from the indent column.
///   4. Mark the note `schema_version = 1`.
async fn migrate(
    client: &JotClient,
    all: bool,
    note: Option<Uuid>,
    dry_run: bool,
) -> Result<(), CliError> {
    use jot_core::blocks::split_markdown;

    let targets: Vec<Uuid> = if all {
        client.list_legacy_text_notes().await?
    } else {
        vec![note.ok_or_else(|| CliError::Config("--note or --all is required".into()))?]
    };

    if targets.is_empty() {
        println!("no legacy text notes to migrate");
        return Ok(());
    }

    for n in targets {
        let md = match client.get_note_text(n).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("skip {} (cannot decrypt: {})", n, e);
                continue;
            }
        };
        let parts = split_markdown(&md);
        println!(
            "note {} -> {} block(s){}",
            n,
            parts.len(),
            if dry_run { " (dry-run)" } else { "" }
        );
        if dry_run {
            continue;
        }

        // Build parent/child stack from indent column.
        let mut indent_stack: Vec<(u8, Uuid)> = Vec::new();
        for (i, p) in parts.iter().enumerate() {
            while let Some(&(top, _)) = indent_stack.last() {
                if top >= p.indent {
                    indent_stack.pop();
                } else {
                    break;
                }
            }
            let parent = indent_stack.last().map(|(_, id)| *id);
            let position = Some(i as f64);
            let b = client
                .create_block_encrypted(
                    n,
                    parent,
                    position,
                    p.block_type.as_str(),
                    p.content.as_bytes(),
                )
                .await?;
            indent_stack.push((p.indent, b.id));
        }
        client.set_note_schema_version(n, 1).await?;
    }
    Ok(())
}

fn print_tree(blocks: &[jot_core::models::Block]) {
    let mut by_parent: HashMap<Option<Uuid>, Vec<&jot_core::models::Block>> = HashMap::new();
    for b in blocks {
        by_parent.entry(b.parent_block_id).or_default().push(b);
    }
    for kids in by_parent.values_mut() {
        kids.sort_by(|a, b| {
            a.position
                .partial_cmp(&b.position)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    walk(&by_parent, None, 0);
}

fn print_tree_filtered(blocks: &[&jot_core::models::Block]) {
    let mut by_parent: HashMap<Option<Uuid>, Vec<&jot_core::models::Block>> = HashMap::new();
    for b in blocks {
        by_parent.entry(b.parent_block_id).or_default().push(*b);
    }
    for kids in by_parent.values_mut() {
        kids.sort_by(|a, b| {
            a.position.partial_cmp(&b.position).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    walk(&by_parent, None, 0);
}

fn walk(
    by_parent: &HashMap<Option<Uuid>, Vec<&jot_core::models::Block>>,
    parent: Option<Uuid>,
    depth: usize,
) {
    if let Some(kids) = by_parent.get(&parent) {
        for k in kids {
            println!(
                "{}{} {}",
                "  ".repeat(depth),
                k.id,
                String::from_utf8_lossy(&k.content)
            );
            walk(by_parent, Some(k.id), depth + 1);
        }
    }
}

/// Open $EDITOR (or $VISUAL, falling back to vi) on `initial` and return the trimmed result.
pub fn edit_in_editor(initial: &str) -> Result<String, CliError> {
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_string());
    let path = std::env::temp_dir().join(format!("jot-block-{}.md", Uuid::new_v4()));
    std::fs::write(&path, initial)?;
    let status = std::process::Command::new(&editor)
        .arg(&path)
        .status()
        .map_err(|e| CliError::Config(format!("failed to launch editor {editor}: {e}")))?;
    if !status.success() {
        let _ = std::fs::remove_file(&path);
        return Err(CliError::Config(format!(
            "editor {editor} exited with status {status}"
        )));
    }
    let content = std::fs::read_to_string(&path)?;
    let _ = std::fs::remove_file(&path);
    Ok(content.trim_end().to_string())
}
