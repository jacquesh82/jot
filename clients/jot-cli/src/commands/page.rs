use crate::client::JotClient;
use crate::error::CliError;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum PageCmd {
    /// Resolve a page title to a note id (prints "(not found)" if no match)
    Resolve {
        /// Page title (case-insensitive)
        title: String,
    },
    /// Create a new page with the given plaintext title
    Create {
        /// Page title
        title: String,
    },
}

pub async fn run(cmd: PageCmd) -> Result<(), CliError> {
    let client = JotClient::from_config();
    match cmd {
        PageCmd::Resolve { title } => match client.resolve_page(&title).await? {
            Some(id) => println!("{}", id),
            None => println!("(not found)"),
        },
        PageCmd::Create { title } => {
            let (note_id, board_id) = client.create_page(&title).await?;
            println!("note:  {note_id}");
            println!("board: {board_id}");
        }
    }
    Ok(())
}
